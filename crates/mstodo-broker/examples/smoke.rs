//! Live check of every call against the real backend, on a throwaway list that is deleted at the end.
//!
//!     cargo run -p mstodo-broker --example smoke
//!
//! Linux only. Uses the app's WebKitGTK session (it shows the sign-in window if needed); close
//! mstodo first, two processes must not share that data dir.
//! Prints no task or list names of the account, only counts.

// The checks only run on Linux, where the webview needs no app window.
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

use jiff::{Timestamp, ZonedDateTime};
use mstodo_api::{Client, Task, patch};
use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;

const NAME: &str = "[mstodo-rs smoke]";

fn check(what: &str, ok: bool) -> Result<(), Box<dyn Error>> {
    println!("{} {what}", if ok { "ok  " } else { "FAIL" });
    if ok {
        Ok(())
    } else {
        Err(format!("check failed: {what}").into())
    }
}

fn run(api: &Client, folder: &str) -> Result<(), Box<dyn Error>> {
    let now = ZonedDateTime::now();
    let (ts, today, tz) = (now.timestamp(), now.date(), now.time_zone().clone());

    let task = api.create_task(folder, &format!("{NAME} task"), ts)?;
    check("create task", task.status == "NotStarted")?;
    let id = task.id.clone();
    let t = api.update_task(folder, &id, &patch::subject(&format!("{NAME} renamed")))?;
    check("rename task", t.subject.ends_with("renamed"))?;
    let t = api.update_task(folder, &id, &patch::my_day(today, ts))?;
    check("add to My Day", t.committed_day.is_some())?;
    let t = api.update_task(folder, &id, &patch::note("line 1\nline <2>", ts))?;
    check(
        "note",
        t.body.is_some_and(|b| b.content.contains("line &lt;2&gt;")),
    )?;
    let due = today.tomorrow()?;
    let t = api.update_task(folder, &id, &patch::due(due, &tz))?;
    check("due date", t.due_date_time.is_some())?;
    let at = due
        .at(9, 0, 0, 0)
        .to_zoned_datetime(tz.clone())?
        .timestamp();
    let t = api.update_task(folder, &id, &patch::reminder(at))?;
    check(
        "reminder",
        t.is_reminder_on && t.reminder_date_time.is_some(),
    )?;
    let t = api.update_task(folder, &id, &patch::recurrence("Weekly", due, &tz))?;
    check("repeat weekly", t.recurrence_type() == Some("Weekly"))?;
    let t = api.update_task(folder, &id, &patch::important(true))?;
    check("important", t.is_important())?;

    let step = api.add_step(&id, &format!("{NAME} step"), ts)?;
    check("add step", !step.is_completed)?;
    let step = api.set_step_completed(&id, &step.id, true)?;
    check("complete step", step.is_completed)?;
    let step = api.set_step_completed(&id, &step.id, false)?;
    check(
        "uncomplete step (not captured, guessed)",
        !step.is_completed,
    )?;

    // The guessed "undo" bodies (patch.rs), on a second, plain task.
    let plain = api.create_task(folder, &format!("{NAME} plain"), ts)?;
    let pid = plain.id.clone();
    let t = api.update_task(folder, &pid, &patch::my_day(today, ts))?;
    let t2 = api.update_task(folder, &pid, &patch::remove_from_my_day())?;
    check(
        "remove from My Day (guessed)",
        t.committed_day.is_some() && t2.committed_day.is_none(),
    )?;
    api.update_task(folder, &pid, &patch::recurrence("Daily", due, &tz))?;
    let t = api.update_task(folder, &pid, &patch::clear_recurrence())?;
    check("stop repeating (guessed)", t.recurrence_type().is_none())?;
    let t = api.update_task(folder, &pid, &patch::clear_due())?;
    check("clear due date (guessed)", t.due_date_time.is_none())?;
    api.update_task(folder, &pid, &patch::reminder(at))?;
    let t = api.update_task(folder, &pid, &patch::reminder_off())?;
    check("reminder off", !t.is_reminder_on)?;
    api.update_task(folder, &pid, &patch::complete(&ZonedDateTime::now()))?;
    let t = api.update_task(folder, &pid, &patch::uncomplete())?;
    check("uncomplete task (guessed)", !t.is_completed())?;
    api.delete_task(&pid)?;

    // A repeating task keeps its id and moves to the next due date; the server adds a completed copy.
    let t = api.update_task(folder, &id, &patch::complete(&ZonedDateTime::now()))?;
    let next_due = t
        .due_date_time
        .as_ref()
        .map(|d| d.date_time.clone())
        .unwrap_or_default();
    check(
        "complete repeating task (same id moves on)",
        !t.is_completed() && next_due.get(..10) > Some(due.to_string().as_str()),
    )?;
    let tasks: Vec<Task> = api.tasks(folder)?;
    let open = tasks.iter().filter(|t| !t.is_completed()).count();
    check(
        &format!(
            "list read back ({} tasks, next occurrence open: {open})",
            tasks.len()
        ),
        open == 1,
    )?;
    for t in &tasks {
        api.delete_task(&t.id)?;
    }
    check("delete tasks", api.tasks(folder)?.is_empty())?;
    let f = api.rename_folder(folder, &format!("{NAME} renamed"))?;
    check("rename list", f.name.ends_with("renamed"))
}

