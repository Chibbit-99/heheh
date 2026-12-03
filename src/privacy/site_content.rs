use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use super::site_tweaks::{belongs_to_site, is_site_host, site_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteContentBlock {
    Scripts,
    Images,
    Popups,
    Drm,
}

pub type SiteContentRules = BTreeMap<String, Vec<SiteContentBlock>>;
pub const MAX_SITE_CONTENT: usize = 500;

pub const SITE_CONTENT_BLOCKS: &[(SiteContentBlock, &str, &str, &str)] = &[
    (
        SiteContentBlock::Scripts,
        "JavaScript",
        "Blocked: most sites won’t work",
        "Allowed",
    ),
    (SiteContentBlock::Images, "Images", "Blocked", "Allowed"),
    (
        SiteContentBlock::Popups,
        "Pop-ups",
        "Blocked, even after a click",
        "Only after a click",
    ),
    (
        SiteContentBlock::Drm,
        "Protected content",
        "Blocked",
        "Can play DRM video and music",
    ),
];

pub fn site_block_word(label: &str) -> String {
    if label == "JavaScript" {
        label.into()
    } else {
        label.to_lowercase()
    }
}

pub fn valid_site_content(rules: &SiteContentRules) -> bool {
    rules.len() <= MAX_SITE_CONTENT
        && rules.iter().all(|(site, blocks)| {
            is_site_host(site)
                && blocks.len() <= 4
                && blocks.iter().collect::<BTreeSet<_>>().len() == blocks.len()
        })
}

pub fn site_blocks(rules: &SiteContentRules, address: &str, kind: SiteContentBlock) -> bool {
    site_of(address).is_some_and(|host| {
        rules
            .iter()
            .any(|(site, blocks)| blocks.contains(&kind) && belongs_to_site(&host, site))
    })
}

pub fn set_site_block(
    rules: &mut SiteContentRules,
    site: &str,
    kind: SiteContentBlock,
    blocked: bool,
) {
    if !is_site_host(site) {
        return;
    }
    if blocked && !rules.contains_key(site) && rules.len() >= MAX_SITE_CONTENT {
        return;
    }
    let blocks = rules.entry(site.to_owned()).or_default();
    blocks.retain(|block| *block != kind);
    if blocked {
        blocks.push(kind);
    }
    if blocks.is_empty() {
        rules.remove(site);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteAutoplay {
    Allow,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteDark {
    Darken,
    Own,
}

pub fn valid_site_choices<T>(rules: &BTreeMap<String, T>) -> bool {
    rules.len() <= MAX_SITE_CONTENT && rules.keys().all(|site| is_site_host(site))
}

fn closest_site_choice<'a, T>(rules: &'a BTreeMap<String, T>, address: &str) -> Option<&'a T> {
    let host = site_of(address)?;
    rules
        .iter()
        .filter(|(base, _)| belongs_to_site(&host, base))
        .max_by_key(|(base, _)| base.len())
        .map(|(_, value)| value)
}

pub fn site_darkened(rules: &BTreeMap<String, SiteDark>, url: &str, everywhere: bool) -> bool {
    closest_site_choice(rules, url).map_or(everywhere, |choice| *choice == SiteDark::Darken)
}

pub fn autoplay_blocked(
    rules: &BTreeMap<String, SiteAutoplay>,
    url: &str,
    everywhere: bool,
) -> bool {
    closest_site_choice(rules, url).map_or(everywhere, |choice| *choice == SiteAutoplay::Block)
}

pub fn set_site_dark(
    rules: &mut BTreeMap<String, SiteDark>,
    site: &str,
    darken: bool,
    everywhere: bool,
) {
    set_choice(
        rules,
        site,
        (darken != everywhere).then_some(if darken {
            SiteDark::Darken
        } else {
            SiteDark::Own
        }),
    );
}

pub fn set_site_autoplay(
    rules: &mut BTreeMap<String, SiteAutoplay>,
    site: &str,
    blocked: bool,
    everywhere: bool,
) {
    set_choice(
        rules,
        site,
        (blocked != everywhere).then_some(if blocked {
            SiteAutoplay::Block
        } else {
            SiteAutoplay::Allow
        }),
    );
}

fn set_choice<T>(rules: &mut BTreeMap<String, T>, site: &str, value: Option<T>) {
    if !is_site_host(site) {
        return;
    }
    match value {
        Some(value) if rules.len() < MAX_SITE_CONTENT || rules.contains_key(site) => {
            rules.insert(site.into(), value);
        }
        None => {
            rules.remove(site);
        }
        _ => {}
    }
}

pub const SCRIPTS_BLOCKED_CSP: &str = "script-src 'none'; worker-src 'none'";

pub fn with_scripts_blocked(headers: &mut BTreeMap<String, Vec<String>>) {
    let key = headers
        .keys()
        .find(|name| name.eq_ignore_ascii_case("Content-Security-Policy"))
        .cloned()
        .unwrap_or_else(|| "Content-Security-Policy".into());
    headers
        .entry(key)
        .or_default()
        .push(SCRIPTS_BLOCKED_CSP.into());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrmState {
    Off,
    Starting,
    Ready,
    Failed,
    Unsupported,
}

pub fn drm_status_text(
    state: DrmState,
    enabled: bool,
    version: Option<&str>,
    error: Option<&str>,
) -> String {
    if !enabled {
        return "Off: protected video and music won’t play anywhere.".into();
    }
    match state {
        DrmState::Off => "Widevine starts with scTerra.".into(),
        DrmState::Starting if version.is_some_and(|v| !v.is_empty()) => {
            "Widevine is starting…".into()
        }
        DrmState::Starting => {
            "Downloading Widevine from Google. Pages opened before it finishes need a reload."
                .into()
        }
        DrmState::Ready => format!(
            "Widevine {}is ready.",
            version
                .filter(|v| !v.is_empty())
                .map_or(String::new(), |v| format!("{v} "))
        ),
        DrmState::Failed => error.unwrap_or("Widevine didn’t install.").into(),
        DrmState::Unsupported => error
            .unwrap_or("This build of scTerra can’t play protected content.")
            .into(),
    }
}

pub const MAX_SITE_NOTIFICATIONS: usize = 100;
pub const MAX_NOTIFICATION_TEXT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteNotification {
    pub id: u64,
    pub origin: String,
    pub site: String,
    pub title: String,
    pub body: String,
    pub at: u64,
    pub tab_id: Option<u64>,
    pub held: bool,
    pub read: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationQuiet {
    Never,
    Focus,
    Always,
}

pub fn hold_notification(quiet: NotificationQuiet, focusing: bool) -> bool {
    quiet == NotificationQuiet::Always || (quiet == NotificationQuiet::Focus && focusing)
}
