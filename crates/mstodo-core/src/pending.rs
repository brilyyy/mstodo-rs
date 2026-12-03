//! Local task edits the server has not confirmed yet, one request in flight per task.
//!
//! Fast clicks on one task must not race: two PATCHes in flight can land in either order on the
//! server and their responses can come back swapped, so the UI would flip between values. Here the
//! first edit is sent at once, later ones wait and go out merged as one request when it returns.
//! After a full reload the waiting edits are applied again, so stale server data does not show.

use crate::store::Store;
use mstodo_api::patch;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default)]
struct Entry {
    in_flight: Option<Value>,
    queued: Vec<Value>,
}

#[derive(Default)]
pub struct Pending {
    tasks: HashMap<String, Entry>,
}

impl Pending {
    /// Record an edit (already applied to the store). Returns the body to send now, or `None`
    /// when a request for this task is in flight and the edit waits for it.
    pub fn push(&mut self, task: &str, body: Value) -> Option<Value> {
        let entry = self.tasks.entry(task.to_string()).or_default();
        if entry.in_flight.is_some() {
            entry.queued.push(body);
            None
        } else {
            entry.in_flight = Some(body.clone());
            Some(body)
        }
    }

    /// The in-flight request for `task` succeeded. Returns the waiting edits merged into one body
    /// to send next (also to apply over the server's answer), or `None` when nothing waits.
    pub fn done(&mut self, task: &str) -> Option<Value> {
        let entry = self.tasks.get_mut(task)?;
        if entry.queued.is_empty() {
            self.tasks.remove(task);
            return None;
        }
        let next = patch::merge(entry.queued.drain(..));
        entry.in_flight = Some(next.clone());
        Some(next)
    }

    /// The request failed: forget every edit of this task (the caller reloads it from the server).
    pub fn clear(&mut self, task: &str) {
        self.tasks.remove(task);
    }

    /// The request failed for lack of a connection: hand over every unconfirmed edit of this task
    /// merged into one body, for the outbox.
    pub fn take(&mut self, task: &str) -> Option<Value> {
        let entry = self.tasks.remove(task)?;
        Some(patch::merge(
            entry.in_flight.into_iter().chain(entry.queued),
        ))
    }

    pub fn is_busy(&self, task: &str) -> bool {
        self.tasks.contains_key(task)
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Apply every unconfirmed edit again, on a store freshly loaded from the server.
    pub fn reapply(&self, store: &mut Store) {
        for (task, entry) in &self.tasks {
            for body in entry.in_flight.iter().chain(&entry.queued) {
                store.apply_patch(task, body);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_request_in_flight_rest_merged() {
        let mut p = Pending::default();
        assert_eq!(
            p.push("t", patch::important(true)),
            Some(patch::important(true))
        );
        assert_eq!(p.push("t", patch::important(false)), None);
        assert_eq!(p.push("t", patch::subject("x")), None);
        assert!(
            p.push("other", patch::subject("y")).is_some(),
            "tasks are independent"
        );
        let next = p.done("t").unwrap();
        assert_eq!(next, json!({"Importance": "Normal", "Subject": "x"}));
        assert!(p.is_busy("t"));
        assert_eq!(p.done("t"), None);
        assert!(!p.is_busy("t"));
        p.clear("other");
        assert!(p.is_empty());
    }

    #[test]
    fn reapply_keeps_local_intent_over_a_stale_reload() {
        let page: Value = serde_json::from_str(include_str!(
            "../../mstodo-api/tests/fixtures/tasks_page.json"
        ))
        .unwrap();
        let tasks: Vec<mstodo_api::Task> = serde_json::from_value(page["Value"].clone()).unwrap();
        let id = tasks.iter().find(|t| !t.is_completed()).unwrap().id.clone();
        let mut store = Store::default();
        store.set_folder_tasks(&tasks[0].parent_folder_id.clone(), tasks);
        let mut p = Pending::default();
        p.push(&id, patch::subject("in flight"));
        p.push(&id, patch::important(false));
        p.reapply(&mut store);
        let t = store.task(&id).unwrap();
        assert_eq!(t.subject, "in flight");
        assert!(!t.is_important());
    }
}
