use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::{Bookmarks, Chats, Downloads, HighlightStore, ReadingLibrary};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryData {
    pub bookmarks: Bookmarks,
    pub chats: Chats,
    pub downloads: Downloads,
    pub reading: ReadingLibrary,
    pub highlights: HighlightStore,
    pub permissions: Permissions,
    pub values: KeyValue,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyValue(BTreeMap<String, Value>);

impl KeyValue {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }
    pub fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.into(), value);
    }
    pub fn delete(&mut self, key: &str) {
        self.0.remove(key);
    }
}

pub use crate::privacy::permissions::{PermissionDecision, PermissionStore as Permissions};
