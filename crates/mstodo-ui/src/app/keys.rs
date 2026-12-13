//! Keyboard shortcuts: the actions, one binding table, key-event matching, and what each action
//! does to the state. The table also feeds the help dialog.

use super::{Confirm, Dialog, Effect, State};
use mstodo_core::highlight;
use rune::{Key, KeyEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewTask,
    NewList,
    Back,
    Up,
    Down,
    First,
    Last,
    HalfPageDown,
    HalfPageUp,
    PaneLeft,
    PaneRight,
    Rename,
    ToggleDetail,
    ToggleDone,
    ToggleImportant,
    ToggleMyDay,
    FilterPrefix,
    DeleteTask,
    PrevList,
    NextList,
    SyncNow,
    ShowHelp,
    ShowSettings,
    ToggleSidebar,
    Quit,
    /// Ctrl+1..9: the Nth entry of the sidebar.
    GoView(usize),
    /// The command palette, opened with this query (`due`, `remind`, ...); empty shows everything.
    Palette(&'static str),
}

/// Where a binding applies. Keys that mean something while typing (letters, Space, arrows,
/// Enter, Delete) only apply outside text inputs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Anywhere,
    Tasks,
}

struct Binding {
    /// One token per key press: `j`, `G`, `ctrl-d`, `enter`; two for `g g`.
    keys: &'static [&'static str],
    scope: Scope,
    action: Action,
}

/// Sections of the help dialog: heading, then (keys, what they do). Keys are split on two
/// spaces, each part shown as one key cap.
pub type Help = Vec<(&'static str, Vec<(&'static str, &'static str)>)>;

struct Table {
    bindings: Vec<Binding>,
    help: Help,
}

fn table() -> &'static Table {
    static TABLE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE.get_or_init(build)
}

