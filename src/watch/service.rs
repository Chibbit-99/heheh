//! Profile-local Watch list and settlement of caller-supplied readings.
//! This module does not load pages, schedule work, or send notifications.

use super::{
    MAX_DIFF_LINES, MAX_WATCH_HISTORY, MAX_WATCH_TEXT, MAX_WATCHES, PageWatch, Reading,
    is_watch_target,
};
use crate::profile::Profile;
use serde::Deserialize;
use std::{collections::HashSet, fmt, io};

const KEY: &str = "watch:pages";
const MAX_ADDRESS_BYTES: usize = 8_192;
// A 1,000-UTF-16-unit selector allowed by PageWatch cannot exceed this bound.
const MAX_SELECTOR_BYTES: usize = 3_000;
const MAX_ERROR_BYTES: usize = 1_024;
pub const MAX_READING_BYTES: usize = 1_048_576;

#[derive(Debug)]
pub enum WatchError {
    PrivateProfile,
    InvalidWatch,
    InvalidTime,
    InvalidReading,
    ListFull,
    InvalidStore,
    Save(io::Error),
}

impl fmt::Display for WatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::PrivateProfile => "Watch is not available in a private profile.",
            Self::InvalidWatch => "The watch is not valid.",
            Self::InvalidTime => "The check time is not valid.",
            Self::InvalidReading => "The reading is not valid.",
            Self::ListFull => "The watch list is full.",
            Self::InvalidStore => "The saved watch list is not valid.",
            Self::Save(_) => "The watch list could not be saved.",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for WatchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Save(error) => Some(error),
            _ => None,
        }
    }
}

pub struct WatchService<'a> {
    profile: &'a mut Profile,
}

/// The exact existing watch and most recent reading when a caller began a check.
/// Only the service can issue a ticket; take a fresh one for each attempted read.
pub struct WatchTicket {
    id: String,
    url: String,
    selector: Option<String>,
    last_checked_at: Option<i64>,
}

impl WatchTicket {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn selector(&self) -> Option<&str> {
        self.selector.as_deref()
    }
}

impl<'a> WatchService<'a> {
    pub fn new(profile: &'a mut Profile) -> Result<Self, WatchError> {
        if profile.is_private() {
            return Err(WatchError::PrivateProfile);
        }
        Ok(Self { profile })
    }

    pub fn list(&self) -> Result<Vec<PageWatch>, WatchError> {
        let Some(value) = self.profile.data.library.values.get(KEY) else {
            return Ok(Vec::new());
        };
        let entries = value.as_array().ok_or(WatchError::InvalidStore)?;
        if entries.len() > MAX_WATCHES {
            return Err(WatchError::InvalidStore);
        }

        let mut watches = Vec::with_capacity(entries.len());
        let mut identities = HashSet::with_capacity(entries.len());
        for entry in entries {
            let watch: PageWatch =
                PageWatch::deserialize(entry).map_err(|_| WatchError::InvalidStore)?;
            if !valid_saved_watch(&watch) || !identities.insert(watch.id.clone()) {
                return Err(WatchError::InvalidStore);
            }
            watches.push(watch);
        }
        Ok(watches)
    }

    pub fn add(
        &mut self,
        address: &str,
        title: &str,
        selector: Option<&str>,
    ) -> Result<PageWatch, WatchError> {
        if address.len() > MAX_ADDRESS_BYTES
            || selector.is_some_and(|selector| selector.len() > MAX_SELECTOR_BYTES)
        {
            return Err(WatchError::InvalidWatch);
        }
        let mut candidate =
            PageWatch::new(String::new(), address, title, selector.map(str::to_owned))
                .ok_or(WatchError::InvalidWatch)?;
        let mut watches = self.list()?;
        if let Some(existing) = watches
            .iter()
            .find(|watch| watch.url == candidate.url && watch.selector == candidate.selector)
        {
            return Ok(existing.clone());
        }
        if watches.len() >= MAX_WATCHES {
            return Err(WatchError::ListFull);
        }
        // This ID stays with the record, and removing/readding the same URL creates
        // a new identity so an earlier result cannot update the replacement.
        candidate.id = (0..8)
            .map(|_| format!("{:032x}", rand::random::<u128>()))
            .find(|id| !watches.iter().any(|watch| watch.id.as_str() == id.as_str()))
            .ok_or(WatchError::InvalidWatch)?;
        watches.push(candidate.clone());
        self.save(&watches)?;
        Ok(candidate)
    }

    pub fn remove(&mut self, id: &str) -> Result<bool, WatchError> {
        let mut watches = self.list()?;
        let count = watches.len();
        watches.retain(|watch| watch.id != id);
        let changed = watches.len() != count;
        if changed {
            self.save(&watches)?;
        }
        Ok(changed)
    }

