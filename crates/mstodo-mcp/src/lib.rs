//! MCP (Model Context Protocol) for mstodo: JSON-RPC 2.0, one message per line, with tools over
//! the app's `Store`. The running app answers (it holds the only To Do token); the `mstodo-mcp`
//! binary only carries the lines between the agent's stdio and the app (docs/ARCHITECTURE.md).

use jiff::ZonedDateTime;
use jiff::civil::Date;
use mstodo_api::{Task, patch};
use mstodo_core::store::writable;
use mstodo_core::{Store, View, note, time};
use serde_json::{Value, json};

/// Spoken when the client names none.
const PROTOCOL: &str = "2025-06-18";
const MAX_TITLE: usize = 255;
/// A search over a big account must not flood the agent's context.
const MAX_FOUND: usize = 100;

pub enum Outcome {
    /// A JSON-RPC response, one line.
    Reply(String),
    /// A notification: nothing to answer.
    None,
    /// A checked edit for the app to run; answer with `reply_ok` / `reply_err` and this `id`.
    Write { id: Value, action: Action },
}

pub enum Action {
    /// Create a task in `folder`, then apply `extra` (a `patch` body) to it.
    Add {
        folder: String,
        subject: String,
        extra: Option<Value>,
    },
    /// Apply a `patch` body to a task.
    Edit { task: String, patch: Value },
}

enum Call {
    Read(Value),
    Write(Action),
}

/// Answer one line from the agent. `now` is the user's local time (My Day, due dates).
pub fn handle(store: &Store, now: &ZonedDateTime, line: &str) -> Outcome {
    let request: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Outcome::Reply(error(Value::Null, -32700, &format!("parse error: {e}"))),
    };
    let Some(id) = request.get("id").cloned() else {
        return Outcome::None;
    };
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result = match request.get("method").and_then(Value::as_str) {
        // shortcut: echoes the client's protocol version; the few methods here are the same in
        // every version so far. Pin a list if a version changes them.
        Some("initialize") => json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "mstodo", "version": env!("CARGO_PKG_VERSION") },
        }),
        Some("ping") => json!({}),
        Some("tools/list") => json!({ "tools": tools() }),
        Some("tools/call") => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call(store, now, name, &args) {
                Ok(Call::Read(value)) => tool_ok(value),
                Ok(Call::Write(action)) => return Outcome::Write { id, action },
                Err(msg) => tool_err(&msg),
            }
        }
        _ => return Outcome::Reply(error(id, -32601, "method not found")),
    };
    Outcome::Reply(reply(id, result))
}

/// The answer to a `Write`: the task as it is now.
pub fn reply_ok(id: Value, value: Value) -> String {
    reply(id, tool_ok(value))
}

/// The answer to a `Write` that failed.
pub fn reply_err(id: Value, msg: &str) -> String {
    reply(id, tool_err(msg))
}

fn reply(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error(id: Value, code: i64, msg: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }).to_string()
}

fn tool_ok(value: Value) -> Value {
    json!({ "content": [{ "type": "text", "text": value.to_string() }], "structuredContent": value })
}

fn tool_err(msg: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
}

fn tools() -> Value {
    let id = json!({ "type": "string", "description": "Task id, from list_tasks or search_tasks" });
    let completed =
        json!({ "type": "boolean", "description": "Include completed tasks (default false)" });
    let tool = |name: &str, description: &str, properties: Value, required: &[&str], read: bool| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": { "type": "object", "properties": properties, "required": required },
            "annotations": { "readOnlyHint": read },
        })
    };
    json!([
        tool(
            "list_lists",
            "The smart lists (my_day, important, planned) and the user's lists, with open-task counts.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "list_tasks",
            "Tasks of one list, open ones first.",
            json!({
                "list": { "type": "string", "description": "my_day, important, planned, or a list id from list_lists" },
                "include_completed": completed,
            }),
            &["list"],
            true,
        ),
        tool(
            "get_task",
            "One task with its note and steps.",
            json!({ "id": id }),
            &["id"],
            true,
        ),
        tool(
            "search_tasks",
            "Tasks whose title or note contains the text (case-insensitive), across all lists.",
            json!({ "query": { "type": "string" }, "include_completed": completed }),
            &["query"],
            true,
        ),
        tool(
            "add_task",
            "Add a task. Returns the new task.",
            json!({
                "title": { "type": "string" },
                "list": { "type": "string", "description": "List id from list_lists; the default Tasks list when absent" },
                "my_day": { "type": "boolean", "description": "Also add it to My Day" },
                "important": { "type": "boolean" },
                "due": { "type": "string", "description": "Due date, YYYY-MM-DD" },
            }),
            &["title"],
            false,
        ),
        tool(
            "complete_task",
            "Mark a task completed, or open again with done=false.",
            json!({ "id": id, "done": { "type": "boolean", "description": "Default true" } }),
            &["id"],
            false,
        ),
        tool(
            "set_important",
            "Mark a task important or not.",
            json!({ "id": id, "on": { "type": "boolean" } }),
            &["id", "on"],
            false,
        ),
        tool(
            "set_my_day",
            "Add a task to My Day (today) or remove it.",
            json!({ "id": id, "on": { "type": "boolean" } }),
            &["id", "on"],
            false,
        ),
        tool(
            "set_due",
            "Set or clear a task's due date.",
            json!({ "id": id, "date": { "type": ["string", "null"], "description": "YYYY-MM-DD, or null to clear" } }),
            &["id", "date"],
            false,
        ),
    ])
}