fn build() -> Table {
    use Action::*;
    use Scope::*;
    let mut bindings = Vec::new();
    let mut help: Help = Vec::new();
    let mut add = |section: &'static str,
                   shown: &'static str,
                   what: &'static str,
                   entries: &[(&'static [&'static str], Scope, Action)]| {
        for (keys, scope, action) in entries {
            bindings.push(Binding {
                keys,
                scope: *scope,
                action: *action,
            });
        }
        match help.last_mut() {
            Some((name, rows)) if *name == section => rows.push((shown, what)),
            _ => help.push((section, vec![(shown, what)])),
        }
    };
    add(
        "Move",
        "j k  ↓ ↑",
        "Next / previous task",
        &[
            (&["j"], Tasks, Down),
            (&["down"], Tasks, Down),
            (&["k"], Tasks, Up),
            (&["up"], Tasks, Up),
        ],
    );
    add(
        "Move",
        "g g  G",
        "First / last task",
        &[(&["g", "g"], Tasks, First), (&["G"], Tasks, Last)],
    );
    add(
        "Move",
        "Ctrl+D  Ctrl+U",
        "Half a page down / up",
        &[
            (&["ctrl-d"], Tasks, HalfPageDown),
            (&["ctrl-u"], Tasks, HalfPageUp),
        ],
    );
    add(
        "Move",
        "h  l",
        "Lists ◂ tasks ▸ details; on the lists j k change the list",
        &[
            (&["h"], Tasks, PaneLeft),
            (&["left"], Tasks, PaneLeft),
            (&["l"], Tasks, PaneRight),
            (&["right"], Tasks, PaneRight),
        ],
    );
    add(
        "Move",
        "Enter",
        "Open or close the details",
        &[(&["enter"], Tasks, ToggleDetail)],
    );
    add(
        "Move",
        "Ctrl+1…9",
        "My Day, Important, Planned, then your lists",
        &[
            (&["ctrl-1"], Anywhere, GoView(0)),
            (&["ctrl-2"], Anywhere, GoView(1)),
            (&["ctrl-3"], Anywhere, GoView(2)),
            (&["ctrl-4"], Anywhere, GoView(3)),
            (&["ctrl-5"], Anywhere, GoView(4)),
            (&["ctrl-6"], Anywhere, GoView(5)),
            (&["ctrl-7"], Anywhere, GoView(6)),
            (&["ctrl-8"], Anywhere, GoView(7)),
            (&["ctrl-9"], Anywhere, GoView(8)),
        ],
    );
    add(
        "Move",
        "Ctrl+↑  Ctrl+↓",
        "Previous / next list",
        &[
            (&["ctrl-up"], Anywhere, PrevList),
            (&["ctrl-down"], Anywhere, NextList),
        ],
    );
    add(
        "Move",
        "Ctrl+B",
        "Show or hide the lists (narrow window)",
        &[(&["ctrl-b"], Anywhere, ToggleSidebar)],
    );
    add(
        "Move",
        "Esc",
        "Leave the input, close the details",
        &[(&["escape"], Anywhere, Back)],
    );
    add(
        "Task",
        "o  a  Ctrl+N",
        "Add a task",
        &[
            (&["o"], Tasks, NewTask),
            (&["a"], Tasks, NewTask),
            (&["ctrl-n"], Anywhere, NewTask),
        ],
    );
    add(
        "Task",
        "x  Space",
        "Complete or reopen",
        &[(&["x"], Tasks, ToggleDone), (&["space"], Tasks, ToggleDone)],
    );
    add("Task", "e", "Rename", &[(&["e"], Tasks, Rename)]);
    add(
        "Task",
        "s  Ctrl+I",
        "Important on or off",
        &[
            (&["s"], Tasks, ToggleImportant),
            (&["ctrl-i"], Anywhere, ToggleImportant),
        ],
    );
    add(
        "Task",
        "t  Ctrl+T",
        "My Day on or off",
        &[
            (&["t"], Tasks, ToggleMyDay),
            (&["ctrl-t"], Anywhere, ToggleMyDay),
        ],
    );
    add(
        "Task",
        "D  r  R",
        "Due date / reminder / repeat",
        &[
            (&["D"], Tasks, Palette("due")),
            (&["r"], Tasks, Palette("remind")),
            (&["R"], Tasks, Palette("repeat")),
        ],
    );
    add(
        "Task",
        "d d  Delete",
        "Delete task, or custom list in LISTS mode",
        &[
            (&["d", "d"], Tasks, DeleteTask),
            (&["delete"], Tasks, DeleteTask),
        ],
    );
    add(
        "Task",
        "f",
        "Only tasks with this prefix (Esc clears)",
        &[(&["f"], Tasks, FilterPrefix)],
    );
    add(
        "App",
        ":  /  Ctrl+K",
        "Command palette",
        &[
            (&[":"], Tasks, Palette("")),
            (&["/"], Tasks, Palette("")),
            (&["ctrl-k"], Anywhere, Palette("")),
        ],
    );
    add(
        "App",
        "Ctrl+L",
        "New list",
        &[(&["ctrl-l"], Anywhere, NewList)],
    );
    add(
        "App",
        "Ctrl+R  F5",
        "Sync now",
        &[
            (&["ctrl-r"], Anywhere, SyncNow),
            (&["f5"], Anywhere, SyncNow),
        ],
    );
    add(
        "App",
        "Ctrl+,",
        "Settings",
        &[(&["ctrl-,"], Anywhere, ShowSettings)],
    );
    add(
        "App",
        "?  Ctrl+/  F1",
        "This list",
        &[
            (&["?"], Tasks, ShowHelp),
            (&["ctrl-/"], Anywhere, ShowHelp),
            (&["f1"], Anywhere, ShowHelp),
        ],
    );
    add("App", "Ctrl+Q", "Quit", &[(&["ctrl-q"], Anywhere, Quit)]);
    help.push((
        "Details",
        vec![
            ("Tab  Shift+Tab", "Next / previous control"),
            ("Enter  Space", "Activate the focused control"),
            ("e  u", "Edit title / due date"),
            ("i  n", "Add a step / edit note"),
            ("Ctrl+S", "Save note"),
        ],
    ));
    Table { bindings, help }
}

