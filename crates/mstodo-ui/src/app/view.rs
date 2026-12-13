//! What the window shows, as plain data: the UI layer only draws these. Everything that needs a
//! decision (meta line pieces, which section, what an empty list says) is decided here.

use super::clock::now_local;
use super::{State, Status};
use jiff::civil::Date;
use mstodo_api::{Folder, Task};
use mstodo_core::highlight::{self, Hue};
use mstodo_core::store::writable;
use mstodo_core::{View, note, time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Star,
    StarFill,
    Calendar,
    Inbox,
    Bell,
    Refresh,
    Plus,
    Settings,
    Info,
    Delete,
    ChevronLeft,
    ChevronRight,
    Close,
    CircleCheck,
    Pin,
    PinOff,
    Menu,
    /// A custom list's icon, by the name `ui.toml` keeps (one of `LIST_ICONS`).
    List(&'static str),
}

/// Icons a custom list can wear (right-click a list → Icon), by the name `ui.toml` keeps.
pub const LIST_ICONS: [&str; 26] = [
    "list",
    "briefcase",
    "house",
    "book",
    "folder",
    "code",
    "terminal",
    "server",
    "bug",
    "wrench",
    "rocket",
    "lightbulb",
    "target",
    "flag",
    "heart",
    "shopping-cart",
    "wallet",
    "gift",
    "coffee",
    "dumbbell",
    "graduation-cap",
    "plane",
    "music",
    "gamepad",
    "users",
    "leaf",
];

/// A list's icon from its saved name; the plain list icon when unset or unknown.
pub fn list_icon(name: Option<&str>) -> Icon {
    let found = LIST_ICONS.iter().find(|n| Some(**n) == name);
    Icon::List(found.copied().unwrap_or("list"))
}

/// A color slot of the theme; the UI picks the actual color (and makes it legible).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Danger,
    Warning,
    Accent,
    Info,
    Ok,
}

#[derive(Clone)]
pub struct NavRow {
    pub view: View,
    pub key: String,
    pub label: String,
    pub icon: Icon,
    pub hue: Hue,
    pub count: usize,
    pub active: bool,
    /// Position among the user's own lists (drag, move up/down); none for the others.
    pub custom: Option<(usize, usize)>,
}

pub struct NavVm {
    pub smart: Vec<NavRow>,
    pub system: Vec<NavRow>,
    pub custom: Vec<NavRow>,
}

#[derive(Clone)]
pub struct TaskRow {
    pub id: String,
    pub number: usize,
    pub subject: String,
    pub done: bool,
    pub important: bool,
    pub selected: bool,
    pub cursor: bool,
    pub meta: Vec<(String, Tone)>,
}

pub struct SectionVm {
    pub label: &'static str,
    pub expanded: bool,
    pub rows: Vec<TaskRow>,
}

pub enum Empty {
    Loading,
    Failed(String),
    Nothing { title: String, hint: String },
}

pub struct MainVm {
    pub title: String,
    pub subtitle: String,
    pub icon: Icon,
    pub hue: Hue,
    /// The list's id while it can be renamed and deleted (a writable, non-default list).
    pub editable_list: Option<String>,
    pub can_add: bool,
    pub prefix_filter: Option<String>,
    pub open: SectionVm,
    pub done: SectionVm,
    pub empty: Option<Empty>,
}

pub struct DetailVm {
    pub id: String,
    pub done: bool,
    pub important: bool,
    pub in_my_day: bool,
    pub reminder: Option<String>,
    pub repeat: Option<String>,
    pub list: Option<String>,
    pub tag: Option<String>,
    pub steps: Vec<(String, String, bool)>,
    pub created: String,
    pub back_label: String,
}

pub struct StatusVm {
    pub text: String,
    pub error: bool,
    pub offer_sign_in: bool,
}

impl State {
    pub fn title_of(&self, view: &View) -> String {
        match view {
            View::MyDay => "My Day".into(),
            View::Important => "Important".into(),
            View::Planned => "Planned".into(),
            View::Folder(id) => self
                .store
                .folder(id)
                .map(|f| f.name.clone())
                .unwrap_or_default(),
        }
    }

    pub fn view_title(&self) -> String {
        self.title_of(&self.view)
    }

