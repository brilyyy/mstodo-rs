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
                        // Changes made offline go first: a reload would only show them undone.
                        if app.outbox.is_empty() {
                            app.sync(cx);
                        } else {
                            app.drain(cx);
                        }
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
                        app.outbox.reapply(&mut store);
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

    /// Nowhere to send changes right now (or something earlier still waits): keep them instead.
    pub(super) fn offline_mode(&self) -> bool {
        self.session.is_none() || !self.outbox.is_empty()
    }

    /// Keep a change for later: show it, write it to disk, send it when the server answers.
    pub(super) fn queue(&mut self, op: Op, cx: &mut Context<Self>) {
        op.apply(&mut self.store);
        self.outbox.push(op);
        self.save_outbox();
        self.fix_selection();
        self.save();
        cx.notify();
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
    pub(super) fn drain(&mut self, cx: &mut Context<Self>) {
        if self.session.is_none() {
            return;
        }
        let Some(op) = self.outbox.start() else {
            return;
        };
        self.last_drain = Some(Instant::now());
        let sent = op.clone();
        self.run(
            cx,
            move |s| op.send(s),
            move |app, result, cx| {
                let done = match &result {
                    Ok(_) => true,
                    Err(e) if e.is_offline() => false,
                    Err(e) => {
                        log::warn!("outbox: dropping a change the server refused: {e}");
                        // A gone target (404) is nothing to report: the change has no meaning now.
                        if !matches!(e, mstodo_api::Error::Status(404)) {
                            app.toast = Some(format!("A change made offline was refused: {e}"));
                        }
                        true
                    }
                };
                app.outbox.finish(done);
                if !done {
                    app.status = Status::Error("Offline".into());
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
                    app.sync(cx);
                } else {
                    app.drain(cx);
                }
            },
        );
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
        // shortcut: MCP requests wait for this 500 ms tick; wake the app from the socket thread if agents find it slow.
        while let Ok((line, reply)) = self.channels.mcp.try_recv() {
            self.on_mcp(line, reply, cx);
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
        if !self.outbox.is_empty()
            && self
                .last_drain
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(15))
        {
            self.drain(cx);
        }
        if self.sync_due.is_some_and(|due| Instant::now() >= due)
            && self.pending.is_empty()
            && self.outbox.is_empty()
        {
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
            Some(task) if self.pending.is_busy(&task.id) || self.outbox.touches(&task.id) => {}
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