pub fn help() -> &'static Help {
    &table().help
}

/// A key press as the table's token: `j`, `G`, `ctrl-d`, `enter`, `f5`. `None` for keys no
/// binding uses (modifiers, media keys, typing with Alt).
pub fn token(event: &KeyEvent) -> Option<String> {
    let ctrl = event.mods.ctrl || event.mods.cmd;
    Some(match &event.key {
        Key::Command(c) => {
            let c = c.to_ascii_lowercase();
            let key = if c == ' ' {
                "space".to_string()
            } else {
                c.to_string()
            };
            format!("ctrl-{key}")
        }
        Key::Text(text) if ctrl => format!("ctrl-{}", text.to_lowercase()),
        Key::Text(_) if event.mods.alt => return None,
        Key::Text(text) if text == " " => "space".into(),
        Key::Text(text) if text.chars().count() == 1 => text.clone(),
        Key::Enter => "enter".into(),
        Key::Escape => "escape".into(),
        Key::Delete => "delete".into(),
        Key::Up if ctrl => "ctrl-up".into(),
        Key::Down if ctrl => "ctrl-down".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Function(n) => format!("f{n}"),
        _ => return None,
    })
}

/// The action a key press means, given the first key of a pending two-key binding. `typing` is
/// whether a text input has focus. Keeps `pending` up to date.
pub fn resolve(pending: &mut Option<char>, event: &KeyEvent, typing: bool) -> Option<Action> {
    let token = token(event)?;
    let first = pending.take();
    let candidates = table()
        .bindings
        .iter()
        .filter(|b| b.scope == Scope::Anywhere || !typing);
    let mut waits = false;
    for binding in candidates {
        match (binding.keys, first) {
            ([only], None) if *only == token => return Some(binding.action),
            ([a, b], Some(f)) if a.starts_with(f) && a.len() == 1 && *b == token => {
                return Some(binding.action);
            }
            ([a, _], None) if *a == token => waits = true,
            _ => {}
        }
    }
    if waits {
        *pending = token.chars().next();
        return None;
    }
    // A second key that completes nothing starts over as a first key.
    if first.is_some() {
        return resolve(pending, event, typing);
    }
    None
}

impl State {
    /// Do what a shortcut or a palette row asks.
    pub fn act(&mut self, action: Action) {
        match action {
            Action::NewTask => self.push(Effect::Focus("new-task")),
            Action::NewList => {
                self.drawer_open = true;
                self.push(Effect::Focus("new-list"));
            }
            Action::Back => self.escape(),
            Action::Up => self.step(false),
            Action::Down => self.step(true),
            Action::First => self.jump(false),
            Action::Last => self.jump(true),
            Action::HalfPageDown => self.half_page(true),
            Action::HalfPageUp => self.half_page(false),
            Action::PaneLeft => self.pane_left(),
            Action::PaneRight => self.pane_right(),
            Action::Rename => self.rename_cursor(),
            Action::ToggleDetail => {
                if self.lists_focus {
                    self.pane_right();
                } else if let Some(id) = self.cursor.clone() {
                    self.toggle_detail(&id);
                }
            }
            Action::ToggleDone => {
                if let Some(task) = self.cursor_task() {
                    let (id, done) = (task.id.clone(), !task.is_completed());
                    self.set_completed(&id, done);
                }
            }
            Action::ToggleImportant => {
                if let Some(task) = self.cursor_task() {
                    let (id, important) = (task.id.clone(), !task.is_important());
                    self.edit_task(&id, mstodo_api::patch::important(important));
                }
            }
            Action::ToggleMyDay => {
                if let Some(id) = self.cursor.clone() {
                    self.toggle_my_day(&id);
                }
            }
            Action::FilterPrefix => {
                let key = self
                    .cursor_task()
                    .and_then(|t| highlight::prefix(&t.subject))
                    .map(str::to_ascii_lowercase);
                if key.is_some() {
                    self.prefix_filter = key;
                }
            }
            Action::DeleteTask => {
                if let Some(id) = self.cursor.clone() {
                    self.dialog = Dialog::Confirm(Confirm::DeleteTask(id));
                }
            }
            Action::GoView(n) => {
                let view = self.store.nav_views().get(n).cloned();
                self.go_to(view);
            }
            Action::PrevList => {
                let view = self.store.view_offset(&self.view, -1);
                self.go_to(view);
            }
            Action::NextList => {
                let view = self.store.view_offset(&self.view, 1);
                self.go_to(view);
            }
            Action::SyncNow => self.sync(),
            Action::ShowHelp => self.dialog = Dialog::Help,
            Action::ShowSettings => self.dialog = Dialog::Settings,
            Action::ToggleSidebar => self.drawer_open = !self.drawer_open,
            Action::Quit => self.quit(),
            Action::Palette(query) => self.open_palette(query),
        }
    }

