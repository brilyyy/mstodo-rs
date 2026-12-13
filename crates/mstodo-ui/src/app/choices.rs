//! The detail pane's dropdowns and the list context menu as data: what to offer, and what a
//! pick does. The UI turns the choices into a native pop-up menu.

use super::clock::{now_local, reminder_presets};
use super::{Confirm, Dialog, State};
use jiff::Timestamp;
use mstodo_api::patch;
use mstodo_core::time;

pub const REPEAT_KINDS: [&str; 5] = ["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"];

/// One row of a menu: what a pick sends back, and what is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

fn choice(id: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
    }
}

impl State {
    pub fn reminder_choices(&self, task: &str) -> Vec<Choice> {
        let mut choices: Vec<Choice> = reminder_presets()
            .into_iter()
            .map(|(label, at)| choice(format!("remind:{}", at.as_second()), label))
            .collect();
        if self.store.task(task).and_then(time::reminder_at).is_some() {
            choices.push(choice("remind:off", "Remove reminder"));
        }
        choices
    }

    pub fn repeat_choices(&self, task: &str) -> Vec<Choice> {
        let mut choices: Vec<Choice> = REPEAT_KINDS
            .iter()
            .map(|k| choice(format!("repeat:{k}"), *k))
            .collect();
        if self
            .store
            .task(task)
            .is_some_and(|t| t.recurrence_type().is_some())
        {
            choices.push(choice("repeat:never", "Never repeat"));
        }
        choices
    }

    /// A pick from the reminder or repeat menu of `task`.
    pub fn choose(&mut self, task: &str, id: &str) {
        let Some(found) = self.store.task(task) else {
            return;
        };
        let due_or_today = time::due_date(found).unwrap_or(super::clock::today());
        let tz = now_local().time_zone().clone();
        let body = match id.split_once(':') {
            Some(("remind", "off")) => patch::reminder_off(),
            Some(("remind", secs)) => match secs
                .parse()
                .ok()
                .and_then(|s| Timestamp::from_second(s).ok())
            {
                Some(at) => patch::reminder(at),
                None => return,
            },
            Some(("repeat", "never")) => patch::clear_recurrence(),
            Some(("repeat", kind)) if REPEAT_KINDS.contains(&kind) => {
                patch::recurrence(kind, due_or_today, &tz)
            }
            _ => return,
        };
        self.edit_task(task, body);
    }

    /// A pick from a custom list's context menu: `up`, `down`, `delete`, `icon:<name>`.
    pub fn list_action(&mut self, list: &str, index: usize, id: &str) {
        match id {
            "up" => self.move_list_to(list, index.saturating_sub(1)),
            "down" => self.move_list_to(list, index + 1),
            "delete" => self.dialog = Dialog::Confirm(Confirm::DeleteList(list.to_string())),
            other => {
                if let Some(name) = other.strip_prefix("icon:") {
                    self.set_list_icon(list, name);
                }
            }
        }
    }
}