    /// A view's icon and the palette hue it is drawn in; a list's hue comes from its name.
    pub fn view_icon(&self, view: &View) -> Icon {
        self.view_look(view).0
    }

    pub fn view_look(&self, view: &View) -> (Icon, Hue) {
        match view {
            View::MyDay => (Icon::Sun, Hue::Yellow),
            View::Important => (Icon::Star, Hue::Red),
            View::Planned => (Icon::Calendar, Hue::Blue),
            View::Folder(id) => {
                let hue = highlight::hue(&self.title_of(view));
                let icon = match self.store.folder(id) {
                    Some(f) if f.is_default_folder => Icon::Inbox,
                    Some(f) if f.folder_type.as_deref() == Some(Folder::FLAGGED_EMAIL) => {
                        Icon::Bell
                    }
                    _ if id == Folder::PLANNER => Icon::CircleCheck,
                    _ => list_icon(self.ui.list_icons.get(id).map(String::as_str)),
                };
                (icon, hue)
            }
        }
    }

    fn nav_row(&self, label: String, view: View, custom: Option<(usize, usize)>) -> NavRow {
        let (icon, hue) = self.view_look(&view);
        let key = match &view {
            View::MyDay => "nav-my-day".to_string(),
            View::Important => "nav-important".to_string(),
            View::Planned => "nav-planned".to_string(),
            View::Folder(id) => format!("nav-{id}"),
        };
        NavRow {
            count: self.store.count(&view, self.today()),
            active: self.view == view,
            label,
            icon,
            hue,
            key,
            custom,
            view,
        }
    }