    /// A key press: resolve it against the table and run it. True when it was a shortcut.
    pub fn on_key(&mut self, event: &KeyEvent, typing: bool) -> bool {
        // Esc closes an open dialog before it means anything else.
        if !matches!(self.dialog, Dialog::None) {
            return false;
        }
        match resolve(&mut self.pending_key, event, typing) {
            Some(Action::DeleteTask) if self.lists_focus => {
                // Protected lists must not fall through to the task under the cursor.
                if let Some(id) = self.main_vm().editable_list {
                    self.dialog = Dialog::Confirm(Confirm::DeleteList(id));
                }
                true
            }
            Some(action) => {
                self.act(action);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    fn key(text: &str) -> KeyEvent {
        KeyEvent {
            key: Key::Text(text.into()),
            mods: Mods::default(),
        }
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent {
            key: Key::Command(c),
            mods: Mods {
                cmd: true,
                ctrl: true,
                ..Mods::default()
            },
        }
    }

    #[test]
    fn letters_act_only_outside_inputs() {
        let mut pending = None;
        assert_eq!(resolve(&mut pending, &key("j"), false), Some(Action::Down));
        assert_eq!(resolve(&mut pending, &key("j"), true), None);
    }

    #[test]
    fn ctrl_chords_work_while_typing() {
        let mut pending = None;
        assert_eq!(
            resolve(&mut pending, &ctrl('k'), true),
            Some(Action::Palette(""))
        );
    }

    #[test]
    fn two_key_bindings_wait_for_the_second_key() {
        let mut pending = None;
        assert_eq!(resolve(&mut pending, &key("g"), false), None);
        assert_eq!(pending, Some('g'));
        assert_eq!(resolve(&mut pending, &key("g"), false), Some(Action::First));
        assert_eq!(resolve(&mut pending, &key("d"), false), None);
        assert_eq!(
            resolve(&mut pending, &key("x"), false),
            Some(Action::ToggleDone)
        );
    }

    #[test]
    fn shifted_letters_are_their_own_tokens() {
        let mut pending = None;
        let shifted = KeyEvent {
            key: Key::Text("G".into()),
            mods: Mods {
                shift: true,
                ..Mods::default()
            },
        };
        assert_eq!(resolve(&mut pending, &shifted, false), Some(Action::Last));
    }

    #[test]
    fn no_binding_is_shadowed() {
        let mut seen = std::collections::HashSet::new();
        for b in &table().bindings {
            assert!(
                seen.insert((b.keys, b.scope == Scope::Anywhere)),
                "{:?} twice",
                b.keys
            );
        }
    }
}
