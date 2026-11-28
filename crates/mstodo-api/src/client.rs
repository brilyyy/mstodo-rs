//! Blocking todob2 client. Run it off the UI thread.

use crate::model::{Folder, Page, RealtimeEvent, Step, Task};
use crate::patch::millis;
use crate::{Auth, Error, Result};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::sync::RwLock;
use ureq::http::Request;

pub const BASE: &str = "https://substrate.office.com/todob2/api/v1";
const PAGE: &str = "maxPageSize=50";

pub struct Client {
    agent: ureq::Agent,
    auth: RwLock<Auth>,
}

/// Ids can hold `/` (base64); it must not split the path.
fn seg(id: &str) -> String {
    id.replace('/', "%2F")
}

impl Client {
    pub fn new(auth: Auth) -> Self {
        Client {
            agent: ureq::Agent::new_with_defaults(),
            auth: RwLock::new(auth),
        }
    }

    /// Swap in a fresh token from the broker.
    pub fn set_auth(&self, auth: Auth) {
        *self.auth.write().unwrap_or_else(|e| e.into_inner()) = auth;
    }

    fn send(
        &self,
        method: &str,
        url: &str,
        body: Option<&Value>,
    ) -> Result<ureq::http::Response<ureq::Body>> {
        let (token, anchor) = {
            let auth = self.auth.read().unwrap_or_else(|e| e.into_inner());
            (auth.token.clone(), auth.anchor.clone())
        };
        // The web app's headers (docs/todob2-api.md); the X-*Enabled ones unlock Planner and flagged email.
        let mut req = Request::builder()
            .method(method)
            .uri(url)
            .header("Authorization", format!("Bearer {token}"))
            .header("X-AnchorMailbox", anchor)
            .header("Origin", "https://to-do.office.com")
            .header("Accept", "application/json")
            .header("x-scenariotag", "ToDo-Web")
            .header("X-Todo-Request-Id", uuid::Uuid::new_v4().to_string())
            .header("X-PlannerEnabled", "True")
            .header("X-FlaggedListEnabled", "True")
            .header(
                "Prefer",
                r#"outlook.body-content-type="HTML", odata.maxpagesize=50, odata.track-changes"#,
            );
        let body = match body {
            Some(value) => {
                req = req.header("Content-Type", "application/json");
                serde_json::to_vec(value)?
            }
            None => Vec::new(),
        };
        Ok(self
            .agent
            .run(req.body(body).map_err(|e| Error::Request(e.to_string()))?)?)
    }

    fn json<T: DeserializeOwned>(
        &self,
        method: &str,
        url: &str,
        body: Option<&Value>,
    ) -> Result<T> {
        Ok(self.send(method, url, body)?.body_mut().read_json()?)
    }

    /// Every item of a list call: follow `DeltaLink` until a page comes back empty.
    fn all<T: DeserializeOwned>(&self, first: String) -> Result<Vec<T>> {
        let mut items = Vec::new();
        let mut url = first;
        // A runaway link would loop forever; 200 pages is 10 000 items.
        for _ in 0..200 {
            let page: Page<T> = self.json("GET", &url, None)?;
            if page.value.is_empty() {
                return Ok(items);
            }
            items.extend(page.value);
            match page.delta_link {
                Some(next) => url = next,
                None => return Ok(items),
            }
        }
        Ok(items)
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        self.all(format!("{BASE}/taskfolders?{PAGE}"))
    }

    /// All tasks of a list, completed ones included.
    pub fn tasks(&self, folder_id: &str) -> Result<Vec<Task>> {
        self.all(format!(
            "{BASE}/taskfolders/{}/tasks?{PAGE}",
            seg(folder_id)
        ))
    }

    pub fn create_folder(&self, name: &str, now: Timestamp) -> Result<Folder> {
        let body = json!({ "Name": name, "OrderDateTime": millis(now), "ShowCompletedTasks": true, "ThemeColor": "blue" });
        self.json("POST", &format!("{BASE}/taskfolders"), Some(&body))
    }

    pub fn rename_folder(&self, folder_id: &str, name: &str) -> Result<Folder> {
        self.json(
            "PATCH",
            &format!("{BASE}/taskfolders/{}", seg(folder_id)),
            Some(&json!({ "Name": name })),
        )
    }

