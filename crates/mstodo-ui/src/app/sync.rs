//! Connection, sync, realtime and the offline outbox.

use super::clock::today;
use super::{State, Status};
use jiff::Timestamp;
use mstodo_api::{RealtimeEvent, Task};
use mstodo_core::outbox::Op;
use mstodo_core::{Session, View, snapshot};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

impl State {
    pub(super) fn connect(&mut self) {
        if self.connecting.is_some() {
            return;
        }
        // Taken by a connect in flight, or the sign-in page never started (status says why).
        let Some(broker) = self.broker.take() else {
            return;
        };
        self.connecting = Some(Instant::now());
        self.status = Status::Connecting;
        self.jobs.spawn(
            move || Session::connect(broker),
            |app, result| {
                app.connecting = None;
                match result {
                    Ok(session) => {
                        let session = Arc::new(session);
                        app.start_realtime(&session);
                        app.session = Some(session);
                        // Changes made offline go first: a reload would only show them undone.
                        if app.outbox.is_empty() {
                            app.sync();
                        } else {
                            app.drain();
                        }
                    }
                    Err((e, broker)) => {
                        app.broker = Some(broker);
                        app.status = Status::Error(format!("Not connected: {e}"));
                    }
                }
            },
        );
    }

    fn start_realtime(&mut self, session: &Arc<Session>) {
        let (tx, rx) = mpsc::channel();
        let session = session.clone();
        std::thread::spawn(move || {
            session.realtime(|event| {
                log::info!("realtime: {} {:?}", event.kind, event.operation);
                let _ = tx.send(event);
            })
        });
        self.realtime = Some(rx);
    }

    // A 503 is temporary. Keep the snapshot and retry queued writes before reloading.
    fn unavailable(&mut self) {
        if !self.waiting_for_service() {
            self.retry_secs = (self.retry_secs * 2).clamp(15, 300);
            self.sync_due = Some(Instant::now() + Duration::from_secs(self.retry_secs));
        }
        self.status = Status::Error("503 · retrying".into());
    }

    pub(super) fn waiting_for_service(&self) -> bool {
        self.retry_secs > 0 && self.sync_due.is_some_and(|at| at > Instant::now())
    }

    pub(super) fn defer_write(&mut self, error: &mstodo_api::Error) -> bool {
        if matches!(error, mstodo_api::Error::Status(503)) {
            self.unavailable();
            return true;
        }
        error.is_offline()
    }

    /// Reload everything. Quiet once synced: the status line keeps "Synced" meanwhile.
    pub fn sync(&mut self) {
        let Some(session) = self.session.clone() else {
            return self.connect();
        };
        if self.syncing {
            return;
        }
        self.sync_due = None;
        if !self.outbox.is_empty() {
            return self.drain();
        }
        self.syncing = true;
        if !matches!(self.status, Status::Synced(_)) {
            self.status = Status::Syncing;
        }
        self.last_sync = Some(Timestamp::now());
        let previous = self.store.clone();
        self.jobs
            .spawn(move || session.load_all(&previous), State::finish_sync);
    }

    fn finish_sync(&mut self, result: mstodo_api::Result<(mstodo_core::Store, Vec<String>)>) {
        self.syncing = false;
        // A concurrent edit may have received a 503 while the reload was in flight.
        if self.waiting_for_service() {
            return;
        }
        match result {
            Ok((mut store, failed)) => {
                self.retry_secs = 0;
                // Edits still on their way would flash back to the server's old values.
                self.pending.reapply(&mut store);
                self.outbox.reapply(&mut store);
                self.store = store;
                self.status = if failed.is_empty() {
                    Status::Synced(Timestamp::now())
                } else {
                    // Their tasks are the old ones: say so, not "Synced".
                    let msg = format!("Couldn't refresh {}", failed.join(", "));
                    self.toast(msg.clone());
                    Status::Error(msg)
                };
                self.fix_selection();
                self.save();
            }
            Err(mstodo_api::Error::Status(503)) => self.unavailable(),
            Err(e) => {
                self.retry_secs = 0;
                self.status = Status::Error(format!("Sync failed: {e}"));
            }
        }
    }

    pub(super) fn save(&self) {
        if let Some(path) = self.snapshot.clone() {
            let store = self.store.clone();
            std::thread::spawn(move || {
                if let Err(e) = snapshot::save(&path, &store) {
                    log::warn!("saving the snapshot: {e}");
                }
            });
        }
    }

    /// Nowhere to send changes right now (or something earlier still waits): keep them instead.
    pub(super) fn offline_mode(&self) -> bool {
        self.session.is_none() || !self.outbox.is_empty() || self.waiting_for_service()
    }

    /// Keep a change for later: show it, write it to disk, send it when the server answers.
    pub(super) fn queue(&mut self, op: Op) {
        op.apply(&mut self.store);
        self.outbox.push(op);
        self.save_outbox();
        self.fix_selection();
        self.save();
    }

    fn save_outbox(&self) {
        if let Some(path) = &self.outbox_path
            && let Err(e) = self.outbox.save(path)
        {
            log::warn!("saving the outbox: {e}");
        }
    }

