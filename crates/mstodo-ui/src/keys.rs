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

/// The key bindings and the (keys, what it does) rows of the help dialog, from one table.
pub fn bindings() -> (Vec<KeyBinding>, Vec<(&'static str, &'static str)>) {
    let mut keys = Vec::new();
    let mut help = Vec::new();
    let mut add = |shown: &'static str, what: &'static str, entries: Vec<KeyBinding>| {
        keys.extend(entries);
        help.push((shown, what));
    };
    add(
        "Ctrl+N  o  a",
        "Add a task",
        vec![
            KeyBinding::new("ctrl-n", NewTask, Some(CONTEXT)),
            KeyBinding::new("o", NewTask, Some(TASKS)),
            KeyBinding::new("a", NewTask, Some(TASKS)),
        ],
    );
    add("Ctrl+L", "New list", one("ctrl-l", CONTEXT, NewList));
    add(
        "Esc",
        "Leave the input, close the details",
        one("escape", CONTEXT, Back),
    );
    add(
        "↑ ↓  k j",
        "Move between tasks",
        vec![
            KeyBinding::new("up", Up, Some(TASKS)),
            KeyBinding::new("k", Up, Some(TASKS)),
            KeyBinding::new("down", Down, Some(TASKS)),
            KeyBinding::new("j", Down, Some(TASKS)),
        ],
    );
    add(
        "g g  G",
        "First / last task",
        vec![
            KeyBinding::new("g g", First, Some(TASKS)),
            KeyBinding::new("shift-g", Last, Some(TASKS)),
        ],
    );
    add(
        "h  l",
        "Lists ◂ tasks ▸ details (j/k then move between lists)",
        vec![
            KeyBinding::new("h", PaneLeft, Some(TASKS)),
            KeyBinding::new("left", PaneLeft, Some(TASKS)),
            KeyBinding::new("l", PaneRight, Some(TASKS)),
            KeyBinding::new("right", PaneRight, Some(TASKS)),
        ],
    );
    add(
        "Enter",
        "Open or close the details",
        one("enter", TASKS, ToggleDetail),
    );
    add(
        "x  Space",
        "Complete or reopen",
        vec![
            KeyBinding::new("x", ToggleDone, Some(TASKS)),
            KeyBinding::new("space", ToggleDone, Some(TASKS)),
        ],
    );
    add("e", "Rename the task", one("e", TASKS, Rename));
    add(
        "Ctrl+I  s",
        "Important on or off",
        vec![
            KeyBinding::new("ctrl-i", ToggleImportant, Some(CONTEXT)),
            KeyBinding::new("s", ToggleImportant, Some(TASKS)),
        ],
    );
    add(
        "Ctrl+T  t",
        "Add to or remove from My Day",
        vec![
            KeyBinding::new("ctrl-t", ToggleMyDay, Some(CONTEXT)),
            KeyBinding::new("t", ToggleMyDay, Some(TASKS)),
        ],
    );
    add(
        "D  r  R",
        "Due date / reminder / repeat",
        vec![
            KeyBinding::new("shift-d", Palette("due"), Some(TASKS)),
            KeyBinding::new("r", Palette("remind"), Some(TASKS)),
            KeyBinding::new("shift-r", Palette("repeat"), Some(TASKS)),
        ],
    );
    add(
        "Ctrl+K  :  /",
        "Command palette: lists and every action",
        vec![
            KeyBinding::new("ctrl-k", Palette(""), Some(CONTEXT)),
            KeyBinding::new(":", Palette(""), Some(TASKS)),
            KeyBinding::new("/", Palette(""), Some(TASKS)),
        ],
    );
    add(
        "f",
        "Show only tasks with this task's prefix (Esc clears)",
        one("f", TASKS, FilterPrefix),
    );
    add(
        "d d  Delete",
        "Delete the task",
        vec![
            KeyBinding::new("d d", DeleteTask, Some(TASKS)),
            KeyBinding::new("delete", DeleteTask, Some(TASKS)),
        ],
    );
    add(
        "Ctrl+1 … 9",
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
        "Ctrl+↑ ↓",
        "Previous / next list",
        vec![
            KeyBinding::new("ctrl-up", PrevList, Some(CONTEXT)),
            KeyBinding::new("ctrl-down", NextList, Some(CONTEXT)),
        ],
    );
    add(
        "Ctrl+R  F5",
        "Sync now",
        vec![
            KeyBinding::new("ctrl-r", SyncNow, Some(CONTEXT)),
            KeyBinding::new("f5", SyncNow, Some(CONTEXT)),
        ],
    );
    add(
        "?  Ctrl+/  F1",
        "This list of shortcuts",
        vec![
            KeyBinding::new("?", ShowHelp, Some(TASKS)),
            KeyBinding::new("ctrl-/", ShowHelp, Some(CONTEXT)),
            KeyBinding::new("f1", ShowHelp, Some(CONTEXT)),
        ],
    );
    add(
        "Ctrl+B",
        "Show or hide the lists in a narrow window",
        one("ctrl-b", CONTEXT, ToggleSidebar),
    );
    add("Ctrl+,", "Settings", one("ctrl-,", CONTEXT, ShowSettings));
    add("Ctrl+Q", "Quit", one("ctrl-q", CONTEXT, Quit));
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
