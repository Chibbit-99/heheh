pub mod store;

use std::collections::BTreeMap;

use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};
use url::Url;

pub const PRIVACY_STATS_KEY: &str = "privacy:stats";
pub const FLUSH_MS: u64 = 30_000;
const KEEP_DAYS: i64 = 14;
const MAX_HOSTS_PER_DAY: usize = 40;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Day {
    blocked: u64,
    banners: u64,
    hosts: BTreeMap<String, u64>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrivacyStats {
    days: BTreeMap<String, Day>,
    #[serde(skip)]
    dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyWeek {
    pub blocked: u64,
    pub banners: u64,
    pub daily: Vec<DailyBlocked>,
    pub top_hosts: Vec<TrackerCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyBlocked {
    pub day: String,
    pub blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerCount {
    pub host: String,
    pub count: u64,
}

impl PrivacyStats {
    pub fn note_blocked(&mut self, day: Date, address: Option<&str>) {
        let entry = self.days.entry(day.to_string()).or_default();
        entry.blocked += 1;
        if let Some(url) = address.and_then(|address| Url::parse(address).ok())
            && let Some(host) = url.host_str()
        {
            let host = host.strip_prefix("www.").unwrap_or(host);
            if !host.is_empty()
                && (entry.hosts.contains_key(host) || entry.hosts.len() < MAX_HOSTS_PER_DAY)
            {
                *entry.hosts.entry(host.into()).or_default() += 1;
            }
        }
        self.dirty = true;
    }

    pub fn note_banner(&mut self, day: Date) {
        self.days.entry(day.to_string()).or_default().banners += 1;
        self.dirty = true;
    }

    pub fn week(&self, today: Date) -> PrivacyWeek {
        let mut week = PrivacyWeek {
            blocked: 0,
            banners: 0,
            daily: Vec::new(),
            top_hosts: Vec::new(),
        };
        let mut hosts = BTreeMap::<&str, u64>::new();
        for offset in (0..7).rev() {
            let day = today.saturating_sub(offset.days()).to_string();
            let stats = self.days.get(&day);
            let blocked = stats.map_or(0, |entry| entry.blocked);
            week.daily.push(DailyBlocked { day, blocked });
            week.blocked += blocked;
            if let Some(stats) = stats {
                week.banners += stats.banners;
                for (host, count) in &stats.hosts {
                    *hosts.entry(host).or_default() += count;
                }
            }
        }
        let mut hosts: Vec<_> = hosts.into_iter().collect();
        hosts.sort_unstable_by(|(a_host, a_count), (b_host, b_count)| {
            b_count.cmp(a_count).then_with(|| a_host.cmp(b_host))
        });
        week.top_hosts = hosts
            .into_iter()
            .take(5)
            .map(|(host, count)| TrackerCount {
                host: host.into(),
                count,
            })
            .collect();
        week
    }

    /// Prunes the data on flush. The caller saves it when this returns true and marks it saved only on success.
    pub fn prepare_flush(&mut self, today: Date) -> bool {
        if self.dirty {
            let oldest = today.saturating_sub((KEEP_DAYS - 1).days()).to_string();
            let newest = today.to_string();
            self.days.retain(|day, _| *day >= oldest && *day <= newest);
        }
        self.dirty
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }
}
