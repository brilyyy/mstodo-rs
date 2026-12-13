//! Canned states for `--scene` snapshots and tests: a small account with a few of every kind of task.

use super::{Confirm, Dialog, Jobs, State, Status};
use jiff::{Timestamp, ToSpan};
use mstodo_api::{Folder, Task};
use mstodo_core::View;
use serde_json::{Value, json};

fn folder(id: &str, name: &str, default: bool) -> Folder {
    serde_json::from_value(json!({
        "ChangeKey": "k", "Id": id, "IsDefaultFolder": default, "IsSharedFolder": false, "IsOwner": true,
        "Name": name, "CreatedWithLocalId": "l", "OrderDateTime": "2026-11-27T13:18:44Z",
        "SharingLink": null, "ShowCompletedTasks": true, "SortAscending": true, "SortType": 0,
        "ThemeBackground": null, "ThemeColor": null, "ExcludeFromSuggestions": false,
        "FolderType": null, "SyncStatus": "Synced", "SharingStatus": "NotShared", "ParentFolderGroupId": null
    }))
    .expect("demo folder")
}

fn task(id: &str, folder: &str, subject: &str, extra: Value) -> Task {
    let mut base = json!({
        "Id": id, "ParentFolderId": folder, "Subject": subject, "Status": "NotStarted",
        "ChangeKey": "k", "CreatedWithLocalId": "l", "CreatedDateTime": "2026-11-20T09:00:00Z",
        "LastModifiedDateTime": "2026-11-20T09:00:00Z", "OrderDateTime": "2026-11-20T09:00:00Z",
        "Importance": "Normal", "IsReminderOn": false, "Subtasks": [], "Body": null,
        "DueDateTime": null, "CompletedDateTime": null, "CommittedDay": null, "Recurrence": null,
        "ReminderDateTime": null
    });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    serde_json::from_value(base).expect("demo task")
}

fn day(offset: i64) -> String {
    let date = super::clock::today()
        .checked_add(offset.days())
        .expect("a date near today");
    format!("{date}T00:00:00Z")
}

fn due(offset: i64) -> Value {
    json!({ "DateTime": day(offset).replace('Z', ".0000000"), "TimeZone": "UTC" })
}

/// A small account: an inbox, two lists, a handful of tasks, signed in and synced.
pub fn demo(jobs: Jobs) -> State {
    let mut state = State::blank(jobs);
    state.store.upsert_folder(folder("inbox", "Tasks", true));
    state
        .store
        .upsert_folder(folder("work", "DBS Platform", false));
    state.store.upsert_folder(folder("home", "Home", false));
    let step = |id: &str, subject: &str, done: bool| {
        json!({
            "Id": id, "Subject": subject, "IsCompleted": done, "CreatedDateTime": "2026-11-20T09:00:00Z",
            "OrderDateTime": "2026-11-20T09:00:00Z", "CompletedDateTime": null, "ExternalId": null
        })
    };
    state.store.set_folder_tasks("inbox", vec![
        task("t1", "inbox", "ui: migrate the GUI to Rune #rune", json!({ "CommittedDay": day(0), "Importance": "High", "DueDateTime": due(0), "Subtasks": [step("s1", "spike hello", true), step("s2", "port the list", false)] })),
        task("t2", "inbox", "Reply to ticket 482913 about the callback", json!({ "CommittedDay": day(0), "DueDateTime": due(-2) })),
        task("t3", "inbox", "Buy milk", json!({ "Recurrence": { "RecurrenceType": "Weekly", "CompletingWillTriggerAnotherRecurrence": false } })),
        task("t4", "inbox", "Pay the electricity bill", json!({ "Status": "Completed", "CompletedDateTime": due(-1) })),
    ]);
    state.store.set_folder_tasks(
        "work",
        vec![
            task(
                "t5",
                "work",
                "api: rotate the signing key urgent",
                json!({ "DueDateTime": due(3) }),
            ),
            task(
                "t6",
                "work",
                "Check `mstodo --toggle` on 10.0.0.5",
                json!({}),
            ),
        ],
    );
    state.store.set_folder_tasks(
        "home",
        vec![task("t7", "home", "Water the plants", json!({}))],
    );
    state.session = None;
    state.status = Status::Synced(Timestamp::now());
    state.view = View::MyDay;
    state.kitty_themes = Some(0);
    state
}

fn selected(state: &mut State) {
    state.cursor = Some("t1".into());
    state.select_task("t1");
}

fn with(f: impl FnOnce(&mut State)) -> impl FnOnce(&mut State) {
    f
}

macro_rules! scene {
    ($name:literal, $body:expr) => {
        ($name, |s: &mut State| {
            *s = demo(Jobs::manual());
            ($body)(s)
        })
    };
}

type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    scene!("default", |_s: &mut State| {}),
    scene!("detail", selected),
    scene!("done-open", |s: &mut State| {
        s.done_expanded = true;
        s.cursor = Some("t2".into());
    }),
    scene!("list", |s: &mut State| s
        .select_view(View::Folder("work".into()))),
    scene!("empty", |s: &mut State| s.select_view(View::Important)),
    scene!("light", |s: &mut State| {
        s.ui.theme = "light".into();
        selected(s);
    }),
    scene!("palette", |s: &mut State| {
        s.cursor = Some("t1".into());
        s.open_palette("");
    }),
    scene!("palette-due", |s: &mut State| {
        s.cursor = Some("t1".into());
        s.open_palette("due");
    }),
    scene!("settings", |s: &mut State| s.dialog = Dialog::Settings),
    scene!("help", |s: &mut State| s.dialog = Dialog::Help),
    scene!("about", |s: &mut State| s.dialog = Dialog::About),
    scene!("confirm", |s: &mut State| {
        s.dialog = Dialog::Confirm(Confirm::DeleteTask("t3".into()));
    }),
    scene!("offline", |s: &mut State| {
        s.status = Status::Error("Offline".into());
        s.toast("Saving the task failed: no connection");
    }),
    scene!("loading", |s: &mut State| {
        s.store = Default::default();
        s.status = Status::Connecting;
    }),
    scene!("drawer", |s: &mut State| s.drawer_open = true),
];

#[allow(dead_code)]
fn unused() {
    let _ = with(|_| {});
}
