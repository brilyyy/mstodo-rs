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
    add("Ctrl+N", "Add a task", one("ctrl-n", CONTEXT, NewTask));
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
        "Enter",
        "Open or close the details",
        one("enter", TASKS, ToggleDetail),
    );
    add(
        "Space",
        "Complete or reopen",
        one("space", TASKS, ToggleDone),
    );
    add(
        "Ctrl+I  s",
        "Important on or off",
        vec![
            KeyBinding::new("ctrl-i", ToggleImportant, Some(CONTEXT)),
            KeyBinding::new("s", ToggleImportant, Some(TASKS)),
        ],
    );
    add(
        "Ctrl+T",
        "Add to or remove from My Day",
        one("ctrl-t", CONTEXT, ToggleMyDay),
    );
    add(
        "f",
        "Show only tasks with this task's prefix (Esc clears)",
        one("f", TASKS, FilterPrefix),
    );
    add(
        "Delete",
        "Delete the task",
        one("delete", TASKS, DeleteTask),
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
        "Ctrl+/  F1",
        "This list of shortcuts",
        vec![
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
