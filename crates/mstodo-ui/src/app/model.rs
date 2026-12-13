//! Small types of the app state: connection status, text inputs, dialogs, the palette.

use super::palette::Run;
use super::view::Icon;
use jiff::Timestamp;
use rune::TextEdit;

pub enum Status {
    Connecting,
    Syncing,
    Synced(Timestamp),
    Error(String),
}

/// Every text field of the window. The UI reads and edits them; the logic reads what was typed.
#[derive(Default)]
pub struct Inputs {
    pub new_task: TextEdit,
    pub new_list: TextEdit,
    pub list_name: TextEdit,
    pub title: TextEdit,
    pub new_step: TextEdit,
    pub note: TextEdit,
    pub due: TextEdit,
    pub palette: TextEdit,
}

impl Inputs {
    /// What was typed, trimmed.
    pub fn typed(edit: &TextEdit) -> String {
        edit.text.trim().to_string()
    }
}

/// A destructive action waiting for the user's yes.
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    DeleteTask(String),
    DeleteList(String),
}

impl Confirm {
    pub fn title(&self) -> &'static str {
        match self {
            Confirm::DeleteTask(_) => "Delete this task?",
            Confirm::DeleteList(_) => "Delete this list?",
        }
    }
}

#[derive(Default, Debug, PartialEq)]
pub enum Dialog {
    #[default]
    None,
    Palette,
    Settings,
    Help,
    About,
    Confirm(Confirm),
    /// A chooser opened from the settings dialog.
    Pick(PickKind),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickKind {
    Theme,
    DefaultList,
    Font,
    Updates,
}

/// One row of the command palette.
#[derive(Clone)]
pub struct Entry {
    pub group: &'static str,
    pub icon: Option<Icon>,
    pub label: String,
    pub hint: &'static str,
    pub run: Run,
}

#[derive(Default)]
pub struct PaletteState {
    /// The row under the keyboard, among the rows the query leaves.
    pub at: usize,
}

/// A message for the user: a failure (red) or news.
pub struct Notice {
    pub text: String,
    pub error: bool,
    pub at: std::time::Instant,
}

/// How long a notice stays up.
pub const NOTICE_FOR: std::time::Duration = std::time::Duration::from_secs(6);
