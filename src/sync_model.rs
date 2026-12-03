//! In-memory sync records and merge rules. No storage, transport or encryption.
//! This does not decide which settings an adapter may include in a sync record.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const DAY_MS: i64 = 86_400_000;
pub const MAX_SYNCED_HISTORY: usize = 5_000;
pub const SENT_TAB_DAYS: i64 = 30;
pub const MAX_SENT_TABS: usize = 100;
pub const DEVICE_STALE_DAYS: i64 = 90;

pub type SyncMap<T> = BTreeMap<String, T>;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub folder: Option<String>,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
    pub running: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedVisit {
    pub title: String,
    pub visit_count: u64,
    pub last_visit: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SyncDevice {
    pub name: String,
    pub seen: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SentTab {
    pub to: String,
    pub from: String,
    pub url: String,
    pub title: String,
    pub at: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct SyncData {
    pub bookmarks: SyncMap<String>,
    pub history: SyncMap<SyncedVisit>,
    pub settings: SyncMap<Value>,
    // A missing map differs from an explicitly empty map; older builds omit
    // these fields when they save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<SyncMap<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placements: Option<SyncMap<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folders: Option<SyncMap<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<SyncMap<Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<SyncMap<SyncDevice>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent: Option<SyncMap<SentTab>>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SyncTarget {
    pub id: String,
    pub name: String,
}

/// Other active devices, most recently seen first. Equal timestamps are ordered
/// by ID for a deterministic result independent of input map key order.
pub fn send_targets(
    devices: Option<&SyncMap<SyncDevice>>,
    self_id: &str,
    now: i64,
) -> Vec<SyncTarget> {
    let mut devices: Vec<_> = devices
        .into_iter()
        .flatten()
        .filter(|(id, device)| {
            id.as_str() != self_id && now.saturating_sub(device.seen) < DEVICE_STALE_DAYS * DAY_MS
        })
        .collect();
    devices.sort_by(|a, b| b.1.seen.cmp(&a.1.seen).then_with(|| a.0.cmp(b.0)));
    devices
        .into_iter()
        .map(|(id, device)| SyncTarget {
            id: id.clone(),
            name: device.name.clone(),
        })
        .collect()
}

pub enum OrderEntry<'a> {
    Folder(&'a str),
    Bookmark(&'a str),
}

pub fn order_key(entry: OrderEntry<'_>) -> String {
    match entry {
        OrderEntry::Folder(name) => format!("f:{name}"),
        OrderEntry::Bookmark(url) => format!("b:{url}"),
    }
}

/// Apply the saved order, preserving relative order for equal or unknown keys.
pub fn in_synced_order<T: Clone>(
    items: &[T],
    key_of: impl Fn(&T) -> String,
    wanted: &[String],
) -> Vec<T> {
    let rank: BTreeMap<_, _> = wanted
        .iter()
        .enumerate()
        .map(|(index, key)| (key.as_str(), index))
        .collect();
    let mut items: Vec<_> = items.iter().collect();
    items.sort_by_cached_key(|item| {
        rank.get(key_of(item).as_str())
            .copied()
            .unwrap_or(usize::MAX)
    });
    items.into_iter().cloned().collect()
}

/// When an entry existed in base, absence on either side is a deletion and
/// wins over an edit. New entries are kept, and true conflicts use resolve.
pub fn merge_entries<T: Clone + PartialEq>(
    base: &SyncMap<T>,
    local: &SyncMap<T>,
    remote: &SyncMap<T>,
    resolve: impl Fn(&T, &T) -> T,
) -> SyncMap<T> {
    let keys: BTreeSet<_> = local.keys().chain(remote.keys()).collect();
    keys.into_iter()
        .filter_map(|key| {
            let before = base.get(key);
            let value = match (local.get(key), remote.get(key)) {
                (Some(mine), Some(theirs)) => {
                    if mine == theirs || Some(theirs) == before {
                        mine.clone()
                    } else if Some(mine) == before {
                        theirs.clone()
                    } else {
                        resolve(mine, theirs)
                    }
                }
                (Some(value), None) | (None, Some(value)) if before.is_none() => value.clone(),
                _ => return None,
            };
            Some((key.clone(), value))
        })
        .collect()
}

fn local_choice<T: Clone>(local: &T, _: &T) -> T {
    local.clone()
}

fn merge_optional<T: Clone + PartialEq>(
    base: Option<&SyncMap<T>>,
    local: Option<&SyncMap<T>>,
    remote: Option<&SyncMap<T>>,
    preserve_if_remote_missing: bool,
    resolve: impl Fn(&T, &T) -> T,
) -> SyncMap<T> {
    let empty = SyncMap::new();
    let local = local.unwrap_or(&empty);
    if preserve_if_remote_missing && remote.is_none() {
        return local.clone();
    }
    merge_entries(
        base.unwrap_or(&empty),
        local,
        remote.unwrap_or(&empty),
        resolve,
    )
}

fn newest_visit(a: &SyncedVisit, b: &SyncedVisit) -> SyncedVisit {
    let primary = if a.last_visit >= b.last_visit { a } else { b };
    let title = [&primary.title, &a.title, &b.title]
        .into_iter()
        .find(|title| !title.is_empty())
        .cloned()
        .unwrap_or_default();
    SyncedVisit {
        title,
        visit_count: a.visit_count.max(b.visit_count),
        last_visit: a.last_visit.max(b.last_visit),
    }
}

fn keep_recent<T>(entries: SyncMap<T>, limit: usize, time: impl Fn(&T) -> i64) -> SyncMap<T> {
    if entries.len() <= limit {
        return entries;
    }
    let mut entries: Vec<_> = entries.into_iter().collect();
    entries.sort_by(|a, b| time(&b.1).cmp(&time(&a.1)).then_with(|| a.0.cmp(&b.0)));
    entries.truncate(limit);
    entries.into_iter().collect()
}

/// Merge already supplied records. An old peer that omits folder-related maps
/// has not deleted their contents. An explicit empty map is a valid deletion.
pub fn merge_sync(base: &SyncData, local: &SyncData, remote: &SyncData, now: i64) -> SyncData {
    let sent = merge_optional(
        base.sent.as_ref(),
        local.sent.as_ref(),
        remote.sent.as_ref(),
        false,
        local_choice,
    )
    .into_iter()
    .filter(|(_, tab)| now.saturating_sub(tab.at) < SENT_TAB_DAYS * DAY_MS)
    .collect();
    SyncData {
        groups: Some(merge_optional(
            base.groups.as_ref(),
            local.groups.as_ref(),
            remote.groups.as_ref(),
            true,
            local_choice,
        )),
        placements: Some(merge_optional(
            base.placements.as_ref(),
            local.placements.as_ref(),
            remote.placements.as_ref(),
            true,
            local_choice,
        )),
        folders: Some(merge_optional(
            base.folders.as_ref(),
            local.folders.as_ref(),
            remote.folders.as_ref(),
            true,
            local_choice,
        )),
        order: Some(merge_optional(
            base.order.as_ref(),
            local.order.as_ref(),
            remote.order.as_ref(),
            true,
            local_choice,
        )),
        bookmarks: merge_entries(
            &base.bookmarks,
            &local.bookmarks,
            &remote.bookmarks,
            local_choice,
        ),
        history: keep_recent(
            merge_entries(&base.history, &local.history, &remote.history, newest_visit),
            MAX_SYNCED_HISTORY,
            |visit| visit.last_visit,
        ),
        settings: merge_entries(
            &base.settings,
            &local.settings,
            &remote.settings,
            local_choice,
        ),
        devices: Some(merge_optional(
            base.devices.as_ref(),
            local.devices.as_ref(),
            remote.devices.as_ref(),
            false,
            |a, b| {
                if a.seen >= b.seen {
                    a.clone()
                } else {
                    b.clone()
                }
            },
        )),
        sent: Some(keep_recent(sent, MAX_SENT_TABS, |tab| tab.at)),
    }
}
