//! Wire types of todob2 (PascalCase JSON). Unknown fields are ignored; values stay as the server sends them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A list ("task folder"). Custom lists have `folder_type: None`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub is_default_folder: bool,
    #[serde(default)]
    pub is_shared_folder: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub folder_type: Option<String>,
    #[serde(default)]
    pub order_date_time: Option<String>,
    #[serde(default)]
    pub theme_color: Option<String>,
    #[serde(default)]
    pub show_completed_tasks: bool,
    #[serde(default)]
    pub parent_folder_group_id: Option<String>,
}

impl Folder {
    /// "Assigned to me": Planner tasks.
    pub const PLANNER: &str = "PlannerTaskList";
    pub const FLAGGED_EMAIL: &str = "com.microsoft.outlook.email.flagged";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DateTimeTz {
    pub date_time: String,
    pub time_zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Body {
    pub content: String,
    pub content_type: String,
}

/// A step ("subtask").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Step {
    pub id: String,
    pub subject: String,
    #[serde(default)]
    pub is_completed: bool,
    #[serde(default)]
    pub order_date_time: Option<String>,
    #[serde(default)]
    pub completed_date_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Task {
    pub id: String,
    pub parent_folder_id: String,
    pub subject: String,
    /// `NotStarted` or `Completed` (others may exist).
    pub status: String,
    /// `Normal` or `High` (others may exist).
    pub importance: String,
    #[serde(default)]
    pub body: Option<Body>,
    #[serde(default)]
    pub due_date_time: Option<DateTimeTz>,
    #[serde(default)]
    pub reminder_date_time: Option<DateTimeTz>,
    #[serde(default)]
    pub is_reminder_on: bool,
    /// `{"RecurrenceType": "Weekly", ...}`; kept whole so nothing is lost on a round trip.
    #[serde(default)]
    pub recurrence: Option<Value>,
    /// My Day: set to the day the task was added to it (`2026-11-27T00:00:00Z`).
    #[serde(default)]
    pub committed_day: Option<String>,
    #[serde(default)]
    pub committed_order: Option<String>,
    #[serde(default)]
    pub completed_date_time: Option<DateTimeTz>,
    #[serde(default)]
    pub created_date_time: Option<String>,
    #[serde(default)]
    pub last_modified_date_time: Option<String>,
    #[serde(default)]
    pub order_date_time: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub subtasks: Vec<Step>,
    /// Attachments and links (`EntityType: "file"` for Outlook attachments).
    #[serde(default)]
    pub linked_entities: Vec<Value>,
}

impl Task {
    pub fn is_completed(&self) -> bool {
        self.status == "Completed"
    }

    pub fn is_important(&self) -> bool {
        self.importance == "High"
    }

    pub fn recurrence_type(&self) -> Option<&str> {
        self.recurrence.as_ref()?.get("RecurrenceType")?.as_str()
    }
}

/// One page of a list call: `{"Value": [...], "DeltaLink": "..."}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Page<T> {
    #[serde(default = "Vec::new")]
    pub value: Vec<T>,
    #[serde(default)]
    pub delta_link: Option<String>,
}

/// An event from `/realtime` (`KeepAlive`, `Setting`, ...).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RealtimeEvent {
    #[serde(rename = "Type")]
    pub kind: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    #[serde(default)]
    pub payload: Option<Value>,
}