    /// Send the waiting changes, one at a time, then reload. A lost connection stops it quietly;
    /// `tick` tries again later. A change the server refuses is dropped with a notice, so it
    /// cannot block the ones behind it.
    pub(super) fn drain(&mut self) {
        if self.session.is_none() {
            return;
        }
        let Some(op) = self.outbox.start() else {
            return;
        };
        self.last_drain = Some(Instant::now());
        let sent = op.clone();
        self.run(
            move |s| op.send(s),
            move |app, result| {
                if !app.finish_write(result.as_ref().err()) {
                    return;
                }
                match result {
                    Ok(Some((local, real))) => app.remap(&local, &real),
                    Ok(None) => {}
                    // What it would have made never exists: forget what depended on it.
                    Err(_) => {
                        if let Some(made) = sent.creates() {
                            app.outbox.forget(made);
                            app.store.remove_task(made);
                            app.store.remove_folder(made);
                            app.fix_selection();
                        }
                    }
                }
                app.save_outbox();
                if app.outbox.is_empty() {
                    app.sync();
                } else {
                    app.drain();
                }
            },
        );
    }

    fn finish_write(&mut self, error: Option<&mstodo_api::Error>) -> bool {
        if let Some(e) = error {
            if self.defer_write(e) {
                self.outbox.finish(false);
                if e.is_offline() {
                    self.status = Status::Error("Offline".into());
                }
                return false;
            }
            log::warn!("outbox: dropping a change the server refused: {e}");
            if !matches!(e, mstodo_api::Error::Status(404)) {
                self.toast(format!("A change made offline was refused: {e}"));
            }
        }
        self.outbox.finish(true);
        true
    }

    /// The server made `real` for `local`: swap it in the store, the queue and the UI's pointers.
    fn remap(&mut self, local: &str, real: &str) {
        self.store.remap_id(local, real);
        self.outbox.remap(local, real);
        for slot in [&mut self.selected, &mut self.cursor] {
            if slot.as_deref() == Some(local) {
                *slot = Some(real.to_string());
            }
        }
        if self.view == View::Folder(local.to_string()) {
            self.view = View::Folder(real.to_string());
        }
    }

    pub(super) fn fail(&mut self, what: &str, error: mstodo_api::Error) {
        log::warn!("{what}: {error}");
        let msg = format!("{what} failed: {error}");
        self.toast(msg.clone());
        self.status = Status::Error(msg);
    }

    /// Run a blocking call off the UI thread, then `done` on it with the result.
    pub(super) fn run<T: Send + 'static>(
        &mut self,
        call: impl FnOnce(&Session) -> mstodo_api::Result<T> + Send + 'static,
        done: impl FnOnce(&mut State, mstodo_api::Result<T>) + Send + 'static,
    ) -> bool {
        let Some(session) = self.session.clone() else {
            self.status = Status::Error("Not connected yet: changes are not saved".into());
            return false;
        };
        self.jobs.spawn(
            move || call(&session),
            |app, result| {
                done(app, result);
                app.save();
            },
        );
        true
    }

    /// A task event carrying the task is applied as is (unless our own edits to it are still on
    /// their way); anything else asks for a reload a moment later, so a burst makes one reload.
    pub(super) fn on_realtime(&mut self, event: RealtimeEvent) {
        let upsert = matches!(event.operation.as_deref(), Some("Created" | "Updated"));
        let task = event
            .payload
            .filter(|_| event.kind == "Task" && upsert)
            .and_then(|p| serde_json::from_value::<Task>(p).ok());
        match task {
            Some(task) if self.pending.is_busy(&task.id) || self.outbox.touches(&task.id) => {}
            Some(task) => self.store.upsert_task(task),
            None if event.kind == "Setting" || self.waiting_for_service() => {}
            None => {
                log::info!(
                    "realtime {} {:?}: no task to apply, reloading soon",
                    event.kind,
                    event.operation
                );
                self.sync_due = Some(Instant::now() + Duration::from_secs(2));
            }
        }
    }

    /// Hold the rows where they are for a moment, so the next click lands on what was under it.
    pub(super) fn freeze(&mut self) {
        let shown = match &self.frozen {
            Some((view, ids, _)) if *view == self.view => ids.clone(),
            _ => {
                let (open, done) = self.store.sections(&self.view, today(), &[]);
                let mark = |rows: Vec<&Task>, done| {
                    rows.into_iter()
                        .map(|t| (t.id.clone(), done))
                        .collect::<Vec<_>>()
                };
                [mark(open, false), mark(done, true)].concat()
            }
        };
        let until = Instant::now() + Duration::from_millis(1500);
        self.frozen = Some((self.view.clone(), shown, until));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Jobs, scenes::demo};
    use mstodo_api::Error;

    #[test]
    fn service_unavailable_preserves_cache_and_backs_off_until_recovery() {
        let mut app = demo(Jobs::manual());
        for secs in [15, 30, 60, 120, 240, 300, 300] {
            app.sync_due = None;
            app.finish_sync(Err(Error::Status(503)));
            assert_eq!(app.retry_secs, secs);
            assert!(app.waiting_for_service());
            assert!(app.store.task("t1").is_some());
        }
        app.sync_due = None;
        app.finish_sync(Ok((app.store.clone(), vec![])));
        assert_eq!(app.retry_secs, 0);
        assert!(matches!(app.status, Status::Synced(_)));
    }

    #[test]
    fn service_unavailable_keeps_the_front_change_for_retry() {
        let mut app = demo(Jobs::manual());
        app.queue(Op::DeleteTask { task: "t1".into() });
        app.outbox.start().unwrap();
        assert!(!app.finish_write(Some(&Error::Status(503))));
        assert!(app.waiting_for_service());
        assert_eq!(app.outbox_len(), 1);
        assert!(matches!(app.outbox.start(), Some(Op::DeleteTask {task}) if task == "t1"));
        assert!(app.finish_write(Some(&Error::Status(404))));
        assert_eq!(app.outbox_len(), 0);
    }
}