/// Moving a list: a second throwaway list, then the first one given a later `OrderDateTime`.
fn order(api: &Client, first: &str) -> Result<(), Box<dyn Error>> {
    std::thread::sleep(Duration::from_secs(2));
    let second = api.create_folder(&format!("{NAME} 2"), Timestamp::now())?;
    let result = (|| -> Result<(), Box<dyn Error>> {
        let position = |id: &str| -> Result<usize, Box<dyn Error>> {
            let mut lists: Vec<_> = api
                .folders()?
                .into_iter()
                .filter(|f| f.name.starts_with(NAME))
                .collect();
            lists.sort_by(|a, b| a.order_date_time.cmp(&b.order_date_time));
            lists
                .iter()
                .position(|f| f.id == id)
                .ok_or("list missing".into())
        };
        check(
            "new lists are ordered by creation",
            position(first)? < position(&second.id)?,
        )?;
        let later = Timestamp::now()
            .checked_add(jiff::SignedDuration::from_secs(30))
            .unwrap();
        let moved = api.move_folder(first, later)?;
        check(
            "move list answers with the new order (guessed)",
            moved.order_date_time.is_some(),
        )?;
        check(
            "moved list sorts after the other one (guessed)",
            position(first)? > position(&second.id)?,
        )
    })();
    let cleanup = api.delete_folder(&second.id);
    check("delete second list", cleanup.is_ok())?;
    result
}

// shortcut: Linux only; macOS needs an app window to host the webview (ChildWebview::attach).
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("smoke runs on Linux only: on macOS the webview needs the app window");
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
    let (_gtk, broker) = mstodo_broker::GtkBroker::start()?;
    println!("waiting for a token (sign in if a window shows up)...");
    let auth = broker.next(Duration::from_secs(300))?;
    println!(
        "token ok, expires in {} min",
        (auth.exp - Timestamp::now().as_second()) / 60
    );
    let api = std::sync::Arc::new(Client::new(auth));

    let folders = api.folders()?;
    let custom = folders
        .iter()
        .filter(|f| f.folder_type.is_none() && !f.is_default_folder)
        .count();
    check(
        &format!("read lists ({} total, {custom} custom)", folders.len()),
        !folders.is_empty(),
    )?;
    for f in &folders {
        let n = api.tasks(&f.id)?.len();
        println!(
            "     list {:?}: {n} tasks",
            f.folder_type.as_deref().unwrap_or(if f.is_default_folder {
                "default"
            } else {
                "custom"
            })
        );
    }

    // Watch /realtime during the run: do task edits show up there?
    let (tx, events) = mpsc::channel();
    let watcher = api.clone();
    std::thread::spawn(move || {
        if let Ok(stream) = watcher.realtime() {
            for event in stream.flatten() {
                // Does a task event carry the whole task? The UI applies it directly when it does.
                let parsed = match (&event.kind[..], &event.payload) {
                    ("Task", Some(p)) => {
                        if serde_json::from_value::<Task>(p.clone()).is_ok() {
                            "+task"
                        } else {
                            "+other"
                        }
                    }
                    _ => "",
                };
                if tx
                    .send(format!(
                        "{}/{}{parsed}",
                        event.kind,
                        event.operation.unwrap_or_default()
                    ))
                    .is_err()
                {
                    return;
                }
            }
        }
    });

    let list = api.create_folder(NAME, Timestamp::now())?;
    check("create list", list.name == NAME)?;
    let result = run(&api, &list.id).and_then(|()| order(&api, &list.id));
    let cleanup = api.delete_folder(&list.id);
    check("delete list", cleanup.is_ok())?;

    std::thread::sleep(Duration::from_secs(3));
    let seen: Vec<String> = events.try_iter().collect();
    println!("     realtime events during the run: {seen:?}");
    result
}
