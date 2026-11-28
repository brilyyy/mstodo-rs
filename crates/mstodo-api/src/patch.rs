//! PATCH bodies for `Client::update_task`, shaped exactly like the ones the web app sends
//! (`docs/todob2-api.md`). Combine several with `merge`.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use serde_json::{Value, json};

/// `2026-11-27T13:20:44.483Z`, the web app's timestamp form.
pub fn millis(ts: Timestamp) -> String {
    format!("{:.3}", ts.round(jiff::Unit::Millisecond).unwrap_or(ts))
}

pub fn subject(subject: &str) -> Value {
    json!({ "Subject": subject })
}

pub fn important(on: bool) -> Value {
    json!({ "Importance": if on { "High" } else { "Normal" } })
}

/// Add to My Day on `today` (the user's local date).
pub fn my_day(today: Date, now: Timestamp) -> Value {
    json!({ "CommittedDay": today.to_string(), "CommittedOrder": millis(now) })
}

/// Note as plain text; stored as HTML, one `<div>` per line.
pub fn note(text: &str, now: Timestamp) -> Value {
    let html: String = text
        .lines()
        .map(|line| {
            let line = line
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!(
                "<div>{}</div>",
                if line.is_empty() { "<br>".into() } else { line }
            )
        })
        .collect();
    json!({ "Body": { "Content": html, "ContentType": "HTML" }, "BodyLastModifiedTime": millis(now) })
}

fn date_in(date: Date, tz: &TimeZone) -> Value {
    json!({ "DateTime": date.to_string(), "TimeZone": tz.iana_name().unwrap_or("UTC") })
}

/// Due date: a calendar day in the user's time zone.
pub fn due(date: Date, tz: &TimeZone) -> Value {
    json!({ "DueDateTime": date_in(date, tz) })
}

/// Reminder at an instant, sent in UTC.
pub fn reminder(at: Timestamp) -> Value {
    json!({ "IsReminderOn": true, "ReminderDateTime": { "DateTime": millis(at), "TimeZone": "UTC" } })
}

/// Repeat: `kind` is `Daily`, `Weekdays`, `Weekly`, `Monthly` or `Yearly`. The web app sends the due
/// date along (today when the task had none).
pub fn recurrence(kind: &str, due_date: Date, tz: &TimeZone) -> Value {
    json!({
        "Recurrence": { "FirstDayOfWeek": "Sunday", "RecurrenceType": kind },
        "DueDateTime": date_in(due_date, tz),
    })
}

/// Mark completed at `now` (local wall time and its zone, as the web app does).
pub fn complete(now: &ZonedDateTime) -> Value {
    let now = match now.time_zone().iana_name() {
        Some(_) => now.clone(),
        None => now.with_time_zone(TimeZone::UTC),
    };
    json!({
        "Status": "Completed",
        "CompletedDateTime": {
            "DateTime": now.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            "TimeZone": now.time_zone().iana_name().unwrap_or("UTC"),
        },
        "IsReminderOn": false,
    })
}

/// Shallow merge: later keys win.
pub fn merge(patches: impl IntoIterator<Item = Value>) -> Value {
    let mut out = serde_json::Map::new();
    for patch in patches {
        if let Value::Object(map) = patch {
            out.extend(map);
        }
    }
    Value::Object(out)
}

// Not captured from the web app: guessed from the captured shapes (nulling the field the
// captured call sets). `examples/smoke.rs` checks each against the live server.

/// Reopen a completed task. Guessed.
pub fn uncomplete() -> Value {
    json!({ "Status": "NotStarted", "CompletedDateTime": null })
}

/// Remove from My Day. Guessed.
pub fn remove_from_my_day() -> Value {
    json!({ "CommittedDay": null, "CommittedOrder": null })
}

/// Remove the due date. Guessed.
pub fn clear_due() -> Value {
    json!({ "DueDateTime": null })
}

/// Turn the reminder off (the captured "complete" body sends the same field).
pub fn reminder_off() -> Value {
    json!({ "IsReminderOn": false })
}

/// Stop repeating. Guessed.
pub fn clear_recurrence() -> Value {
    json!({ "Recurrence": null })
}
