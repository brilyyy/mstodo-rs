//! Connection, sync, realtime, the periodic tick and incoming commands.

use super::*;

impl TodoApp {
    pub(super) fn connect(&mut self, cx: &mut Context<Self>) {
        if self.connecting.is_some() {
            return;
        }
        // Taken by a connect in flight, or the sign-in page never started (status says why).
        let Some(broker) = self.broker.take() else {
            return;
        };
        self.connecting = Some(Instant::now());
        self.status = Status::Connecting;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { Session::connect(broker) })
                .await;
            this.update(cx, |app, cx| {
                app.connecting = None;
                match result {
                    Ok(session) => {
                        let session = Arc::new(session);
                        app.start_realtime(&session);
                        app.session = Some(session);
                        app.sync(cx);
                    }
                    Err((e, broker)) => {
                        app.broker = Some(broker);
                        app.status = Status::Error(format!("Not connected: {e}"));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn start_realtime(&mut self, session: &Arc<Session>) {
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

    /// Reload everything. Quiet once synced: the status line keeps "Synced" meanwhile.
    pub(super) fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            return self.connect(cx);
        };
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.sync_due = None;
        if !matches!(self.status, Status::Synced(_)) {
            self.status = Status::Syncing;
        }
        self.last_sync = Some(Timestamp::now());
        let previous = self.store.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.load_all(&previous) })
                .await;
            this.update(cx, |app, cx| {
                app.syncing = false;
                match result {
                    Ok((mut store, failed)) => {
                        // Edits still on their way would flash back to the server's old values.
                        app.pending.reapply(&mut store);
                        app.store = store;
                        app.status = if failed.is_empty() {
                            Status::Synced(Timestamp::now())
                        } else {
                            // Their tasks are the old ones: say so, not "Synced".
                            let msg = format!("Couldn't refresh {}", failed.join(", "));
                            app.toast = Some(msg.clone());
                            Status::Error(msg)
                        };
                        app.fix_selection();
                        app.save();
                    }
                    Err(e) => app.status = Status::Error(format!("Sync failed: {e}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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

    pub(super) fn fail(&mut self, what: &str, error: mstodo_api::Error) {
        log::warn!("{what}: {error}");
        let msg = format!("{what} failed: {error}");
        self.toast = Some(msg.clone());
        self.status = Status::Error(msg);
    }

    /// Run a blocking call off the UI thread, then `done` on it with the result.
    pub(super) fn run<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&Session) -> mstodo_api::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, mstodo_api::Result<T>, &mut Context<Self>) + 'static,
    ) -> bool {
        let Some(session) = self.session.clone() else {
            self.status = Status::Error("Not connected yet: changes are not saved".into());
            cx.notify();
            return false;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { call(&session) })
                .await;
            this.update(cx, |app, cx| {
                done(app, result, cx);
                app.save();
                cx.notify();
            })
            .ok();
        })
        .detach();
        true
    }

    pub(super) fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(signin) = &mut self.signin {
            signin.poll(cx);
        }
        // The status line's "Show sign-in page" appears once the wait gets long.
        if self
            .connecting
            .is_some_and(|at| at.elapsed() >= SIGN_IN_HINT_AFTER)
        {
            cx.notify();
        }
        while let Ok(command) = self.channels.commands.try_recv() {
            self.command(command, window, cx);
        }
        while let Ok(event) = self.channels.tray.try_recv() {
            match event {
                TrayEvent::Command(command) => self.command(command, window, cx),
                TrayEvent::Quit => self.quit(cx),
            }
        }
        if let Some(msg) = self.toast.take() {
            window.push_notification(Notification::error(msg), cx);
        }
        if let Some(msg) = self.info.take() {
            window.push_notification(Notification::info(msg), cx);
        }
        if self
            .window_dirty
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(600))
        {
            self.save_window_state();
        }
        let now = Timestamp::now();
        let events: Vec<RealtimeEvent> = self
            .realtime
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            self.on_realtime(event, cx);
        }
        let age = self
            .last_sync
            .map_or(i64::MAX, |t| now.as_second() - t.as_second());
        if self.session.is_some() && age > 5 * 60 && self.sync_due.is_none() {
            self.sync_due = Some(Instant::now());
        }
        if self.sync_due.is_some_and(|due| Instant::now() >= due) && self.pending.is_empty() {
            self.sync(cx);
        }
        if self
            .frozen
            .as_ref()
            .is_some_and(|(_, _, until)| Instant::now() >= *until)
        {
            self.frozen = None;
            cx.notify();
        }
        let due: Vec<String> = self
            .store
            .reminders_between(self.reminders_checked, now)
            .iter()
            .map(|t| t.subject.clone())
            .collect();
        self.reminders_checked = now;
        if !due.is_empty() {
            std::thread::spawn(move || {
                for subject in due {
                    let shown = notify_rust::Notification::new()
                        .appname("mstodo")
                        .summary("Reminder")
                        .body(&subject)
                        .icon("mstodo-rs")
                        .show();
                    if let Err(e) = shown {
                        log::warn!("reminder notification: {e}");
                    }
                }
            });
        }
    }

    /// A task event carrying the task is applied as is (unless our own edits to it are still on
    /// their way); anything else asks for a reload a moment later, so a burst makes one reload.
    pub(super) fn on_realtime(&mut self, event: RealtimeEvent, cx: &mut Context<Self>) {
        let upsert = matches!(event.operation.as_deref(), Some("Created" | "Updated"));
        let task = event
            .payload
            .filter(|_| event.kind == "Task" && upsert)
            .and_then(|p| serde_json::from_value::<Task>(p).ok());
        match task {
            Some(task) if self.pending.is_busy(&task.id) => {}
            Some(task) => {
                self.store.upsert_task(task);
                cx.notify();
            }
            None if event.kind == "Setting" => {}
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

    pub(super) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::Toggle if window.is_window_active() => window.minimize_window(),
            Command::Show | Command::Toggle => window.activate_window(),
            Command::NewTodo => {
                window.activate_window();
                self.new_task
                    .update(cx, |input, cx| input.focus(window, cx));
            }
        }
    }
}