fn call(store: &Store, now: &ZonedDateTime, name: &str, args: &Value) -> Result<Call, String> {
    let today = now.date();
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let flag = |key: &str| args.get(key).and_then(Value::as_bool);
    let completed = flag("include_completed").unwrap_or(false);
    let task = || {
        let id = text("id").ok_or("id is required")?;
        store
            .task(id)
            .ok_or_else(|| format!("no task {id:?}; see list_tasks or search_tasks"))
    };
    let on = || flag("on").ok_or("on is required: true or false");
    let edit = |task: &Task, patch: Value| {
        Ok(Call::Write(Action::Edit {
            task: task.id.clone(),
            patch,
        }))
    };
    match name {
        "list_lists" => Ok(Call::Read(json!({ "lists": lists(store, today) }))),
        "list_tasks" => {
            let view = view_of(store, text("list").ok_or("list is required")?)?;
            let tasks: Vec<Value> = store
                .view(&view, today)
                .into_iter()
                .filter(|t| completed || !t.is_completed())
                .map(|t| task_json(store, t, today))
                .collect();
            Ok(Call::Read(json!({ "tasks": tasks })))
        }
        "get_task" => {
            let task = task()?;
            let mut value = task_json(store, task, today);
            value["note"] = json!(task.body.as_ref().map(note::body_text).unwrap_or_default());
            value["steps"] = task
                .subtasks
                .iter()
                .map(|s| json!({ "title": s.subject, "done": s.is_completed }))
                .collect();
            Ok(Call::Read(value))
        }
        "search_tasks" => {
            let query = text("query")
                .map(|q| q.trim().to_lowercase())
                .filter(|q| !q.is_empty())
                .ok_or("query is required")?;
            let tasks: Vec<Value> = store
                .all_tasks()
                .filter(|t| completed || !t.is_completed())
                .filter(|t| {
                    t.subject.to_lowercase().contains(&query)
                        || t.body
                            .as_ref()
                            .is_some_and(|b| note::body_text(b).to_lowercase().contains(&query))
                })
                .take(MAX_FOUND)
                .map(|t| task_json(store, t, today))
                .collect();
            Ok(Call::Read(json!({ "tasks": tasks })))
        }
        "add_task" => {
            let title = text("title")
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .ok_or("title is required")?;
            if title.chars().count() > MAX_TITLE {
                return Err(format!("title is longer than {MAX_TITLE} characters"));
            }
            let folder = match text("list") {
                Some(id) => store
                    .folder(id)
                    .ok_or_else(|| format!("no list {id:?}; see list_lists"))?,
                None => store
                    .folders
                    .iter()
                    .find(|f| f.is_default_folder)
                    .ok_or("no default list yet: the app has not synced")?,
            };
            if !writable(folder) {
                return Err(format!("tasks cannot be added to {:?}", folder.name));
            }
            let mut extra = Vec::new();
            if flag("my_day") == Some(true) {
                extra.push(patch::my_day(today, now.timestamp()));
            }
            if flag("important") == Some(true) {
                extra.push(patch::important(true));
            }
            if let Some(due) = text("due") {
                extra.push(patch::due(date(due)?, now.time_zone()));
            }
            Ok(Call::Write(Action::Add {
                folder: folder.id.clone(),
                subject: title.to_string(),
                extra: (!extra.is_empty()).then(|| patch::merge(extra)),
            }))
        }
        "complete_task" => {
            let body = if flag("done").unwrap_or(true) {
                patch::complete(now)
            } else {
                patch::uncomplete()
            };
            edit(task()?, body)
        }
        "set_important" => edit(task()?, patch::important(on()?)),
        "set_my_day" => {
            let body = if on()? {
                patch::my_day(today, now.timestamp())
            } else {
                patch::remove_from_my_day()
            };
            edit(task()?, body)
        }
        "set_due" => {
            let body = match args.get("date") {
                Some(Value::Null) => patch::clear_due(),
                Some(Value::String(day)) => patch::due(date(day)?, now.time_zone()),
                _ => return Err("date is required: YYYY-MM-DD, or null to clear".into()),
            };
            edit(task()?, body)
        }
        _ => Err(format!("unknown tool {name:?}")),
    }
}

