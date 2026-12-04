use crate::archive::{ClosedGroup, MAX_CLOSED_GROUPS};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct ClosedGroups(Vec<ClosedGroup>);

impl ClosedGroups {
    pub fn list(&self) -> &[ClosedGroup] {
        &self.0
    }
    pub fn add(&mut self, group: ClosedGroup) -> Option<&ClosedGroup> {
        if group.tabs.is_empty() {
            return None;
        }
        self.0.retain(|other| other.name != group.name);
        self.0.insert(0, group);
        self.0.truncate(MAX_CLOSED_GROUPS);
        self.0.first()
    }
    pub fn take(&mut self, id: &str) -> Option<ClosedGroup> {
        self.0
            .iter()
            .position(|group| group.id == id)
            .map(|i| self.0.remove(i))
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}
