use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

use super::{
    is_local_host,
    site_tweaks::{belongs_to_site, is_site_host, site_base},
};

pub const BLOCK_PASS_MS: u64 = 15 * 60_000;
pub const GRACE_PASS_MS: u64 = 60_000;
pub const DEFAULT_BLOCK_MESSAGE: &str = "You chose to block this site.";
const MAX_CACHED_HOSTS: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleWhen {
    Always,
    Schedule,
    Focus,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CategoryMode {
    #[default]
    Off,
    Always,
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockRule {
    pub id: String,
    pub domain: String,
    pub when: RuleWhen,
    pub days: Vec<u8>,
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockerConfig {
    pub enabled: bool,
    pub rules: Vec<BlockRule>,
    pub messages: Vec<String>,
    pub categories: Vec<String>,
    pub category_mode: CategoryMode,
    pub allowlist: Vec<String>,
}

impl Default for BlockerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rules: Vec::new(),
            messages: Vec::new(),
            categories: Vec::new(),
            category_mode: CategoryMode::Off,
            allowlist: Vec::new(),
        }
    }
}

pub fn to_domain(input: &str) -> Option<String> {
    let text = input.trim().to_ascii_lowercase();
    if text.is_empty() {
        return None;
    }
    let address = if text.contains("://") {
        text
    } else {
        format!("https://{text}")
    };
    let url = Url::parse(&address).ok()?;
    let host = site_base(url.host_str()?);
    ((host == "localhost" || host.contains('.')) && is_site_host(&host)).then_some(host)
}

pub fn minutes(clock: &str) -> Option<u16> {
    let [h1, h2, b':', m1, m2] = clock.as_bytes() else {
        return None;
    };
    if ![h1, h2, m1, m2].iter().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let hour = (h1 - b'0') * 10 + h2 - b'0';
    let minute = (m1 - b'0') * 10 + m2 - b'0';
    ((hour < 24) && (minute < 60)).then_some(u16::from(hour) * 60 + u16::from(minute))
}

pub fn valid_config(config: &BlockerConfig) -> bool {
    fn short_list(values: &[String], count: usize, length: usize) -> bool {
        values.len() <= count
            && values
                .iter()
                .all(|value| !value.is_empty() && value.encode_utf16().count() <= length)
    }
    config.rules.len() <= 500
        && config.rules.iter().all(|rule| {
            rule.id.encode_utf16().count() <= 64
                && rule.domain.encode_utf16().count() <= 253
                && rule.days.iter().all(|day| *day <= 6)
                && minutes(&rule.start).is_some()
                && minutes(&rule.end).is_some()
        })
        && short_list(&config.messages, 100, 500)
        && short_list(&config.categories, 50, 80)
        && short_list(&config.allowlist, 1000, 253)
}

pub fn rule_active(
    rule: &BlockRule,
    focus: bool,
    weekday_sunday_zero: u8,
    local_minute: u16,
) -> bool {
    match rule.when {
        RuleWhen::Always => true,
        RuleWhen::Focus => focus,
        RuleWhen::Schedule => {
            let (Some(start), Some(end)) = (minutes(&rule.start), minutes(&rule.end)) else {
                return false;
            };
            if start <= end {
                rule.days.contains(&weekday_sunday_zero)
                    && local_minute >= start
                    && local_minute < end
            } else if local_minute >= start {
                rule.days.contains(&weekday_sunday_zero)
            } else {
                local_minute < end && rule.days.contains(&((weekday_sunday_zero % 7 + 6) % 7))
            }
        }
    }
}

fn screen_host(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(site_base(url.host_str()?))
}

fn allowed(config: &BlockerConfig, host: &str) -> bool {
    config
        .allowlist
        .iter()
        .any(|domain| belongs_to_site(host, domain))
}

pub fn block_reason(
    config: &BlockerConfig,
    focus: bool,
    address: &str,
    weekday: u8,
    local_minute: u16,
) -> Option<String> {
    if !config.enabled {
        return None;
    }
    let host = screen_host(address)?;
    if allowed(config, &host) {
        return None;
    }
    let rule = config.rules.iter().find(|rule| {
        belongs_to_site(&host, &rule.domain) && rule_active(rule, focus, weekday, local_minute)
    })?;
    Some(match rule.when {
        RuleWhen::Always => "This site is always blocked.".into(),
        RuleWhen::Focus => "This site is blocked during Focus Mode.".into(),
        RuleWhen::Schedule => format!("This site is blocked until {}.", rule.end),
    })
}

