//! Local time helpers and the reminder presets of the detail pane and the palette.

use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ZonedDateTime};

pub fn now_local() -> ZonedDateTime {
    ZonedDateTime::now()
}

pub fn today() -> Date {
    now_local().date()
}

/// Reminder choices like the web app's: later today, tomorrow 9:00, next Monday 9:00.
pub fn reminder_presets() -> Vec<(String, Timestamp)> {
    let now = now_local();
    let tz = now.time_zone().clone();
    let at = |day: Date, hour: i8| {
        day.at(hour, 0, 0, 0)
            .to_zoned_datetime(tz.clone())
            .ok()
            .map(|z| z.timestamp())
    };
    let mut presets = Vec::new();
    let later = now.hour() + 3;
    if later <= 22
        && let Some(ts) = at(now.date(), later)
    {
        presets.push((format!("Later today ({later}:00)"), ts));
    }
    if let Some(ts) = now.date().tomorrow().ok().and_then(|d| at(d, 9)) {
        presets.push(("Tomorrow (9:00)".into(), ts));
    }
    if let Some(ts) = now
        .date()
        .nth_weekday(1, Weekday::Monday)
        .ok()
        .and_then(|d| at(d, 9))
    {
        presets.push(("Next week, Monday (9:00)".into(), ts));
    }
    presets
}

/// A name as the developer look shows it: lowercase, words joined by `-` ("My Day" → "my-day").
pub fn slug(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    #[test]
    fn slug_lowercases_and_joins_words() {
        assert_eq!(super::slug("Assigned to Me"), "assigned-to-me");
        assert_eq!(super::slug("  DBS "), "dbs");
    }
}
