use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::archive::{ArchivedTab, MAX_ARCHIVED};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct ArchivedTabs(Vec<ArchivedTab>);

impl ArchivedTabs {
    pub fn list(&self) -> &[ArchivedTab] {
        &self.0
    }

    pub fn add(&mut self, tabs: Vec<ArchivedTab>) {
        let replaced = tabs
            .iter()
            .map(|tab| tab.url.as_str())
            .collect::<HashSet<_>>();
        self.0
            .retain(|entry| !replaced.contains(entry.url.as_str()));
        self.0.splice(..0, tabs);
        self.0.truncate(MAX_ARCHIVED);
    }

    pub fn take(&mut self, id: &str) -> Option<ArchivedTab> {
        self.0
            .iter()
            .position(|entry| entry.id == id)
            .map(|index| self.0.remove(index))
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
