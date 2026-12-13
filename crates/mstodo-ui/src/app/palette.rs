//! The command palette (Ctrl+K, `:`): jump to a list or run an action on the task under the cursor.

use super::clock::{now_local, reminder_presets};
use super::keys::Action;
use super::view::Icon;
use super::{Dialog, Effect, Entry, Inputs, State};
use jiff::civil::Weekday;
use mstodo_api::patch;
use mstodo_core::time;
use serde_json::Value;
use std::rc::Rc;

pub type Run = Rc<dyn Fn(&mut State)>;

/// One row, before its group is known to the caller.
fn entry(
    group: &'static str,
    icon: Option<Icon>,
    label: impl Into<String>,
    hint: &'static str,
    run: Run,
) -> Entry {
    Entry {
        group,
        icon,
        label: label.into(),
        hint,
        run,
    }
}

fn act(action: Action) -> Run {
    Rc::new(move |s| s.act(action))
}

fn edit(id: &str, body: Value) -> Run {
    let id = id.to_string();
    Rc::new(move |s| s.edit_task(&id, body.clone()))
}

const CTRL_DIGITS: [&str; 9] = [
    "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8", "Ctrl+9",
];

impl State {
    pub fn open_palette(&mut self, query: &str) {
        self.dialog = Dialog::Palette;
        self.palette.at = 0;
        self.inputs.palette.replace_text(query);
        self.push(Effect::Focus("palette"));
    }

    /// Every row: lists to go to, actions on the task under the cursor, app commands.
    fn palette_entries(&self) -> Vec<Entry> {
        let mut rows: Vec<Entry> = self
            .store
            .nav_views()
            .into_iter()
            .enumerate()
            .map(|(n, view)| {
                let hint = CTRL_DIGITS.get(n).copied().unwrap_or("");
                entry(
                    "Go to",
                    Some(self.view_icon(&view)),
                    self.title_of(&view),
                    hint,
                    act(Action::GoView(n)),
                )
            })
            .collect();
        if let Some(task) = self
            .cursor_task()
            .or_else(|| self.selected.as_deref().and_then(|id| self.store.task(id)))
        {
            rows.extend(self.task_entries(task));
        }
        rows.extend(self.app_entries());
        rows
    }

    fn task_entries(&self, task: &mstodo_api::Task) -> Vec<Entry> {
        let id = task.id.as_str();
        let now = now_local();
        let tz = now.time_zone().clone();
        let today = now.date();
        let due_or_today = time::due_date(task).unwrap_or(today);
        let group = "Task";
        let mut rows = vec![
            entry(
                group,
                Some(Icon::CircleCheck),
                if task.is_completed() {
                    "Reopen"
                } else {
                    "Mark done"
                },
                "x",
                act(Action::ToggleDone),
            ),
            entry(
                group,
                Some(Icon::Star),
                if task.is_important() {
                    "Unstar"
                } else {
                    "Star"
                },
                "s",
                act(Action::ToggleImportant),
            ),
            entry(
                group,
                Some(Icon::Sun),
                "My Day on / off",
                "t",
                act(Action::ToggleMyDay),
            ),
            entry(group, None, "Rename", "e", act(Action::Rename)),
            entry(
                group,
                Some(Icon::Delete),
                "Delete",
                "dd",
                act(Action::DeleteTask),
            ),
        ];
        let days = [
            ("today", Some(today)),
            ("tomorrow", today.tomorrow().ok()),
            ("next Monday", today.nth_weekday(1, Weekday::Monday).ok()),
        ];
        for (i, (label, day)) in days.into_iter().enumerate() {
            if let Some(day) = day {
                let hint = if i == 0 { "D" } else { "" };
                rows.push(entry(
                    group,
                    Some(Icon::Calendar),
                    format!("Due {label}"),
                    hint,
                    edit(id, patch::due(day, &tz)),
                ));
            }
        }
        if time::due_date(task).is_some() {
            rows.push(entry(
                group,
                Some(Icon::Calendar),
                "Due: clear",
                "",
                edit(id, patch::clear_due()),
            ));
        }
        for (i, (label, at)) in reminder_presets().into_iter().enumerate() {
            let hint = if i == 0 { "r" } else { "" };
            let text = format!("Remind {}{}", label[..1].to_lowercase(), &label[1..]);
            rows.push(entry(
                group,
                Some(Icon::Bell),
                text,
                hint,
                edit(id, patch::reminder(at)),
            ));
        }
        if time::reminder_at(task).is_some() {
            rows.push(entry(
                group,
                Some(Icon::Bell),
                "Remind: off",
                "",
                edit(id, patch::reminder_off()),
            ));
        }
        for (i, kind) in ["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"]
            .into_iter()
            .enumerate()
        {
            let hint = if i == 0 { "R" } else { "" };
            let body = patch::recurrence(kind, due_or_today, &tz);
            rows.push(entry(
                group,
                Some(Icon::Refresh),
                format!("Repeat {}", kind.to_lowercase()),
                hint,
                edit(id, body),
            ));
        }
        if task.recurrence_type().is_some() {
            rows.push(entry(
                group,
                Some(Icon::Refresh),
                "Repeat: never",
                "",
                edit(id, patch::clear_recurrence()),
            ));
        }
        rows
    }

    fn app_entries(&self) -> Vec<Entry> {
        let group = "App";
        let check: Run = Rc::new(|s| s.check_update(true));
        vec![
            entry(
                group,
                Some(Icon::Plus),
                "New task",
                "o",
                act(Action::NewTask),
            ),
            entry(
                group,
                Some(Icon::Plus),
                "New list",
                "Ctrl+L",
                act(Action::NewList),
            ),
            entry(
                group,
                Some(Icon::Refresh),
                "Sync now",
                "Ctrl+R",
                act(Action::SyncNow),
            ),
            entry(
                group,
                Some(Icon::Settings),
                "Settings",
                "Ctrl+,",
                act(Action::ShowSettings),
            ),
            entry(
                group,
                Some(Icon::Info),
                "Keyboard shortcuts",
                "?",
                act(Action::ShowHelp),
            ),
            entry(group, Some(Icon::Info), "Check for updates", "", check),
            entry(group, None, "Quit", "Ctrl+Q", act(Action::Quit)),
        ]
    }

    /// The rows the query leaves (every word must appear in the label or its group).
    pub fn palette_rows(&self) -> Vec<Entry> {
        let query = Inputs::typed(&self.inputs.palette).to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        self.palette_entries()
            .into_iter()
            .filter(|e| {
                let hay = format!("{} {}", e.group, e.label).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect()
    }

    pub fn palette_move(&mut self, down: bool) {
        let len = match self.dialog {
            Dialog::Pick(kind) => self.pick_options(kind).len(),
            _ => self.palette_rows().len(),
        };
        if len == 0 {
            return;
        }
        self.palette.at = if down {
            (self.palette.at + 1) % len
        } else {
            (self.palette.at + len - 1) % len
        };
    }

    /// The query changed: the first row is the one under the keyboard again.
    pub fn palette_reset(&mut self) {
        self.palette.at = 0;
    }

    /// Enter: close the palette and run the row under the keyboard.
    pub fn palette_run(&mut self) {
        let rows = self.palette_rows();
        let Some(row) = rows
            .get(self.palette.at.min(rows.len().saturating_sub(1)))
            .cloned()
        else {
            return;
        };
        self.dialog = Dialog::None;
        (row.run)(self);
    }
}
