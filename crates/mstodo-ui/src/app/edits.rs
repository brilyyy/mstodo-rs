//! Selection and task edits (optimistic, saved through the per-task queue).

use super::clock::{now_local, today};
use super::{Inputs, State, Status};
use crate::platform::sound::{self, Sound};
use jiff::Timestamp;
use jiff::civil::Date;
use mstodo_api::patch;
use mstodo_core::outbox::{self, Op};
use mstodo_core::store::writable;
use mstodo_core::{View, nav, note, time};
use serde_json::Value;

/// Told the new task's id, or why it could not be made.
pub type Created = Box<dyn FnOnce(&mut State, Result<String, String>) + Send>;

impl State {
    pub fn select_view(&mut self, view: View) {
        if let View::Folder(id) = &view
            && let Some(folder) = self.store.folder(id)
        {
            let name = folder.name.clone();
            self.inputs.list_name.replace_text(name);
        }
        self.view = view;
        self.close_detail();
        self.cursor = None;
        self.frozen = None;
        self.prefix_filter = None;
        self.drawer_open = false;
    }

    /// Save what was typed in the detail pane and not saved yet: leaving must not drop it.
    pub fn flush_detail(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(task) = self.store.task(&id) else {
            return;
        };
        let stored_note = task.body.as_ref().map(note::body_text).unwrap_or_default();
        let note_changed = self.inputs.note.text.trim_end() != stored_note;
        let typed_title = Inputs::typed(&self.inputs.title);
        let title_changed = !typed_title.is_empty() && typed_title != task.subject;
        let mut patches = Vec::new();
        if note_changed {
            patches.push(patch::note(&self.inputs.note.text, Timestamp::now()));
        }
        if title_changed {
            patches.push(patch::subject(&typed_title));
        }
        if !patches.is_empty() {
            self.edit_task(&id, patch::merge(patches));
        }
    }

    pub fn close_detail(&mut self) {
        self.flush_detail();
        self.selected = None;
    }

    pub fn select_task(&mut self, id: &str) {
        if self.selected.as_deref() != Some(id) {
            self.flush_detail();
        }
        let Some(task) = self.store.task(id) else {
            return;
        };
        let (subject, text, due) = (
            task.subject.clone(),
            task.body.as_ref().map(note::body_text).unwrap_or_default(),
            time::due_date(task),
        );
        self.cursor = Some(id.to_string());
        self.selected = Some(id.to_string());
        self.inputs.title.replace_text(subject);
        self.inputs.note.replace_text(text);
        self.inputs
            .due
            .replace_text(due.map(|d| d.to_string()).unwrap_or_default());
    }

    /// The detail pane opens only on purpose: the row's detail button opens it, or closes it again.
    pub fn toggle_detail(&mut self, id: &str) {
        if self.selected.as_deref() == Some(id) {
            self.close_detail();
        } else {
            self.select_task(id);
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

    fn default_folder(&self) -> Option<String> {
        self.store
            .folders
            .iter()
            .find(|f| f.is_default_folder)
            .map(|f| f.id.clone())
    }

    // ---- task edits ----

    /// Show the edit at once, then save it; edits to one task go out one request at a time.
    pub fn edit_task(&mut self, id: &str, patch: Value) {
        if self.store.task(id).is_none() {
            return;
        }
        self.freeze();
        self.store.apply_patch(id, &patch);
        // An edit whose earlier ones are still in flight must go behind them, not past them.
        if self.offline_mode() && !self.pending.is_busy(id) {
            let folder = self.store.task(id).map(|t| t.parent_folder_id.clone());
            if let Some(folder) = folder {
                let task = id.to_string();
                self.queue(Op::Patch {
                    folder,
                    task,
                    body: patch,
                });
            }
            return;
        }
        if let Some(body) = self.pending.push(id, patch) {
            self.send_edit(id.to_string(), body);
        }
    }

    fn send_edit(&mut self, id: String, body: Value) {
        let Some(folder) = self.store.task(&id).map(|t| t.parent_folder_id.clone()) else {
            self.pending.clear(&id);
            return;
        };
        let completing = body.get("Status").and_then(Value::as_str) == Some("Completed");
        let (call_id, call_folder) = (id.clone(), folder.clone());
        self.run(
            move |s| s.call(|c| c.update_task(&call_folder, &call_id, &body)),
            move |app, result| match result {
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
                        app.send_edit(id, next);
                    }
                    if refetch {
                        app.refresh_folder(folder);
                    }
                }
                Err(e) if app.defer_write(&e) => {
                    let body = app.pending.take(&id).unwrap_or_default();
                    app.queue(Op::Patch {
                        folder,
                        task: id,
                        body,
                    });
                }
                Err(e) => {
                    app.pending.clear(&id);
                    app.fail("Saving the task", e);
                    app.refresh_folder(folder);
                }
            },
        );
    }

