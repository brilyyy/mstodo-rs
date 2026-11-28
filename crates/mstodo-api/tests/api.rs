//! Fixtures are responses from a throwaway list, ids replaced. Expected PATCH bodies are what the
//! web app sent in the same capture (docs/todob2-api.md).

use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use mstodo_api::{Folder, Step, Task, patch};
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn jakarta() -> TimeZone {
    TimeZone::get("Asia/Jakarta").unwrap()
}

#[test]
fn custom_folder_parses() {
    let folder: Folder = serde_json::from_value(fixture("folder.json")).unwrap();
    assert_eq!(folder.name, "[mstodo-rs test]");
    assert!(!folder.is_default_folder && folder.is_owner);
    assert_eq!(folder.folder_type, None);
}

#[test]
fn tasks_page_parses_with_recurrence_steps_and_my_day() {
    let tasks: Vec<Task> =
        serde_json::from_value(fixture("tasks_page.json")["Value"].clone()).unwrap();
    assert_eq!(tasks.len(), 2);
    let done = tasks.iter().find(|t| t.is_completed()).unwrap();
    assert!(done.is_important());
    assert_eq!(done.recurrence_type(), Some("Weekly"));
    assert!(done.committed_day.is_some());
    assert_eq!(done.subtasks.len(), 1);
    assert!(done.subtasks[0].is_completed);
    // Completing a recurring task leaves the next occurrence open.
    let next = tasks.iter().find(|t| !t.is_completed()).unwrap();
    assert_eq!(next.subject, done.subject);
    assert_eq!(
        next.due_date_time.as_ref().unwrap().date_time,
        "2026-12-05T00:00:00.0000000"
    );
}

#[test]
fn created_task_and_step_parse() {
    let task: Task = serde_json::from_value(fixture("task_created.json")).unwrap();
    assert_eq!(task.status, "NotStarted");
    assert!(task.subtasks.is_empty());
    let step: Step = serde_json::from_value(fixture("step.json")).unwrap();
    assert_eq!(step.subject, "[mstodo-rs test] step 1");
    assert!(!step.is_completed);
}

#[test]
fn patch_bodies_match_the_web_app() {
    assert_eq!(
        patch::my_day(date(2026, 11, 27), ts("2026-11-27T13:20:44.483Z")),
        json!({"CommittedDay": "2026-11-27", "CommittedOrder": "2026-11-27T13:20:44.483Z"})
    );
    assert_eq!(
        patch::note("[mstodo-rs test] note", ts("2026-11-27T13:21:05.485Z")),
        json!({"Body": {"Content": "<div>[mstodo-rs test] note</div>", "ContentType": "HTML"},
               "BodyLastModifiedTime": "2026-11-27T13:21:05.485Z"})
    );
    assert_eq!(
        patch::due(date(2026, 11, 28), &jakarta()),
        json!({"DueDateTime": {"DateTime": "2026-11-28", "TimeZone": "Asia/Jakarta"}})
    );
    assert_eq!(
        patch::reminder(ts("2026-11-28T02:00:00Z")),
        json!({"IsReminderOn": true, "ReminderDateTime": {"DateTime": "2026-11-28T02:00:00.000Z", "TimeZone": "UTC"}})
    );
    assert_eq!(
        patch::recurrence("Weekly", date(2026, 11, 28), &jakarta()),
        json!({"Recurrence": {"FirstDayOfWeek": "Sunday", "RecurrenceType": "Weekly"},
               "DueDateTime": {"DateTime": "2026-11-28", "TimeZone": "Asia/Jakarta"}})
    );
    let now: ZonedDateTime = date(2026, 11, 27)
        .at(20, 21, 54, 0)
        .in_tz("Asia/Jakarta")
        .unwrap();
    assert_eq!(
        patch::complete(&now),
        json!({"Status": "Completed", "CompletedDateTime": {"DateTime": "2026-11-27 20:21:54", "TimeZone": "Asia/Jakarta"},
               "IsReminderOn": false})
    );
    assert_eq!(patch::subject("x"), json!({"Subject": "x"}));
    assert_eq!(patch::important(true), json!({"Importance": "High"}));
}

#[test]
fn note_escapes_html_and_splits_lines() {
    let body = patch::note("a <b> & c\n\nd", ts("2026-01-01T00:00:00Z"));
    assert_eq!(
        body["Body"]["Content"],
        "<div>a &lt;b&gt; &amp; c</div><div><br></div><div>d</div>"
    );
}

#[test]
fn merge_keeps_later_keys() {
    let merged = patch::merge([
        patch::subject("a"),
        patch::important(true),
        patch::subject("b"),
    ]);
    assert_eq!(merged, json!({"Subject": "b", "Importance": "High"}));
}
