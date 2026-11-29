//! Keyboard shortcuts: the actions, their bindings, and the table the help dialog shows.

use gpui_kit::*;

actions!(
    mstodo,
    [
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
    ]
);

/// Ctrl+1..9: the Nth entry of the sidebar (`Store::nav_views`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = mstodo, no_json)]
pub struct GoView(pub usize);

/// The command palette, opened with this query (`due`, `remind`, ...); empty shows everything.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = mstodo, no_json)]
pub struct Palette(pub &'static str);

/// Every binding is under this context, set on the window's root element.
pub const CONTEXT: &str = "TodoApp";
/// Keys that mean something while typing (letters, Space, arrows, Enter, Delete) only apply
/// outside text inputs, which carry the "Input" context.
const TASKS: &str = "TodoApp && !Input";

fn one(key: &'static str, scope: &'static str, action: impl Action) -> Vec<KeyBinding> {
    vec![KeyBinding::new(key, action, Some(scope))]
}

/// Sections of the help dialog: heading, then (keys, what they do). Keys are split on two spaces,
/// each part shown as one key cap.
pub type Help = Vec<(&'static str, Vec<(&'static str, &'static str)>)>;

/// The key bindings and the help dialog's rows, from one table.
pub fn bindings() -> (Vec<KeyBinding>, Help) {
    let mut keys = Vec::new();
    let mut help: Help = Vec::new();
    let mut add = |section: &'static str,
                   shown: &'static str,
                   what: &'static str,
                   entries: Vec<KeyBinding>| {
        keys.extend(entries);
        match help.last_mut() {
            Some((name, rows)) if *name == section => rows.push((shown, what)),
            _ => help.push((section, vec![(shown, what)])),
        }
    };
    // ---- Move ----
    add(
        "Move",
        "j k  ↓ ↑",
        "Next / previous task",
        vec![
            KeyBinding::new("j", Down, Some(TASKS)),
            KeyBinding::new("down", Down, Some(TASKS)),
            KeyBinding::new("k", Up, Some(TASKS)),
            KeyBinding::new("up", Up, Some(TASKS)),
        ],
    );
    add(
        "Move",
        "g g  G",
        "First / last task",
        vec![
            KeyBinding::new("g g", First, Some(TASKS)),
            KeyBinding::new("shift-g", Last, Some(TASKS)),
        ],
    );
    add(
        "Move",
        "Ctrl+D  Ctrl+U",
        "Half a page down / up",
        // Only outside inputs: there Ctrl+D deletes forward (macOS).
        vec![
            KeyBinding::new("ctrl-d", HalfPageDown, Some(TASKS)),
            KeyBinding::new("ctrl-u", HalfPageUp, Some(TASKS)),
        ],
    );
    add(
        "Move",
        "h  l",
        "Lists ◂ tasks ▸ details; on the lists j k change the list",
        vec![
            KeyBinding::new("h", PaneLeft, Some(TASKS)),
            KeyBinding::new("left", PaneLeft, Some(TASKS)),
            KeyBinding::new("l", PaneRight, Some(TASKS)),
            KeyBinding::new("right", PaneRight, Some(TASKS)),
        ],
    );
    add(
        "Move",
        "Enter",
        "Open or close the details",
        one("enter", TASKS, ToggleDetail),
    );
    add(
        "Move",
        "Ctrl+1…9",
        "My Day, Important, Planned, then your lists",
        [
            "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8",
            "ctrl-9",
        ]
        .into_iter()
        .enumerate()
        .map(|(n, key)| KeyBinding::new(key, GoView(n), Some(CONTEXT)))
        .collect(),
    );
    add(
        "Move",
        "Ctrl+↑  Ctrl+↓",
        "Previous / next list",
        vec![
            KeyBinding::new("ctrl-up", PrevList, Some(CONTEXT)),
            KeyBinding::new("ctrl-down", NextList, Some(CONTEXT)),
        ],
    );
    add(
        "Move",
        "Ctrl+B",
        "Show or hide the lists (narrow window)",
        one("ctrl-b", CONTEXT, ToggleSidebar),
    );
    add(
        "Move",
        "Esc",
        "Leave the input, close the details",
        one("escape", CONTEXT, Back),
    );
    // ---- Task ----
    add(
        "Task",
        "o  a  Ctrl+N",
        "Add a task",
        vec![
            KeyBinding::new("o", NewTask, Some(TASKS)),
            KeyBinding::new("a", NewTask, Some(TASKS)),
            KeyBinding::new("ctrl-n", NewTask, Some(CONTEXT)),
        ],
    );
    add(
        "Task",
        "x  Space",
        "Complete or reopen",
        vec![
            KeyBinding::new("x", ToggleDone, Some(TASKS)),
            KeyBinding::new("space", ToggleDone, Some(TASKS)),
        ],
    );
    add("Task", "e", "Rename", one("e", TASKS, Rename));
    add(
        "Task",
        "s  Ctrl+I",
        "Important on or off",
        vec![
            KeyBinding::new("s", ToggleImportant, Some(TASKS)),
            KeyBinding::new("ctrl-i", ToggleImportant, Some(CONTEXT)),
        ],
    );
    add(
        "Task",
        "t  Ctrl+T",
        "My Day on or off",
        vec![
            KeyBinding::new("t", ToggleMyDay, Some(TASKS)),
            KeyBinding::new("ctrl-t", ToggleMyDay, Some(CONTEXT)),
        ],
    );
    add(
        "Task",
        "D  r  R",
        "Due date / reminder / repeat",
        vec![
            KeyBinding::new("shift-d", Palette("due"), Some(TASKS)),
            KeyBinding::new("r", Palette("remind"), Some(TASKS)),
            KeyBinding::new("shift-r", Palette("repeat"), Some(TASKS)),
        ],
    );
    add(
        "Task",
        "d d  Delete",
        "Delete",
        vec![
            KeyBinding::new("d d", DeleteTask, Some(TASKS)),
            KeyBinding::new("delete", DeleteTask, Some(TASKS)),
        ],
    );
    add(
        "Task",
        "f",
        "Only tasks with this prefix (Esc clears)",
        one("f", TASKS, FilterPrefix),
    );
    // ---- App ----
    add(
        "App",
        ":  /  Ctrl+K",
        "Command palette",
        vec![
            KeyBinding::new(":", Palette(""), Some(TASKS)),
            KeyBinding::new("/", Palette(""), Some(TASKS)),
            KeyBinding::new("ctrl-k", Palette(""), Some(CONTEXT)),
        ],
    );
    add("App", "Ctrl+L", "New list", one("ctrl-l", CONTEXT, NewList));
    add(
        "App",
        "Ctrl+R  F5",
        "Sync now",
        vec![
            KeyBinding::new("ctrl-r", SyncNow, Some(CONTEXT)),
            KeyBinding::new("f5", SyncNow, Some(CONTEXT)),
        ],
    );
    add(
        "App",
        "Ctrl+,",
        "Settings",
        one("ctrl-,", CONTEXT, ShowSettings),
    );
    add(
        "App",
        "?  Ctrl+/  F1",
        "This list",
        vec![
            KeyBinding::new("?", ShowHelp, Some(TASKS)),
            KeyBinding::new("ctrl-/", ShowHelp, Some(CONTEXT)),
            KeyBinding::new("f1", ShowHelp, Some(CONTEXT)),
        ],
    );
    add("App", "Ctrl+Q", "Quit", one("ctrl-q", CONTEXT, Quit));
    // The input component maps Ctrl+A to "start of line" on macOS (Emacs style) and Cmd+A to
    // select all; here Ctrl+A selects all everywhere, as on Linux.
    #[cfg(target_os = "macos")]
    keys.push(KeyBinding::new(
        "ctrl-a",
        gpui_kit::base::input::SelectAll,
        Some("Input"),
    ));
    (keys, help)
}