    fn refresh_folder(&mut self, folder: String) {
        let id = folder.clone();
        self.run(
            move |s| s.call(|c| c.tasks(&id)),
            move |app, result| match result {
                Ok(tasks) => {
                    app.store.set_folder_tasks(&folder, tasks);
                    app.pending.reapply(&mut app.store);
                }
                Err(e) => app.fail("Reloading the list", e),
            },
        );
    }

    pub fn set_completed(&mut self, id: &str, done: bool) {
        let body = if done {
            patch::complete(&now_local())
        } else {
            patch::uncomplete()
        };
        self.edit_task(id, body);
    }

    /// The "add a task" field was submitted.
    pub fn add_task(&mut self) {
        let subject = Inputs::typed(&self.inputs.new_task);
        if subject.is_empty() {
            return;
        }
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
        if self.create_task(folder, subject, extra, None) {
            self.inputs.new_task.replace_text("");
        }
    }

    /// Create a task in `folder`, then apply `extra` to it; offline it waits in the outbox.
    /// `created` hears the new id (a `local-…` one when kept for later) or why it failed.
    pub fn create_task(
        &mut self,
        folder: String,
        subject: String,
        extra: Option<Value>,
        created: Option<Created>,
    ) -> bool {
        if self.offline_mode() {
            let id = self.queue_task(folder, subject, extra);
            if let Some(created) = created {
                created(self, Ok(id));
            }
            return true;
        }
        let args = (folder.clone(), subject.clone(), extra);
        self.run(
            move |s| s.call(|c| c.create_task(&folder, &subject, Timestamp::now())),
            move |app, result| {
                let outcome = match result {
                    Ok(task) => {
                        let id = task.id.clone();
                        app.store.upsert_task(task);
                        sound::play(Sound::Created);
                        // Through the edit queue, so a drop right here is kept, not lost.
                        if let Some(body) = args.2 {
                            app.edit_task(&id, body);
                        }
                        Ok(id)
                    }
                    Err(e) if app.defer_write(&e) => Ok(app.queue_task(args.0, args.1, args.2)),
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
    fn queue_task(&mut self, folder: String, subject: String, extra: Option<Value>) -> String {
        let local_id = outbox::new_id();
        self.queue(Op::CreateTask {
            local_id: local_id.clone(),
            folder: folder.clone(),
            subject,
        });
        if let Some(body) = extra {
            self.queue(Op::Patch {
                folder,
                task: local_id.clone(),
                body,
            });
        }
        local_id
    }

    /// The name field of the detail pane was submitted.
    pub fn rename_task(&mut self) {
        let subject = Inputs::typed(&self.inputs.title);
        if let (Some(id), false) = (self.selected.clone(), subject.is_empty()) {
            self.edit_task(&id, patch::subject(&subject));
        }
    }

    pub fn save_note(&mut self) {
        if let Some(id) = self.selected.clone() {
            let text = self.inputs.note.text.clone();
            self.edit_task(&id, patch::note(&text, Timestamp::now()));
        }
    }

    /// The due field was submitted: a `YYYY-MM-DD` date, or empty to clear it.
    pub fn submit_due(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let typed = Inputs::typed(&self.inputs.due);
        let day: Option<Date> = if typed.is_empty() {
            None
        } else if let Ok(day) = typed.parse() {
            Some(day)
        } else {
            self.toast("Dates look like 2026-12-31");
            return;
        };
        if self.store.task(&id).and_then(time::due_date) == day {
            return;
        }
        let body = match day {
            Some(day) => patch::due(day, now_local().time_zone()),
            None => patch::clear_due(),
        };
        self.edit_task(&id, body);
    }

    pub fn delete_task(&mut self, id: &str) {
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
        let id = id.to_string();
        if self.offline_mode() {
            self.queue(Op::DeleteTask { task: id });
            return;
        }
        let call_id = id.clone();
        self.run(
            move |s| s.call(|c| c.delete_task(&call_id)),
            move |app, result| match result {
                Ok(()) => {}
                Err(e) if app.defer_write(&e) => app.queue(Op::DeleteTask { task: id }),
                Err(e) => {
                    app.store.upsert_task(old);
                    app.fail("Deleting the task", e);
                }
            },
        );
    }

    /// The "add step" field was submitted.
    pub fn add_step(&mut self) {
        let subject = Inputs::typed(&self.inputs.new_step);
        let (Some(id), false) = (self.selected.clone(), subject.is_empty()) else {
            return;
        };
        let queue_step = |app: &mut State, task: String, subject: String| {
            app.queue(Op::AddStep {
                task,
                local_id: outbox::new_id(),
                subject,
            });
        };
        let started = if self.offline_mode() {
            queue_step(self, id, subject);
            true
        } else {
            let (task_id, text) = (id.clone(), subject.clone());
            self.run(
                move |s| s.call(|c| c.add_step(&task_id, &text, Timestamp::now())),
                move |app, result| match result {
                    Ok(step) => {
                        if let Some(mut task) = app.store.task(&id).cloned() {
                            task.subtasks.push(step);
                            app.store.upsert_task(task);
                        }
                    }
                    Err(e) if app.defer_write(&e) => queue_step(app, id, subject),
                    Err(e) => app.fail("Adding the step", e),
                },
            )
        };
        if started {
            self.inputs.new_step.replace_text("");
        }
    }

    pub fn set_step(&mut self, task_id: &str, step_id: &str, done: bool) {
        let Some(old) = self.store.task(task_id).cloned() else {
            return;
        };
        let mut task = old.clone();
        task.subtasks
            .iter_mut()
            .filter(|s| s.id == step_id)
            .for_each(|s| s.is_completed = done);
        self.store.upsert_task(task);
        let (t, s_id) = (task_id.to_string(), step_id.to_string());
        let op = Op::SetStep {
            task: t.clone(),
            step: s_id.clone(),
            done,
        };
        if self.offline_mode() {
            self.queue(op);
            return;
        }
        self.run(
            move |s| s.call(|c| c.set_step_completed(&t, &s_id, done)),
            move |app, result| match result {
                Ok(_) => {}
                Err(e) if app.defer_write(&e) => app.queue(op),
                Err(e) => {
                    app.store.upsert_task(old);
                    app.fail("Saving the step", e);
                }
            },
        );
    }

    pub fn toggle_my_day(&mut self, id: &str) {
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
        self.edit_task(id, body);
    }

    /// Whether the status line should offer the sign-in page.
    pub fn offer_sign_in(&self) -> bool {
        let waiting = self
            .connecting
            .is_some_and(|at| at.elapsed() >= super::SIGN_IN_HINT_AFTER);
        let failed = self.session.is_none() && matches!(self.status, Status::Error(_));
        self.signin.as_ref().is_some_and(|s| !s.showing()) && (waiting || failed)
    }

    pub fn today(&self) -> Date {
        today()
    }
}
