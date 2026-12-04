//! Local profile storage for aggregate Privacy Stats, with caller-driven flushes.

use super::{
    Day, FLUSH_MS, KEEP_DAYS, MAX_HOSTS_PER_DAY, PRIVACY_STATS_KEY, PrivacyStats, PrivacyWeek,
};
use crate::profile::Profile;
use jiff::civil::Date;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io,
    time::{Duration, Instant},
};
use url::Host;

// Even corrupted counters at this limit cannot overflow a week total.
const MAX_DAILY_COUNT: u64 = u64::MAX / KEEP_DAYS as u64;
const MAX_HOST_BYTES: usize = 253;
const MAX_STAGED_DAYS: usize = KEEP_DAYS as usize * 2;
const TICK: Duration = Duration::from_millis(FLUSH_MS);

/// Owns pending counters for exactly the normal profile borrowed at load time.
/// The host supplies a calendar day and an elapsed-time receipt; no timer runs here.
pub struct PrivacyStatsStore<'a> {
    profile: &'a mut Profile,
    stats: PrivacyStats,
    next_flush: Option<Instant>,
}

impl<'a> PrivacyStatsStore<'a> {
    pub fn open(profile: &'a mut Profile, started: Instant) -> io::Result<Self> {
        if profile.is_private() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Private profiles do not collect privacy stats",
            ));
        }
        let stats = match profile.data.library.values.get(PRIVACY_STATS_KEY) {
            Some(saved) => read_saved(saved)?,
            None => PrivacyStats::default(),
        };
        Ok(Self {
            profile,
            stats,
            next_flush: started.checked_add(TICK),
        })
    }

    /// Accepts only a tracker hostname, not a page address or a tracker URL.
    /// Missing or invalid hosts count as anonymous aggregate blocks.
    pub fn note_blocked(&mut self, day: Date, tracker_host: Option<&str>) -> io::Result<()> {
        let counters = self.for_day(day)?;
        if counters.blocked == MAX_DAILY_COUNT {
            return Ok(());
        }
        counters.blocked += 1;
        if let Some(host) = tracker_host.and_then(canonical_host) {
            let host = host.strip_prefix("www.").unwrap_or(&host);
            if !host.is_empty()
                && (counters.hosts.contains_key(host) || counters.hosts.len() < MAX_HOSTS_PER_DAY)
            {
                add_one(counters.hosts.entry(host.to_owned()).or_default());
            }
        }
        Ok(())
    }

    pub fn note_banner(&mut self, day: Date) -> io::Result<()> {
        add_one(&mut self.for_day(day)?.banners);
        Ok(())
    }

    pub fn week(&self, today: Date) -> PrivacyWeek {
        self.stats.week(today)
    }

    pub fn next_flush_in(&self, now: Instant) -> Option<Duration> {
        self.next_flush
            .map(|deadline| deadline.saturating_duration_since(now))
    }

    /// Consider one periodic flush without replaying missed ticks. A late receipt
    /// retains the original 30-second phase; a failed save remains dirty.
    pub fn on_tick(&mut self, now: Instant, today: Date) -> io::Result<bool> {
        let Some(deadline) = self.next_flush.filter(|deadline| now >= *deadline) else {
            return Ok(false);
        };
        let elapsed = now.duration_since(deadline).as_nanos() % TICK.as_nanos();
        let until_next = Duration::from_nanos((TICK.as_nanos() - elapsed) as u64);
        self.next_flush = now.checked_add(until_next);
        self.persist(today)
    }

    pub fn flush_on_shutdown(&mut self, today: Date) -> io::Result<bool> {
        self.persist(today)
    }

    fn for_day(&mut self, day: Date) -> io::Result<&mut Day> {
        let key = day.to_string();
        if self.stats.days.len() >= MAX_STAGED_DAYS && !self.stats.days.contains_key(&key) {
            return Err(io::Error::other(
                "Flush privacy stats before adding another day",
            ));
        }
        self.stats.dirty = true;
        Ok(self.stats.days.entry(key).or_default())
    }

    fn persist(&mut self, today: Date) -> io::Result<bool> {
        if !self.stats.dirty {
            return Ok(false);
        }
        let mut pending = self.stats.clone();
        pending.prepare_flush(today);
        let value = serde_json::to_value(&pending)?;
        let store = &mut self.profile.data.library.values;
        let old = store.get(PRIVACY_STATS_KEY).cloned();
        store.set(PRIVACY_STATS_KEY, value);
        self.profile.changed();
        if let Err(error) = self.profile.flush() {
            let store = &mut self.profile.data.library.values;
            if let Some(old) = old {
                store.set(PRIVACY_STATS_KEY, old);
            } else {
                store.delete(PRIVACY_STATS_KEY);
            }
            return Err(error);
        }
        pending.mark_saved();
        self.stats = pending;
        Ok(true)
    }
}

fn add_one(count: &mut u64) {
    *count = count.saturating_add(1).min(MAX_DAILY_COUNT);
}

fn canonical_host(host: &str) -> Option<String> {
    if host.is_empty()
        || host.len() > MAX_HOST_BYTES
        || (host.contains(':') && !(host.starts_with('[') && host.ends_with(']')))
        || host
            .chars()
            .any(|ch| ch.is_whitespace() || matches!(ch, '/' | '\\' | '?' | '#' | '@' | '%' | '='))
    {
        return None;
    }
    let host = Host::parse(host).ok()?.to_string();
    (!host.is_empty()
        && host.len() <= MAX_HOST_BYTES
        && host.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b':' | b'[' | b']')
        }))
    .then_some(host)
}

fn invalid_store() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid local privacy stats")
}

fn read_saved(value: &Value) -> io::Result<PrivacyStats> {
    let days = value
        .as_object()
        .filter(|days| days.len() <= KEEP_DAYS as usize)
        .ok_or_else(invalid_store)?;
    let mut stats = PrivacyStats::default();
    for (label, data) in days {
        let date = label.parse::<Date>().map_err(|_| invalid_store())?;
        if date.to_string() != *label || data.as_object().is_none_or(|entry| entry.len() != 3) {
            return Err(invalid_store());
        }
        let count = |value: &Value| {
            value
                .as_u64()
                .filter(|&count| count <= MAX_DAILY_COUNT)
                .ok_or_else(invalid_store)
        };
        let blocked = count(&data["blocked"])?;
        let banners = count(&data["banners"])?;
        let hosts = data["hosts"]
            .as_object()
            .filter(|hosts| hosts.len() <= MAX_HOSTS_PER_DAY)
            .ok_or_else(invalid_store)?;
        let mut known = BTreeMap::new();
        let mut remaining = blocked;
        for (host, value) in hosts {
            let count = count(value)?;
            if count == 0
                || count > remaining
                || canonical_host(host).as_deref() != Some(host.as_str())
            {
                return Err(invalid_store());
            }
            remaining -= count;
            known.insert(host.clone(), count);
        }
        stats.days.insert(
            label.clone(),
            Day {
                blocked,
                banners,
                hosts: known,
            },
        );
    }
    Ok(stats)
}
