//! Selection and task edits (optimistic, saved through the per-task queue).

use super::*;

/// Told the new task's id, or why it could not be made.
pub(super) type Created = Box<dyn FnOnce(&mut TodoApp, Result<String, String>)>;

impl TodoApp {
    pub(super) fn select_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if let View::Folder(id) = &view
            && let Some(folder) = self.store.folder(id)
        {
            let name = folder.name.clone();
            self.list_name
                .update(cx, |input, cx| input.set_value(name, window, cx));
        }
        self.view = view;
        self.close_detail(cx);
        self.cursor = None;
        self.frozen = None;
        self.prefix_filter = None;
        self.drawer_open = false;
        cx.notify();
    }

    /// Save what was typed in the detail pane and not saved yet: leaving must not drop it.
    pub(super) fn flush_detail(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(task) = self.store.task(&id) else {
            return;
        };
        let stored_note = task.body.as_ref().map(note::body_text).unwrap_or_default();
        let note_changed = self.note.read(cx).value().trim_end() != stored_note;
        let typed_title = value(&self.title, cx);
        let title_changed = !typed_title.is_empty() && typed_title != task.subject;
        let mut patches = Vec::new();
        if note_changed {
            let text = self.note.read(cx).value().to_string();
            patches.push(patch::note(&text, Timestamp::now()));
        }
        if title_changed {
            patches.push(patch::subject(&typed_title));
        }
        if !patches.is_empty() {
            self.edit_task(&id, patch::merge(patches), cx);
        }
    }

    pub(super) fn close_detail(&mut self, cx: &mut Context<Self>) {
        self.flush_detail(cx);
        self.selected = None;
    }

    pub(super) fn select_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() != Some(id) {
            self.flush_detail(cx);
        }
        let Some(task) = self.store.task(id) else {
            return;
        };
        let (subject, text, due) = (
            task.subject.clone(),
            task.body.as_ref().map(note::body_text).unwrap_or_default(),
            time::due_date(task),
        );
        self.selected = Some(id.to_string());
        self.title
            .update(cx, |input, cx| input.set_value(subject, window, cx));
        self.note
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.due.update(cx, |picker, cx| {
            picker.set_date(PickerDate::Single(due), window, cx)
        });
        cx.notify();
    }

    /// The detail pane opens only on purpose: the row's detail button opens it, or closes it again.
    pub(super) fn toggle_detail(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(id) {
            self.close_detail(cx);
            cx.notify();
        } else {
            self.select_task(id, window, cx);
        }
    }

    pub(super) fn fix_selection(&mut self) {
        if self
            .selected
            .as_deref()
            .is_some_and(|id| self.store.task(id).is_none())
        {
            self.selected = None;
        }
        if self
            .cursor
            .as_deref()
            .is_some_and(|id| self.store.task(id).is_none())
        {
            self.cursor = None;
        }
        if let View::Folder(id) = &self.view
            && self.store.folder(id).is_none()
        {
            self.view = View::MyDay;
        }
    }

    pub(super) fn default_folder(&self) -> Option<String> {
        self.store
            .folders
            .iter()
            .find(|f| f.is_default_folder)
            .map(|f| f.id.clone())
    }

    // ---- task edits ----

    /// Show the edit at once, then save it; edits to one task go out one request at a time.
    pub(super) fn edit_task(&mut self, id: &str, patch: Value, cx: &mut Context<Self>) {
        if self.store.task(id).is_none() {
            return;
        }
        self.freeze();
        self.store.apply_patch(id, &patch);
        cx.notify();
        // An edit whose earlier ones are still in flight must go behind them, not past them.
        if self.offline_mode() && !self.pending.is_busy(id) {
            let folder = self.store.task(id).map(|t| t.parent_folder_id.clone());
            if let Some(folder) = folder {
                let task = id.to_string();
                self.queue(
                    Op::Patch {
                        folder,
                        task,
                        body: patch,
                    },
                    cx,
                );
            }
            return;
        }
        if let Some(body) = self.pending.push(id, patch) {
            self.send_edit(id.to_string(), body, cx);
        }
    }

    pub(super) fn send_edit(&mut self, id: String, body: Value, cx: &mut Context<Self>) {
        let Some(folder) = self.store.task(&id).map(|t| t.parent_folder_id.clone()) else {
            self.pending.clear(&id);
            return;
        };
        let completing = body.get("Status").and_then(Value::as_str) == Some("Completed");
        let (call_id, call_folder) = (id.clone(), folder.clone());
        self.run(
            cx,
            move |s| s.call(|c| c.update_task(&call_folder, &call_id, &body)),
            move |app, result, cx| match result {
                Ok(task) => {
                    if completing {
                        sound::play(Sound::Completed);
                    }
                    // Completing a repeating task: the same id moves to the next due date and the
                    // server adds a completed copy, which only a reload brings in.
                    let refetch = completing && task.recurrence_type().is_some();
                    app.store.upsert_task(task);
                    // Edits made meanwhile: show them over the answer and send them merged.
                    if let Some(next) = app.pending.done(&id) {
                        app.store.apply_patch(&id, &next);
                        app.send_edit(id, next, cx);
                    }
                    if refetch {
                        app.refresh_folder(folder, cx);
                    }
                }
                Err(e) if e.is_offline() => {
                    let body = app.pending.take(&id).unwrap_or_default();
                    app.queue(
                        Op::Patch {
                            folder,
                            task: id,
                            body,
                        },
                        cx,
                    );
                }
                Err(e) => {
                    app.pending.clear(&id);
                    app.fail("Saving the task", e);
                    app.refresh_folder(folder, cx);
                }
            },
        );
    }

    pub(super) fn refresh_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let id = folder.clone();
        self.run(
            cx,
            move |s| s.call(|c| c.tasks(&id)),
            move |app, result, _| match result {
                Ok(tasks) => {
                    app.store.set_folder_tasks(&folder, tasks);
                    app.pending.reapply(&mut app.store);
                }
                Err(e) => app.fail("Reloading the list", e),
            },
        );
    }

    pub(super) fn set_completed(&mut self, id: &str, done: bool, cx: &mut Context<Self>) {
        let body = if done {
            patch::complete(&now_local())
        } else {
            patch::uncomplete()
        };
        self.edit_task(id, body, cx);
    }

    pub(super) fn add_task(
        &mut self,
        subject: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = match &self.view {
            View::Folder(id) if self.store.folder(id).is_some_and(writable) => Some(id.clone()),
            _ => self.default_folder(),
        };
        let Some(folder) = folder else { return };
        let now = now_local();
        // Adding from a smart list puts the task in it, as the web app does.
        let extra = match self.view {
            View::MyDay => Some(patch::my_day(now.date(), now.timestamp())),
            View::Important => Some(patch::important(true)),
            View::Planned => Some(patch::due(now.date(), now.time_zone())),
            View::Folder(_) => None,
        };
        if self.create_task(folder, subject, extra, None, cx) {
            self.new_task
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// Create a task in `folder`, then apply `extra` to it; offline it waits in the outbox.
    /// `created` hears the new id (a `local-…` one when kept for later) or why it failed.
    pub(super) fn create_task(
        &mut self,
        folder: String,
        subject: String,
        extra: Option<Value>,
        created: Option<Created>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.offline_mode() {
            let id = self.queue_task(folder, subject, extra, cx);
            if let Some(created) = created {
                created(self, Ok(id));
            }
            return true;
        }
        let args = (folder.clone(), subject.clone(), extra);
        self.run(
            cx,
            move |s| s.call(|c| c.create_task(&folder, &subject, Timestamp::now())),
            move |app, result, cx| {
                let outcome = match result {
                    Ok(task) => {
                        let id = task.id.clone();
                        app.store.upsert_task(task);
                        sound::play(Sound::Created);
                        // Through the edit queue, so a drop right here is kept, not lost.
                        if let Some(body) = args.2 {
                            app.edit_task(&id, body, cx);
                        }
                        Ok(id)
                    }
                    Err(e) if e.is_offline() => Ok(app.queue_task(args.0, args.1, args.2, cx)),
                    Err(e) => {
                        let msg = format!("Adding the task failed: {e}");
                        app.fail("Adding the task", e);
                        Err(msg)
                    }
                };
                if let Some(created) = created {
                    created(app, outcome);
                }
            },
        )
    }

    /// Returns the task's local id.
    fn queue_task(
        &mut self,
        folder: String,
        subject: String,
        extra: Option<Value>,
        cx: &mut Context<Self>,
    ) -> String {
        let local_id = outbox::new_id();
        let first = Op::CreateTask {
            local_id: local_id.clone(),
            folder: folder.clone(),
            subject,
        };
        self.queue(first, cx);
        if let Some(body) = extra {
            self.queue(
                Op::Patch {
                    folder,
                    task: local_id.clone(),
                    body,
                },
                cx,
            );
        }
        local_id
    }

    pub(super) fn rename_task(&mut self, subject: String, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone() {
            self.edit_task(&id, patch::subject(&subject), cx);
        }
    }

    pub(super) fn save_note(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let text = self.note.read(cx).value().to_string();
        self.edit_task(&id, patch::note(&text, Timestamp::now()), cx);
    }

    pub(super) fn on_due(&mut self, event: &DatePickerEvent, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let DatePickerEvent::Change(value) = event;
        let PickerDate::Single(day) = value.date() else {
            return;
        };
        // Selecting a task sets the picker too; only real changes go to the server.
        if self.store.task(&id).and_then(time::due_date) == day {
            return;
        }
        let body = match day {
            Some(day) => patch::due(day, now_local().time_zone()),
            None => patch::clear_due(),
        };
        self.edit_task(&id, body, cx);
    }

    pub(super) fn delete_task(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.cursor.as_deref() == Some(id) {
            let rows = self.visible();
            self.cursor = nav::step(&rows, Some(id), true)
                .filter(|n| *n != id)
                .or_else(|| nav::step(&rows, Some(id), false))
                .filter(|n| *n != id)
                .cloned();
        }
        let Some(old) = self.store.remove_task(id) else {
            return;
        };
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        cx.notify();
        let id = id.to_string();
        if self.offline_mode() {
            self.queue(Op::DeleteTask { task: id }, cx);
            return;
        }
        let call_id = id.clone();
        self.run(
            cx,
            move |s| s.call(|c| c.delete_task(&call_id)),
            move |app, result, cx| match result {
                Ok(()) => {}
                Err(e) if e.is_offline() => app.queue(Op::DeleteTask { task: id }, cx),
                Err(e) => {
                    app.store.upsert_task(old);
                    app.fail("Deleting the task", e);
                }
            },
        );
    }

    pub(super) fn add_step(
        &mut self,
        subject: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let queue_step = |app: &mut Self, task: String, subject: String, cx: &mut Context<Self>| {
            let local_id = outbox::new_id();
            app.queue(
                Op::AddStep {
                    task,
                    local_id,
                    subject,
                },
                cx,
            );
        };
        let started = if self.offline_mode() {
            queue_step(self, id, subject, cx);
            true
        } else {
            let (task_id, text) = (id.clone(), subject.clone());
            self.run(
                cx,
                move |s| s.call(|c| c.add_step(&task_id, &text, Timestamp::now())),
                move |app, result, cx| match result {
                    Ok(step) => {
                        if let Some(mut task) = app.store.task(&id).cloned() {
                            task.subtasks.push(step);
                            app.store.upsert_task(task);
                        }
                    }
                    Err(e) if e.is_offline() => queue_step(app, id, subject, cx),
                    Err(e) => app.fail("Adding the step", e),
                },
            )
        };
        if started {
            self.new_step
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    pub(super) fn set_step(
        &mut self,
        task_id: &str,
        step_id: &str,
        done: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(old) = self.store.task(task_id).cloned() else {
            return;
        };
        let mut task = old.clone();
        task.subtasks
            .iter_mut()
            .filter(|s| s.id == step_id)
            .for_each(|s| s.is_completed = done);
        self.store.upsert_task(task);
        cx.notify();
        let (t, s_id) = (task_id.to_string(), step_id.to_string());
        let op = Op::SetStep {
            task: t.clone(),
            step: s_id.clone(),
            done,
        };
        if self.offline_mode() {
            self.queue(op, cx);
            return;
        }
        self.run(
            cx,
            move |s| s.call(|c| c.set_step_completed(&t, &s_id, done)),
            move |app, result, cx| match result {
                Ok(_) => {}
                Err(e) if e.is_offline() => app.queue(op, cx),
                Err(e) => {
                    app.store.upsert_task(old);
                    app.fail("Saving the step", e);
                }
            },
        );
    }

    pub(super) fn toggle_my_day(&mut self, id: &str, cx: &mut Context<Self>) {
        let now = now_local();
        let in_my_day = self
            .store
            .task(id)
            .and_then(|t| t.committed_day.as_deref().and_then(time::day_of))
            == Some(now.date());
        let body = if in_my_day {
            patch::remove_from_my_day()
        } else {
            patch::my_day(now.date(), now.timestamp())
        };
        self.edit_task(id, body, cx);
    }
}