fn date(text: &str) -> Result<Date, String> {
    text.parse()
        .map_err(|_| format!("bad date {text:?}: use YYYY-MM-DD"))
}

fn view_of(store: &Store, list: &str) -> Result<View, String> {
    Ok(match list {
        "my_day" => View::MyDay,
        "important" => View::Important,
        "planned" => View::Planned,
        id if store.folder(id).is_some() => View::Folder(id.to_string()),
        _ => return Err(format!("no list {list:?}; see list_lists")),
    })
}

fn lists(store: &Store, today: Date) -> Vec<Value> {
    let smart = [
        ("my_day", "My Day", View::MyDay),
        ("important", "Important", View::Important),
        ("planned", "Planned", View::Planned),
    ]
    .into_iter()
    .map(|(id, name, view)| {
        json!({ "id": id, "name": name, "kind": "smart", "open": store.count(&view, today), "writable": false })
    });
    let own = store
        .system_folders()
        .into_iter()
        .map(|f| (f, "system"))
        .chain(store.custom_folders().into_iter().map(|f| (f, "list")))
        .map(|(f, kind)| {
            json!({
                "id": f.id,
                "name": f.name,
                "kind": kind,
                "default": f.is_default_folder,
                "open": store.count(&View::Folder(f.id.clone()), today),
                "writable": writable(f),
            })
        });
    smart.chain(own).collect()
}