pub fn host_to_classify(config: &BlockerConfig, focus: bool, address: &str) -> Option<String> {
    if !config.enabled
        || config.categories.is_empty()
        || config.category_mode == CategoryMode::Off
        || (config.category_mode == CategoryMode::Focus && !focus)
    {
        return None;
    }
    let host = screen_host(address)?;
    if allowed(config, &host)
        || is_local_host(&host)
        || host.starts_with('[')
        || host.ends_with(".test")
    {
        return None;
    }
    Some(host)
}

pub fn blocked_page_url(url: &str, reason: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("url", url)
        .append_pair("reason", reason)
        .finish();
    format!("sc://blocked/?{query}")
}

pub fn pick_message(messages: &[String], sample: f64) -> &str {
    if !(0.0..1.0).contains(&sample) {
        return DEFAULT_BLOCK_MESSAGE;
    }
    messages
        .get((sample * messages.len() as f64).floor() as usize)
        .map_or(DEFAULT_BLOCK_MESSAGE, String::as_str)
}

pub fn grace_wait_seconds(taken: u32) -> u64 {
    (5 * 2_u64.pow(taken.min(4))).min(60)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryCache {
    signature: Vec<String>,
    hosts: BTreeMap<String, Option<String>>,
}

impl CategoryCache {
    pub fn get(&self, categories: &[String], host: &str) -> Option<Option<&str>> {
        if self.signature != categories {
            return None;
        }
        self.hosts.get(host).map(Option::as_deref)
    }

    pub fn remember(&mut self, categories: &[String], host: &str, category: Option<String>) {
        if !is_site_host(host)
            || category
                .as_ref()
                .is_some_and(|category| !categories.contains(category))
        {
            return;
        }
        if self.signature != categories {
            self.signature = categories.to_owned();
            self.hosts.clear();
        }
        if self.hosts.len() >= MAX_CACHED_HOSTS && !self.hosts.contains_key(host) {
            self.hosts.pop_first();
        }
        self.hosts.insert(host.to_owned(), category);
    }
}

#[derive(Debug, Default)]
pub struct BlockerState {
    pub cache: CategoryCache,
    passes: BTreeMap<String, u64>,
    graces: BTreeMap<String, Grace>,
}

#[derive(Debug, Default)]
struct Grace {
    day: String,
    taken: u32,
    asked_at: Option<u64>,
}

impl BlockerState {
    pub fn screen(
        &self,
        config: &BlockerConfig,
        focus: bool,
        address: &str,
        now_ms: u64,
        weekday: u8,
        local_minute: u16,
    ) -> Option<String> {
        let host = screen_host(address)?;
        if self
            .passes
            .get(&host)
            .is_some_and(|&expires| now_ms < expires)
        {
            return None;
        }
        block_reason(config, focus, address, weekday, local_minute).or_else(|| {
            let host = host_to_classify(config, focus, address)?;
            let category = self.cache.get(&config.categories, &host)??;
            Some(format!(
                "This site looks like {category}, one of your blocked categories."
            ))
        })
    }

    pub fn pass(&mut self, address: &str, now_ms: u64) {
        if let Some(host) = screen_host(address) {
            self.passes.retain(|_, expires| *expires > now_ms);
            self.passes
                .insert(host, now_ms.saturating_add(BLOCK_PASS_MS));
        }
    }

    pub fn ask_grace(&mut self, address: &str, day: &str, now_ms: u64) -> Option<u64> {
        let host = screen_host(address)?;
        self.graces.retain(|_, grace| grace.day == day);
        let grace = self.graces.entry(host).or_insert_with(|| Grace {
            day: day.into(),
            ..Grace::default()
        });
        grace.asked_at = Some(now_ms);
        Some(grace_wait_seconds(grace.taken))
    }

    pub fn take_grace(&mut self, address: &str, day: &str, now_ms: u64) -> bool {
        let Some(host) = screen_host(address) else {
            return false;
        };
        let Some(grace) = self.graces.get_mut(&host).filter(|grace| grace.day == day) else {
            return false;
        };
        let delay = grace_wait_seconds(grace.taken) * 1000 - 250;
        if grace
            .asked_at
            .is_none_or(|asked| now_ms.saturating_sub(asked) < delay)
        {
            return false;
        }
        grace.taken = grace.taken.saturating_add(1);
        grace.asked_at = None;
        self.passes.retain(|_, expires| *expires > now_ms);
        self.passes
            .insert(host, now_ms.saturating_add(GRACE_PASS_MS));
        true
    }
}