    pub fn nav_vm(&self) -> NavVm {
        let smart = [
            ("My Day", View::MyDay),
            ("Important", View::Important),
            ("Planned", View::Planned),
        ]
        .into_iter()
        .map(|(label, view)| self.nav_row(label.into(), view, None))
        .collect();
        let system = self
            .store
            .system_folders()
            .into_iter()
            .map(|f| self.nav_row(f.name.clone(), View::Folder(f.id.clone()), None))
            .collect();
        let custom = self.store.custom_folders();
        let total = custom.len();
        let custom = custom
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                self.nav_row(f.name.clone(), View::Folder(f.id.clone()), Some((i, total)))
            })
            .collect();
        NavVm {
            smart,
            system,
            custom,
        }
    }

    fn task_row(&self, task: &Task, number: usize, today: Date) -> TaskRow {
        let mut meta: Vec<(String, Tone)> = Vec::new();
        let plain = |text: String| (text, Tone::Muted);
        if task.committed_day.as_deref().and_then(time::day_of) == Some(today)
            && self.view != View::MyDay
        {
            meta.push(plain("My Day".into()));
        }
        if !task.subtasks.is_empty() {
            let done = task.subtasks.iter().filter(|s| s.is_completed).count();
            meta.push(plain(format!("{done} of {}", task.subtasks.len())));
        }
        if let Some(day) = time::due_date(task) {
            let overdue = day < today && !task.is_completed();
            let tone = if overdue {
                Tone::Danger
            } else if day == today && !task.is_completed() {
                Tone::Warning
            } else {
                Tone::Muted
            };
            let prefix = if overdue { "Overdue · " } else { "" };
            meta.push((format!("{prefix}Due {}", time::day_label(day, today)), tone));
        }
        if task.recurrence_type().is_some() {
            meta.push(plain("Repeats".into()));
        }
        if task
            .body
            .as_ref()
            .is_some_and(|b| !note::body_text(b).is_empty())
        {
            meta.push(("Note".into(), Tone::Accent));
        }
        if self.view != View::Folder(task.parent_folder_id.clone())
            && let Some(folder) = self.store.folder(&task.parent_folder_id)
        {
            meta.push(plain(folder.name.clone()));
        }
        TaskRow {
            id: task.id.clone(),
            number,
            subject: task.subject.clone(),
            done: task.is_completed(),
            important: task.is_important(),
            selected: self.selected.as_deref() == Some(&task.id),
            cursor: self.cursor.as_deref() == Some(&task.id),
            meta,
        }
    }

    fn empty_state(&self, can_add: bool) -> Empty {
        let loaded = !self.store.folders.is_empty();
        match &self.status {
            Status::Connecting | Status::Syncing if !loaded => Empty::Loading,
            Status::Error(e) if !loaded => Empty::Failed(e.clone()),
            _ => Empty::Nothing {
                title: match &self.prefix_filter {
                    Some(key) => format!("No “{key}:” tasks in {}", self.view_title()),
                    None => format!("No tasks in {}", self.view_title()),
                },
                hint: if can_add {
                    "Type in “Add a task” above, or press Ctrl+N.".into()
                } else {
                    String::new()
                },
            },
        }
    }

    pub fn main_vm(&self) -> MainVm {
        let today = self.today();
        let folder = match &self.view {
            View::Folder(id) => self.store.folder(id),
            _ => None,
        };
        let editable_list = folder
            .filter(|f| writable(f) && !f.is_default_folder)
            .map(|f| f.id.clone());
        let can_add = folder.is_none_or(writable);
        let (open, done) = self.sections();
        let counts = format!("{} open · {} done", open.len(), done.len());
        let subtitle = match self.view {
            View::MyDay => format!("{} · {counts}", today.strftime("%A, %B %-d")),
            _ => counts,
        };
        let rows = |tasks: Vec<&Task>| -> Vec<TaskRow> {
            tasks
                .into_iter()
                .enumerate()
                .map(|(i, t)| self.task_row(t, i + 1, today))
                .collect()
        };
        let (open, done) = (rows(open), rows(done));
        let empty = (open.is_empty() && done.is_empty()).then(|| self.empty_state(can_add));
        let (icon, hue) = self.view_look(&self.view);
        MainVm {
            title: self.view_title(),
            subtitle,
            icon,
            hue,
            editable_list,
            can_add,
            prefix_filter: self.prefix_filter.clone(),
            open: SectionVm {
                label: "tasks",
                expanded: self.open_expanded,
                rows: open,
            },
            done: SectionVm {
                label: "completed",
                expanded: self.done_expanded,
                rows: done,
            },
            empty,
        }
    }

    pub fn detail_vm(&self) -> Option<DetailVm> {
        let task = self
            .selected
            .as_deref()
            .and_then(|id| self.store.task(id))?;
        let today = self.today();
        let tz = now_local().time_zone().clone();
        let reminder = time::reminder_at(task).map(|at| {
            let local = at.to_zoned_datetime(tz);
            format!(
                "{} · {}",
                local.strftime("%H:%M"),
                time::day_label(local.date(), today).to_lowercase()
            )
        });
        let created = task
            .created_date_time
            .as_deref()
            .and_then(time::day_of)
            .map(|d| format!("Created {}", time::day_label(d, today)))
            .unwrap_or_default();
        Some(DetailVm {
            id: task.id.clone(),
            done: task.is_completed(),
            important: task.is_important(),
            in_my_day: task.committed_day.as_deref().and_then(time::day_of) == Some(today),
            reminder,
            repeat: task.recurrence_type().map(|k| k.to_lowercase()),
            list: self
                .store
                .folder(&task.parent_folder_id)
                .map(|f| f.name.clone()),
            tag: highlight::prefix(&task.subject).map(|p| format!("[{}]", p.to_lowercase())),
            steps: task
                .subtasks
                .iter()
                .map(|s| (s.id.clone(), s.subject.clone(), s.is_completed))
                .collect(),
            created,
            back_label: self.view_title(),
        })
    }

    pub fn status_vm(&self) -> StatusVm {
        let (text, error) = match &self.status {
            Status::Connecting => ("Connecting…".to_string(), false),
            Status::Syncing => ("Syncing…".to_string(), false),
            Status::Synced(at) => {
                let local = at.to_zoned_datetime(now_local().time_zone().clone());
                (format!("● synced {}", local.strftime("%H:%M")), false)
            }
            Status::Error(e) => (e.clone(), true),
        };
        let text = match self.outbox_len() {
            0 => text,
            n => format!("{text} · {n} waiting to sync"),
        };
        StatusVm {
            text,
            error,
            offer_sign_in: self.offer_sign_in(),
        }
    }

    /// The keyboard mode pill: typing in a field, the lists, or normal.
    pub fn mode(&self, typing: bool) -> &'static str {
        if typing {
            "INSERT"
        } else if self.lists_focus {
            "LISTS"
        } else {
            "NORMAL"
        }
    }
}
