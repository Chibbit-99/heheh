use serde::{Deserialize, Serialize};

/// A closed tab kept for later recovery. Times are Unix milliseconds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivedTab {
    pub id: String,
    pub url: String,
    pub title: String,
    pub container: Option<String>,
    pub archived_at: i64,
    /// Most recent activity before the tab was archived.
    pub last_active_at: i64,
    /// Whether the person archived this tab themselves.
    pub by_hand: bool,
}

/// Inactive days before archiving, with zero meaning never.
pub const ARCHIVE_CHOICES: [u8; 6] = [0, 1, 3, 7, 14, 30];
pub const MAX_ARCHIVED: usize = 500;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ClosedGroupTab {
    pub url: String,
    pub title: String,
    pub container: Option<String>,
}

/// A closed tab group, including tab order and optional split-view state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedGroup {
    pub id: String,
    pub name: String,
    pub closed_at: i64,
    pub tabs: Vec<ClosedGroupTab>,
    /// When set, the two tabs were saved from split view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<bool>,
}

pub const MAX_CLOSED_GROUPS: usize = 30;
