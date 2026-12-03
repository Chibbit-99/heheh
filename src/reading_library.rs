//! Local reading list collection. This module never opens pages or writes files.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::navigation::clean_address;
use crate::reading_list::{FINISHED_READING, MAX_READING_ITEMS, ReadingItem, is_half_read};

const MAX_URL_BYTES: usize = 8 * 1024;
const MAX_TITLE_UNITS: usize = 300;

/// Kept by the normal browser profile; private callers cannot read or mutate it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(from = "StoredReadingLibrary", rename_all = "camelCase")]
pub struct ReadingLibrary {
    next_id: u64,
    items: Vec<ReadingItem>,
}

impl Default for ReadingLibrary {
    fn default() -> Self {
        Self {
            next_id: 1,
            items: Vec::new(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct StoredReadingLibrary {
    next_id: u64,
    items: Vec<ReadingItem>,
}

impl From<StoredReadingLibrary> for ReadingLibrary {
    fn from(stored: StoredReadingLibrary) -> Self {
        let mut library = Self {
            next_id: stored.next_id.max(1),
            ..Self::default()
        };
        let mut ids = HashSet::new();
        let mut pages = HashSet::new();
        for mut item in stored.items {
            if library.items.len() >= MAX_READING_ITEMS {
                break;
            }
            let Ok(id) = item.id.parse::<u64>() else {
                continue;
            };
            if id == 0 || id == u64::MAX || item.id != id.to_string() {
                continue;
            }
            // Never reuse persisted IDs, including those rejected as duplicates.
            library.next_id = library.next_id.max(id + 1);
            let Some(url) = parse_web_url(&item.url) else {
                continue;
            };
            let key = page_key(&url);
            if ids.contains(&id) || pages.contains(&key) {
                continue;
            }
            ids.insert(id);
            pages.insert(key);
            item.url = url.into();
            item.title = bounded_title(&item.title);
            library.items.push(item);
        }
        library
    }
}

fn parse_web_url(address: &str) -> Option<Url> {
    if address.len() > MAX_URL_BYTES {
        return None;
    }
    let url = Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= MAX_URL_BYTES)
        .then_some(url)
}

/// Validate URLs before an internal-page action can use a saved address.
pub fn eligible_reading_url(address: &str) -> bool {
    parse_web_url(address).is_some()
}

fn page_key(url: &Url) -> String {
    let cleaned = clean_address(url.as_str());
    let cleaned = Url::parse(&cleaned).unwrap_or_else(|_| url.clone());
    let mut key = cleaned.origin().ascii_serialization();
    key.push_str(cleaned.path().trim_end_matches('/'));
    if let Some(query) = cleaned.query().filter(|query| !query.is_empty()) {
        key.push('?');
        key.push_str(query);
    }
    key
}

fn bounded_title(title: &str) -> String {
    let mut units = 0;
    title
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= MAX_TITLE_UNITS
        })
        .collect()
}

impl ReadingLibrary {
    pub fn items(&self, private: bool) -> &[ReadingItem] {
        if private { &[] } else { &self.items }
    }

    pub fn get(&self, id: &str, private: bool) -> Option<&ReadingItem> {
        self.items(private).iter().find(|item| item.id == id)
    }

    /// Add the current web page, newest first. A duplicate keeps its original
    /// metadata and order, but query parameters that identify pages stay distinct.
    pub fn add(
        &mut self,
        address: &str,
        title: &str,
        now_ms: i64,
        private: bool,
    ) -> Option<&ReadingItem> {
        if private {
            return None;
        }
        let url = parse_web_url(address)?;
        let target_key = page_key(&url);
        if let Some(index) = self.items.iter().position(|item| {
            parse_web_url(&item.url).is_some_and(|saved| page_key(&saved) == target_key)
        }) {
            return self.items.get(index);
        }
        let id = self.next_id.to_string();
        self.next_id = self.next_id.checked_add(1)?;
        if self.items.len() == MAX_READING_ITEMS {
            self.items.pop();
        }
        self.items.insert(
            0,
            ReadingItem {
                id,
                url: url.into(),
                title: bounded_title(title),
                added_at: now_ms,
                read_at: None,
                summary: None,
                minutes: None,
                progress: None,
            },
        );
        self.items.first()
    }

    /// Return whether the requested change was applied.
    pub fn set_read(&mut self, id: &str, read: bool, now_ms: i64, private: bool) -> bool {
        if private {
            return false;
        }
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        if item.read_at.is_some() == read {
            return false;
        }
        item.read_at = read.then_some(now_ms);
        true
    }

    pub fn mark_visited(&mut self, address: &str, now_ms: i64, private: bool) -> bool {
        if private {
            return false;
        }
        let Some(target) = parse_web_url(address).map(|url| page_key(&url)) else {
            return false;
        };
        let Some(item) = self.items.iter_mut().find(|item| {
            item.read_at.is_none()
                && parse_web_url(&item.url).is_some_and(|url| page_key(&url) == target)
        }) else {
            return false;
        };
        item.read_at = Some(now_ms);
        true
    }

    pub fn note_progress(&mut self, address: &str, progress: f64, private: bool) -> bool {
        if private || !progress.is_finite() {
            return false;
        }
        let Some(target) = parse_web_url(address).map(|url| page_key(&url)) else {
            return false;
        };
        let Some(item) = self
            .items
            .iter_mut()
            .find(|item| parse_web_url(&item.url).is_some_and(|url| page_key(&url) == target))
        else {
            return false;
        };
        let previous = item.progress.unwrap_or(0.0);
        let progress = (progress.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if previous >= FINISHED_READING || progress <= previous {
            return false;
        }
        item.progress = Some(progress);
        true
    }

    pub fn resume_fraction(&self, id: &str, private: bool) -> Option<f64> {
        self.get(id, private)
            .filter(|item| is_half_read(item))?
            .progress
    }

    pub fn remove(&mut self, id: &str, private: bool) -> bool {
        if private {
            return false;
        }
        let Some(index) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        self.items.remove(index);
        true
    }
}