    /// Move a list in the sidebar: lists are ordered by `OrderDateTime`. Not captured from the web
    /// app; `examples/smoke.rs` checks it against the server.
    pub fn move_folder(&self, folder_id: &str, order: Timestamp) -> Result<Folder> {
        let url = format!("{BASE}/taskfolders/{}", seg(folder_id));
        self.json(
            "PATCH",
            &url,
            Some(&json!({ "OrderDateTime": millis(order) })),
        )
    }

    pub fn delete_folder(&self, folder_id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("{BASE}/taskfolders/{}", seg(folder_id)),
            None,
        )
        .map(drop)
    }

    pub fn create_task(&self, folder_id: &str, subject: &str, now: Timestamp) -> Result<Task> {
        let body = json!({
            "ParentFolderId": folder_id,
            "Subject": subject,
            "OrderDateTime": millis(now),
            "Importance": "Normal",
        });
        self.json(
            "POST",
            &format!("{BASE}/taskfolders/{}/tasks", seg(folder_id)),
            Some(&body),
        )
    }

    /// Apply a body from `patch` (several merged with `patch::merge`); returns the updated task.
    pub fn update_task(&self, folder_id: &str, task_id: &str, patch: &Value) -> Result<Task> {
        let url = format!(
            "{BASE}/taskfolders/{}/tasks/{}",
            seg(folder_id),
            seg(task_id)
        );
        self.json("PATCH", &url, Some(patch))
    }

    pub fn delete_task(&self, task_id: &str) -> Result<()> {
        self.send("DELETE", &format!("{BASE}/tasks/{}", seg(task_id)), None)
            .map(drop)
    }

    pub fn add_step(&self, task_id: &str, subject: &str, now: Timestamp) -> Result<Step> {
        let body = json!({ "Subject": subject, "OrderDateTime": millis(now) });
        self.json(
            "POST",
            &format!("{BASE}/tasks/{}/subtasks", seg(task_id)),
            Some(&body),
        )
    }

    pub fn set_step_completed(&self, task_id: &str, step_id: &str, done: bool) -> Result<Step> {
        let url = format!("{BASE}/tasks/{}/subtasks/{}", seg(task_id), seg(step_id));
        self.json("PATCH", &url, Some(&json!({ "IsCompleted": done })))
    }

    /// Open `/realtime` (server-sent events). Blocks while reading: give it its own thread.
    pub fn realtime(&self) -> Result<impl Iterator<Item = Result<RealtimeEvent>> + use<>> {
        let response = self.send("GET", &format!("{BASE}/realtime"), None)?;
        Ok(events(BufReader::new(response.into_body().into_reader())))
    }
}

/// SSE lines to events: `data:` prefix optional, blank lines and `:` comments skipped.
pub(crate) fn events(reader: impl BufRead) -> impl Iterator<Item = Result<RealtimeEvent>> {
    reader.lines().filter_map(|line| {
        let line = match line {
            Ok(line) => line,
            Err(e) => return Some(Err(Error::Io(e))),
        };
        let data = line.strip_prefix("data:").unwrap_or(&line).trim();
        if data.is_empty() || data.starts_with(':') || !data.starts_with('{') {
            return None;
        }
        Some(serde_json::from_str(data).map_err(Error::from))
    })
}

#[cfg(test)]
mod tests {
    use super::events;

    #[test]
    fn sse_lines_become_events() {
        // As captured from /realtime, plus the standard `data:` form and a comment line.
        let stream = "{\"Type\":\"KeepAlive\"}\n\n: ping\ndata: {\"Id\":\"DefaultLandingList\",\"Operation\":\"Updated\",\"Payload\":{\"Key\":\"DefaultLandingList\"},\"Type\":\"Setting\"}\n";
        let got: Vec<_> = events(stream.as_bytes()).map(Result::unwrap).collect();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].kind, "KeepAlive");
        assert_eq!(got[1].kind, "Setting");
        assert_eq!(got[1].operation.as_deref(), Some("Updated"));
        assert_eq!(got[1].id.as_deref(), Some("DefaultLandingList"));
    }
}
