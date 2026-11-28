//! Reading the server's date fields, and labels for them.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use mstodo_api::Task;

/// The calendar day at the start of a server value (`2026-11-27T00:00:00Z`, `2026-11-28T00:00:00.0000000`).
pub fn day_of(value: &str) -> Option<Date> {
    value.get(..10)?.parse().ok()
}

/// Due day. The server stores it as midnight of that day; the date part is the day.
pub fn due_date(task: &Task) -> Option<Date> {
    day_of(&task.due_date_time.as_ref()?.date_time)
}

/// When the reminder fires (the server sends it in UTC).
pub fn reminder_at(task: &Task) -> Option<Timestamp> {
    if !task.is_reminder_on {
        return None;
    }
    let r = task.reminder_date_time.as_ref()?;
    // The server sends `2026-11-28T02:00:00.0000000`; our own optimistic patch has a trailing `Z`.
    let civil: DateTime = r.date_time.trim_end_matches('Z').parse().ok()?;
    civil.in_tz(&r.time_zone).ok().map(|z| z.timestamp())
}

/// "Today", "Tomorrow", "Yesterday", or "Sat, Dec 5" (with the year when it is not this year).
pub fn day_label(day: Date, today: Date) -> String {
    match (day - today).get_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        _ if day.year() == today.year() => day.strftime("%a, %b %-d").to_string(),
        _ => day.strftime("%a, %b %-d, %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn days_from_server_values() {
        assert_eq!(day_of("2026-11-27T00:00:00Z"), Some(date(2026, 11, 27)));
        assert_eq!(
            day_of("2026-11-28T00:00:00.0000000"),
            Some(date(2026, 11, 28))
        );
        assert_eq!(day_of("bad"), None);
    }

    #[test]
    fn labels() {
        let today = date(2026, 11, 27);
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(date(2026, 11, 28), today), "Tomorrow");
        assert_eq!(day_label(date(2026, 11, 26), today), "Yesterday");
        assert_eq!(day_label(date(2026, 12, 5), today), "Sat, Dec 5");
        assert_eq!(day_label(date(2027, 1, 4), today), "Mon, Jan 4, 2027");
    }
}