    pub fn mark_seen(&mut self, id: Option<&str>) -> Result<bool, WatchError> {
        let mut watches = self.list()?;
        let mut changed = false;
        for watch in &mut watches {
            if watch.unseen && id.is_none_or(|id| watch.id == id) {
                watch.unseen = false;
                changed = true;
            }
        }
        if changed {
            self.save(&watches)?;
        }
        Ok(changed)
    }

    pub fn due_ids(&self, now: i64) -> Result<Vec<String>, WatchError> {
        check_time(now)?;
        Ok(self
            .list()?
            .into_iter()
            .filter(|watch| watch.due(now))
            .map(|watch| watch.id)
            .collect())
    }

    pub fn begin_check(&self, id: &str) -> Result<Option<WatchTicket>, WatchError> {
        Ok(self
            .list()?
            .into_iter()
            .find(|watch| watch.id == id)
            .map(|watch| WatchTicket {
                id: watch.id,
                url: watch.url,
                selector: watch.selector,
                last_checked_at: watch.last_checked_at,
            }))
    }

    /// Store a bounded synthetic or host-supplied reading, not an instruction to
    /// fetch a page. A stale ticket is a no-op; it never modifies a replacement.
    pub fn finish_check(
        &mut self,
        ticket: WatchTicket,
        reading: Result<Option<&str>, &str>,
        now: i64,
    ) -> Result<Option<Reading>, WatchError> {
        check_time(now)?;
        match reading {
            Ok(Some(text)) if text.len() > MAX_READING_BYTES => {
                return Err(WatchError::InvalidReading);
            }
            Err(error) if error.is_empty() || error.len() > MAX_ERROR_BYTES => {
                return Err(WatchError::InvalidReading);
            }
            _ => {}
        }
        let mut watches = self.list()?;
        let Some(watch) = watches.iter_mut().find(|watch| {
            watch.id == ticket.id
                && watch.url == ticket.url
                && watch.selector == ticket.selector
                && watch.last_checked_at == ticket.last_checked_at
        }) else {
            return Ok(None);
        };
        if watch.last_checked_at.is_some_and(|at| now <= at) {
            return Err(WatchError::InvalidTime);
        }
        let result = watch.record(reading, now);
        self.save(&watches)?;
        Ok(Some(result))
    }

    fn save(&mut self, watches: &[PageWatch]) -> Result<(), WatchError> {
        let value = serde_json::to_value(watches).map_err(|_| WatchError::InvalidStore)?;
        let store = &mut self.profile.data.library.values;
        let previous = store.get(KEY).cloned();
        store.set(KEY, value);
        self.profile.changed();
        if let Err(error) = self.profile.flush() {
            let store = &mut self.profile.data.library.values;
            if let Some(previous) = previous {
                store.set(KEY, previous);
            } else {
                store.delete(KEY);
            }
            return Err(WatchError::Save(error));
        }
        Ok(())
    }
}

fn check_time(now: i64) -> Result<(), WatchError> {
    if now < 0 {
        return Err(WatchError::InvalidTime);
    }
    Ok(())
}

fn valid_saved_watch(watch: &PageWatch) -> bool {
    let valid_text =
        |text: &str| text.encode_utf16().take(MAX_WATCH_TEXT + 1).count() <= MAX_WATCH_TEXT;
    let valid_diff = |lines: &[String]| {
        lines.len() <= MAX_DIFF_LINES
            && lines
                .iter()
                .flat_map(|line| line.encode_utf16())
                .take(MAX_WATCH_TEXT + 1)
                .count()
                <= MAX_WATCH_TEXT
    };
    !watch.id.is_empty()
        && watch.id.len() <= 64
        && watch
            .id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        && watch.url.len() <= MAX_ADDRESS_BYTES
        && watch
            .selector
            .as_ref()
            .is_none_or(|selector| selector.len() <= MAX_SELECTOR_BYTES)
        && PageWatch::new(String::new(), &watch.url, "", watch.selector.clone()).is_some()
        && watch.title.encode_utf16().count() <= 200
        && valid_text(&watch.last_text)
        && watch
            .error
            .as_ref()
            .is_none_or(|error| error.len() <= MAX_ERROR_BYTES)
        && watch
            .summary
            .as_ref()
            .is_none_or(|summary| summary.encode_utf16().count() <= 600)
        && watch.last_checked_at.is_none_or(|now| now >= 0)
        && watch.changed_at.is_none_or(|changed| {
            changed >= 0 && watch.last_checked_at.is_some_and(|at| changed <= at)
        })
        && watch.target.is_none_or(is_watch_target)
        && watch.value.is_none_or(f64::is_finite)
        && watch.history.as_ref().is_none_or(|history| {
            history.len() <= MAX_WATCH_HISTORY
                && history.iter().all(|point| {
                    point.value.is_finite()
                        && point.at >= 0
                        && watch.last_checked_at.is_some_and(|at| point.at <= at)
                })
                && history.windows(2).all(|pair| pair[0].at <= pair[1].at)
        })
        && valid_diff(&watch.added)
        && valid_diff(&watch.removed)
}