/// A task as the agent sees it: the fields that matter, in plain values.
pub fn task_json(store: &Store, task: &Task, today: Date) -> Value {
    json!({
        "id": task.id,
        "title": task.subject,
        "list": store.folder(&task.parent_folder_id).map(|f| f.name.as_str()),
        "list_id": task.parent_folder_id,
        "done": task.is_completed(),
        "important": task.is_important(),
        "my_day": task.committed_day.as_deref().and_then(time::day_of) == Some(today),
        "due": time::due_date(task).map(|d| d.to_string()),
        "reminder": time::reminder_at(task).map(|t| t.to_string()),
        "repeats": task.recurrence_type(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mstodo_api::Folder;

    fn store() -> Store {
        let folder = |id: &str, name: &str, default: bool, kind: Option<&str>| -> Folder {
            serde_json::from_value(
                json!({ "Id": id, "Name": name, "IsDefaultFolder": default, "FolderType": kind }),
            )
            .unwrap()
        };
        let task = |id: &str, subject: &str, extra: Value| -> Task {
            let mut value = json!({ "Id": id, "ParentFolderId": "tasks", "Subject": subject, "Status": "NotStarted", "Importance": "Normal" });
            value
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            serde_json::from_value(value).unwrap()
        };
        let mut store = Store {
            folders: vec![
                folder("tasks", "Tasks", true, None),
                folder("planner", "Assigned to me", false, Some(Folder::PLANNER)),
            ],
            ..Store::default()
        };
        store.set_folder_tasks(
            "tasks",
            vec![
                task("a", "Ship release", json!({ "CommittedDay": "2026-12-03T00:00:00Z" })),
                task("b", "Old thing", json!({ "Status": "Completed" })),
                task("c", "Call bank", json!({ "Body": { "Content": "<div>about the RELEASE</div>", "ContentType": "HTML" } })),
            ],
        );
        store
    }

    fn now() -> ZonedDateTime {
        "2026-12-03T10:00:00[UTC]".parse().unwrap()
    }

    fn ask(store: &Store, method: &str, params: Value) -> Value {
        let line =
            json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }).to_string();
        match handle(store, &now(), &line) {
            Outcome::Reply(text) => serde_json::from_str(&text).unwrap(),
            _ => panic!("expected a reply"),
        }
    }

    fn tool(store: &Store, name: &str, args: Value) -> Value {
        ask(
            store,
            "tools/call",
            json!({ "name": name, "arguments": args }),
        )["result"]
            .clone()
    }

    #[test]
    fn handshake_and_tool_list() {
        let store = store();
        let init = ask(
            &store,
            "initialize",
            json!({ "protocolVersion": "2025-03-26" }),
        );
        assert_eq!(init["id"], 7);
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(init["result"]["capabilities"]["tools"].is_object());
        let tools = ask(&store, "tools/list", json!({}));
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 9);
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
        assert!(matches!(handle(&store, &now(), &note), Outcome::None));
        assert_eq!(ask(&store, "nope", json!({}))["error"]["code"], -32601);
        let Outcome::Reply(bad) = handle(&store, &now(), "{oops") else {
            panic!()
        };
        assert!(bad.contains("-32700"));
    }

    #[test]
    fn reads() {
        let store = store();
        let my_day = tool(&store, "list_tasks", json!({ "list": "my_day" }));
        assert_eq!(my_day["structuredContent"]["tasks"][0]["id"], "a");
        assert_eq!(my_day["structuredContent"]["tasks"][0]["my_day"], true);
        let open = tool(&store, "list_tasks", json!({ "list": "tasks" }));
        assert_eq!(
            open["structuredContent"]["tasks"].as_array().unwrap().len(),
            2
        );
        let all = tool(
            &store,
            "list_tasks",
            json!({ "list": "tasks", "include_completed": true }),
        );
        assert_eq!(
            all["structuredContent"]["tasks"].as_array().unwrap().len(),
            3
        );
        let found = tool(&store, "search_tasks", json!({ "query": "release" }));
        assert_eq!(
            found["structuredContent"]["tasks"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let task = tool(&store, "get_task", json!({ "id": "c" }));
        assert_eq!(task["structuredContent"]["note"], "about the RELEASE");
        let lists = tool(&store, "list_lists", json!({}));
        assert_eq!(
            lists["structuredContent"]["lists"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
    }

    #[test]
    fn bad_input_is_a_tool_error() {
        let store = store();
        for (name, args) in [
            ("get_task", json!({ "id": "nope" })),
            ("list_tasks", json!({ "list": "nope" })),
            ("add_task", json!({ "title": "x", "list": "planner" })),
            ("add_task", json!({ "title": "  " })),
            ("add_task", json!({ "title": "x".repeat(256) })),
            ("add_task", json!({ "title": "x", "due": "tomorrow" })),
            ("set_important", json!({ "id": "a" })),
            ("set_due", json!({ "id": "a" })),
            ("delete_task", json!({ "id": "a" })),
        ] {
            assert_eq!(
                tool(&store, name, args.clone())["isError"],
                true,
                "{name} {args}"
            );
        }
    }

    fn write(store: &Store, name: &str, args: Value) -> Action {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        match handle(store, &now(), &line.to_string()) {
            Outcome::Write { action, .. } => action,
            _ => panic!("expected a write"),
        }
    }

    #[test]
    fn writes_become_actions() {
        let store = store();
        let Action::Add {
            folder,
            subject,
            extra,
        } = write(
            &store,
            "add_task",
            json!({ "title": " Buy milk ", "my_day": true, "important": true, "due": "2026-12-05" }),
        )
        else {
            panic!()
        };
        assert_eq!((folder.as_str(), subject.as_str()), ("tasks", "Buy milk"));
        let extra = extra.unwrap();
        assert_eq!(extra["CommittedDay"], "2026-12-03");
        assert_eq!(extra["Importance"], "High");
        assert_eq!(extra["DueDateTime"]["DateTime"], "2026-12-05");
        let Action::Edit { task, patch } = write(&store, "complete_task", json!({ "id": "a" }))
        else {
            panic!()
        };
        assert_eq!(
            (task.as_str(), &patch["Status"]),
            ("a", &json!("Completed"))
        );
        let Action::Edit { patch, .. } =
            write(&store, "set_due", json!({ "id": "a", "date": null }))
        else {
            panic!()
        };
        assert_eq!(patch, patch::clear_due());
        let reply: Value = serde_json::from_str(&reply_err(json!(1), "gone")).unwrap();
        assert_eq!(reply["result"]["isError"], true);
    }
}
