use serde::{Deserialize, Serialize};

use super::{
    archive::ArchivedTabs, closed_groups::ClosedGroups, schedule::Routine, snooze::SnoozedTabs,
};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct TabUtilities {
    pub archive: ArchivedTabs,
    pub snoozed: SnoozedTabs,
    /// Tab groups closed, to reopen from sc://archive.
    #[serde(skip_serializing_if = "is_empty")]
    pub closed_groups: ClosedGroups,
    /// Named sets of tabs saved from sc://archive, kept when opened.
    #[serde(skip_serializing_if = "is_empty")]
    pub tab_sets: ClosedGroups,
    /// When saved tab sets open by themselves.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routines: Vec<Routine>,
    /// Days unused before a tab is archived; zero for never. One of `ARCHIVE_CHOICES`.
    #[serde(skip_serializing_if = "is_zero")]
    pub archive_after_days: u8,
}

fn is_empty(groups: &ClosedGroups) -> bool {
    groups.list().is_empty()
}

fn is_zero(days: &u8) -> bool {
    *days == 0
}
