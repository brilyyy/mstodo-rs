//! Everything the UI shows: lists, their tasks, and the smart lists derived from task fields.

use crate::time::{day_of, due_date, reminder_at};
use jiff::Timestamp;
use jiff::civil::Date;
use mstodo_api::{Folder, Task};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// What the sidebar can select.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum View {
    MyDay,
    Important,
    Planned,
    Folder(String),
}

fn is_system(folder: &Folder) -> bool {
    folder.is_default_folder || folder.folder_type.is_some()
}

/// Tasks can be added to it: not Assigned to me or Flagged email.
pub fn writable(folder: &Folder) -> bool {
    folder.folder_type.is_none()
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Store {
    pub folders: Vec<Folder>,
    /// Tasks by folder id.
    pub tasks: HashMap<String, Vec<Task>>,
}

impl Store {
    /// Lists the service provides: the default list, Assigned to me, Flagged email.
    pub fn system_folders(&self) -> Vec<&Folder> {
        let rank = |f: &Folder| match f.folder_type.as_deref() {
            _ if f.is_default_folder => 0,
            _ if f.id == Folder::PLANNER => 1,
            Some(Folder::FLAGGED_EMAIL) => 2,
            _ => 3,
        };
        let mut folders: Vec<&Folder> = self.folders.iter().filter(|f| is_system(f)).collect();
        folders.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name)));
        folders
    }

    /// The user's own lists, in the order they chose (`OrderDateTime`).
    pub fn custom_folders(&self) -> Vec<&Folder> {
        let mut folders: Vec<&Folder> = self.folders.iter().filter(|f| !is_system(f)).collect();
        folders.sort_by(|a, b| {
            a.order_date_time
                .cmp(&b.order_date_time)
                .then_with(|| a.name.cmp(&b.name))
        });
        folders
    }

    /// Sidebar order: the service's lists, then the user's.
    pub fn sidebar_folders(&self) -> Vec<&Folder> {
        let mut folders = self.system_folders();
        folders.extend(self.custom_folders());
        folders
    }

    pub fn set_folder_order(&mut self, id: &str, order: String) {
        if let Some(folder) = self.folders.iter_mut().find(|f| f.id == id) {
            folder.order_date_time = Some(order);
        }
    }

    pub fn folder(&self, id: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn all_tasks(&self) -> impl Iterator<Item = &Task> {
        self.tasks.values().flatten()
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.all_tasks().find(|t| t.id == id)
    }

    /// Open tasks first (newest first, as the web app), then completed ones.
    pub fn view(&self, view: &View, today: Date) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = match view {
            View::Folder(id) => self
                .tasks
                .get(id)
                .map(|t| t.iter().collect())
                .unwrap_or_default(),
            View::MyDay => self
                .all_tasks()
                .filter(|t| t.committed_day.as_deref().and_then(day_of) == Some(today))
                .collect(),
            View::Important => self
                .all_tasks()
                .filter(|t| t.is_important() && !t.is_completed())
                .collect(),
            View::Planned => self
                .all_tasks()
                .filter(|t| due_date(t).is_some() && !t.is_completed())
                .collect(),
        };
        match view {
            View::Planned => tasks.sort_by_key(|t| due_date(t)),
            _ => tasks.sort_by(|a, b| {
                a.is_completed()
                    .cmp(&b.is_completed())
                    .then_with(|| b.order_date_time.cmp(&a.order_date_time))
            }),
        }
        tasks
    }

    /// `view`, but rows already on screen keep their place (`shown`, in screen order) even when an
    /// edit would move them or drop them from the view; new rows go on top. Used for a moment after
    /// each click, so rows do not jump under the pointer.
    pub fn view_stable(&self, view: &View, today: Date, shown: &[String]) -> Vec<&Task> {
        let current = self.view(view, today);
        let mut rows: Vec<&Task> = current
            .iter()
            .copied()
            .filter(|t| !shown.contains(&t.id))
            .collect();
        rows.extend(shown.iter().filter_map(|id| self.task(id)));
        rows
    }

    /// `view_stable` split into (open, completed) sections. `shown` holds each row's id and whether
    /// it was in the completed section; such a row keeps its section while it is held, so
    /// completing a task does not move it across sections under the pointer.
    pub fn sections(
        &self,
        view: &View,
        today: Date,
        shown: &[(String, bool)],
    ) -> (Vec<&Task>, Vec<&Task>) {
        let ids: Vec<String> = shown.iter().map(|(id, _)| id.clone()).collect();
        self.view_stable(view, today, &ids)
            .into_iter()
            .partition(|t| {
                let done = shown
                    .iter()
                    .find(|(id, _)| *id == t.id)
                    .map_or(t.is_completed(), |(_, done)| *done);
                !done
            })
    }

    /// Open-task count for the sidebar.
    pub fn count(&self, view: &View, today: Date) -> usize {
        self.view(view, today)
            .iter()
            .filter(|t| !t.is_completed())
            .count()
    }

    /// A list that could not be reloaded keeps the tasks it had: an empty list would be a lie.
    pub fn keep_tasks_from(&mut self, previous: &Store, folder_id: &str) {
        if let Some(old) = previous.tasks.get(folder_id) {
            self.tasks.insert(folder_id.to_string(), old.clone());
        }
    }

    pub fn set_folder_tasks(&mut self, folder_id: &str, tasks: Vec<Task>) {
        self.tasks.insert(folder_id.to_string(), tasks);
    }

    pub fn upsert_task(&mut self, task: Task) {
        let list = self.tasks.entry(task.parent_folder_id.clone()).or_default();
        match list.iter_mut().find(|t| t.id == task.id) {
            Some(slot) => *slot = task,
            None => list.push(task),
        }
    }

    pub fn remove_task(&mut self, id: &str) -> Option<Task> {
        for list in self.tasks.values_mut() {
            if let Some(i) = list.iter().position(|t| t.id == id) {
                return Some(list.remove(i));
            }
        }
        None
    }

    /// The server made `new` for what was `old` locally: a list, task or step.
    pub fn remap_id(&mut self, old: &str, new: &str) {
        let swap = |id: &mut String| {
            if id == old {
                *id = new.to_string();
            }
        };
        self.folders.iter_mut().for_each(|f| swap(&mut f.id));
        if let Some(tasks) = self.tasks.remove(old) {
            self.tasks.insert(new.to_string(), tasks);
        }
        for task in self.tasks.values_mut().flatten() {
            swap(&mut task.id);
            swap(&mut task.parent_folder_id);
            task.subtasks.iter_mut().for_each(|s| swap(&mut s.id));
        }
    }

    pub fn upsert_folder(&mut self, folder: Folder) {
        match self.folders.iter_mut().find(|f| f.id == folder.id) {
            Some(slot) => *slot = folder,
            None => self.folders.push(folder),
        }
    }

    pub fn remove_folder(&mut self, id: &str) {
        self.folders.retain(|f| f.id != id);
        self.tasks.remove(id);
    }

    /// Open tasks whose reminder falls in `(after, until]`: call with the previous check time so
    /// each reminder fires once and reminders missed while the app was closed stay quiet.
    pub fn reminders_between(&self, after: Timestamp, until: Timestamp) -> Vec<&Task> {
        self.all_tasks()
            .filter(|t| !t.is_completed())
            .filter(|t| reminder_at(t).is_some_and(|at| at > after && at <= until))
            .collect()
    }

    /// Optimistic edit: apply a PATCH body (`mstodo_api::patch`) to the local task. Returns the old
    /// task for rollback. Patch keys are the task's own wire fields, so a JSON merge does it.
    pub fn apply_patch(&mut self, id: &str, patch: &Value) -> Option<Task> {
        let old = self.task(id)?.clone();
        let mut value = serde_json::to_value(&old).ok()?;
        if let (Value::Object(target), Value::Object(changes)) = (&mut value, patch) {
            for (k, v) in changes {
                target.insert(k.clone(), v.clone());
            }
        }
        let new: Task = serde_json::from_value(value).ok()?;
        self.upsert_task(new);
        Some(old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use mstodo_api::patch;

    /// Two tasks from a throwaway list: a completed weekly task (important, in My Day on 2026-11-27,
    /// due 2026-11-28) and its next open occurrence (due 2026-12-05).
    fn store() -> Store {
        let page: Value = serde_json::from_str(include_str!(
            "../../mstodo-api/tests/fixtures/tasks_page.json"
        ))
        .unwrap();
        let tasks: Vec<Task> = serde_json::from_value(page["Value"].clone()).unwrap();
        let mut store = Store::default();
        store.set_folder_tasks(&tasks[0].parent_folder_id.clone(), tasks);
        store
    }

    fn open_id(s: &Store) -> String {
        s.all_tasks()
            .find(|t| !t.is_completed())
            .unwrap()
            .id
            .clone()
    }

    #[test]
    fn smart_lists() {
        let s = store();
        let today = date(2026, 11, 27);
        assert_eq!(s.view(&View::MyDay, today).len(), 1);
        assert_eq!(s.view(&View::MyDay, date(2026, 11, 28)).len(), 0);
        let important = s.view(&View::Important, today);
        assert!(important.iter().all(|t| !t.is_completed()));
        let planned = s.view(&View::Planned, today);
        assert_eq!(planned.len(), 1);
        assert_eq!(crate::time::due_date(planned[0]), Some(date(2026, 12, 5)));
        let folder = s.view(&View::Folder("id-1".into()), today);
        assert!(!folder[0].is_completed(), "open tasks come first");
        assert_eq!(s.count(&View::Folder("id-1".into()), today), 1);
    }

    #[test]
    fn optimistic_patch_and_rollback() {
        let mut s = store();
        let id = open_id(&s);
        let old = s
            .apply_patch(
                &id,
                &patch::merge([
                    patch::subject("new"),
                    patch::my_day(date(2026, 12, 1), jiff::Timestamp::UNIX_EPOCH),
                ]),
            )
            .unwrap();
        assert_eq!(s.task(&id).unwrap().subject, "new");
        assert_eq!(s.view(&View::MyDay, date(2026, 12, 1)).len(), 1);
        s.upsert_task(old);
        assert_ne!(s.task(&id).unwrap().subject, "new");
    }

    #[test]
    fn complete_moves_out_of_planned() {
        let mut s = store();
        let id = open_id(&s);
        let now = date(2026, 11, 27)
            .at(9, 0, 0, 0)
            .in_tz("Asia/Jakarta")
            .unwrap();
        s.apply_patch(&id, &patch::complete(&now)).unwrap();
        assert!(s.task(&id).unwrap().is_completed());
        assert!(s.view(&View::Planned, date(2026, 11, 27)).is_empty());
    }

    #[test]
    fn stable_view_keeps_rows_in_place() {
        let mut s = store();
        let today = date(2026, 11, 27);
        let view = View::Folder("id-1".into());
        let shown: Vec<String> = s.view(&view, today).iter().map(|t| t.id.clone()).collect();
        let open = open_id(&s);
        // Completing the open task would sort it below the completed one; held in place instead.
        let now = today.at(9, 0, 0, 0).in_tz("Asia/Jakarta").unwrap();
        s.apply_patch(&open, &patch::complete(&now)).unwrap();
        let ids = |rows: Vec<&Task>| rows.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(s.view_stable(&view, today, &shown)), shown);
        // Important hides completed tasks, but a row on screen stays until the moment passes.
        let important: Vec<String> = vec![open.clone()];
        assert_eq!(
            ids(s.view_stable(&View::Important, today, &important)),
            important
        );
        assert!(s.view(&View::Important, today).is_empty());
    }

    #[test]
    fn sections_split_and_hold() {
        let mut s = store();
        let today = date(2026, 11, 27);
        let view = View::Folder("id-1".into());
        let ids = |rows: Vec<&Task>| rows.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        let (open, done) = s.sections(&view, today, &[]);
        assert!(open.iter().all(|t| !t.is_completed()) && !open.is_empty());
        assert!(done.iter().all(|t| t.is_completed()) && !done.is_empty());
        let held: Vec<(String, bool)> = ids(open)
            .into_iter()
            .map(|id| (id, false))
            .chain(ids(done).into_iter().map(|id| (id, true)))
            .collect();
        let open_id = open_id(&s);
        let now = today.at(9, 0, 0, 0).in_tz("Asia/Jakarta").unwrap();
        s.apply_patch(&open_id, &patch::complete(&now)).unwrap();
        // Held: the task just completed stays in the open section.
        let (open, _) = s.sections(&view, today, &held);
        assert!(ids(open).contains(&open_id));
        // Released: it moves to the completed section.
        let (open, done) = s.sections(&view, today, &[]);
        assert!(open.is_empty());
        assert!(ids(done).contains(&open_id));
    }

    #[test]
    fn reminders_fire_once_in_their_window() {
        let mut s = store();
        let id = open_id(&s);
        let at: Timestamp = "2026-12-05T02:00:00Z".parse().unwrap();
        s.apply_patch(&id, &patch::reminder(at)).unwrap();
        let before: Timestamp = "2026-12-05T01:59:00Z".parse().unwrap();
        let after: Timestamp = "2026-12-05T02:01:00Z".parse().unwrap();
        assert_eq!(s.reminders_between(before, after).len(), 1);
        assert!(
            s.reminders_between(after, "2026-12-05T03:00:00Z".parse().unwrap())
                .is_empty()
        );
        assert!(
            s.reminders_between(at, after).is_empty(),
            "window start is exclusive"
        );
    }

    #[test]
    fn sidebar_groups_service_lists_before_the_users_in_their_order() {
        let folder = |id: &str, name: &str, default: bool, kind: Option<&str>, order: &str| {
            serde_json::from_value::<Folder>(serde_json::json!({
                "Id": id, "Name": name, "IsDefaultFolder": default,
                "FolderType": kind, "OrderDateTime": order,
            }))
            .unwrap()
        };
        let store = Store {
            folders: vec![
                folder("c2", "Zeta", false, None, "2026-01-02T00:00:00Z"),
                folder(
                    "flag",
                    "Flagged Emails",
                    false,
                    Some(Folder::FLAGGED_EMAIL),
                    "2026-01-01T00:00:00Z",
                ),
                folder("c1", "Alpha", false, None, "2026-01-03T00:00:00Z"),
                folder(
                    Folder::PLANNER,
                    "Assigned to Me",
                    false,
                    Some("com.microsoft.planner"),
                    "2026-01-09T00:00:00Z",
                ),
                folder("def", "Tasks", true, None, "2026-01-05T00:00:00Z"),
            ],
            ..Store::default()
        };
        let names = |v: Vec<&Folder>| v.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(store.system_folders()),
            ["Tasks", "Assigned to Me", "Flagged Emails"]
        );
        // By order, not by name: Zeta was ordered before Alpha.
        assert_eq!(names(store.custom_folders()), ["Zeta", "Alpha"]);
        assert_eq!(names(store.sidebar_folders()).len(), 5);
        let mut store = store;
        store.set_folder_order("c2", "2026-02-01T00:00:00Z".into());
        assert_eq!(names(store.custom_folders()), ["Alpha", "Zeta"]);
    }

    #[test]
    fn failed_reload_keeps_the_old_tasks() {
        let previous = store();
        let mut fresh = Store::default();
        fresh.keep_tasks_from(&previous, "id-1");
        assert_eq!(fresh.tasks["id-1"].len(), previous.tasks["id-1"].len());
        fresh.keep_tasks_from(&previous, "unknown");
        assert!(!fresh.tasks.contains_key("unknown"));
    }

    #[test]
    fn upsert_and_remove() {
        let mut s = store();
        let id = open_id(&s);
        let task = s.remove_task(&id).unwrap();
        assert!(s.task(&id).is_none());
        s.upsert_task(task);
        assert!(s.task(&id).is_some());
        s.remove_folder("id-1");
        assert_eq!(s.all_tasks().count(), 0);
    }
}
