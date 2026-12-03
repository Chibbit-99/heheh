use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use url::{Position, Url};

use super::{BlockerConfig, SiteContentBlock, SiteContentRules, https_upgrade, site_blocks};

const MAX_REMEMBERED: usize = 200;
const CLEAN_AGAIN_MS: u64 = 30_000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protection {
    #[default]
    Off,
    Standard,
    Strict,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacySettings {
    pub https_only: bool,
    pub tracking_protection: Protection,
    pub off_hosts: BTreeSet<String>,
    pub site_content: SiteContentRules,
    pub blocker: BlockerConfig,
}

pub fn site_authority(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url[Position::BeforeHost..Position::AfterPort].to_owned())
}

#[derive(Debug, Default)]
pub struct PrivacyState {
    http_allowed: BTreeSet<String>,
    upgraded: BTreeMap<String, String>,
    cleaned: BTreeMap<String, u64>,
}

impl PrivacyState {
    pub fn allow_http(&mut self, address: &str) {
        if let Some(authority) = site_authority(address) {
            self.http_allowed.insert(authority);
        }
    }

    pub fn upgraded_from(&self, upgraded: &str) -> Option<&str> {
        self.upgraded.get(upgraded).map(String::as_str)
    }

    pub fn navigation_redirect(
        &mut self,
        settings: &PrivacySettings,
        clean_links: bool,
        address: &str,
        method: &str,
        now_ms: u64,
        clean_address: impl FnOnce(&str) -> String,
    ) -> Option<String> {
        let authority = site_authority(address)?;
        if method != "GET" {
            return None;
        }
        if clean_links && !settings.off_hosts.contains(&authority) {
            let clean = clean_address(address);
            if clean != address
                && self
                    .cleaned
                    .get(address)
                    .is_none_or(|at| now_ms.saturating_sub(*at) >= CLEAN_AGAIN_MS)
            {
                if self.cleaned.len() >= MAX_REMEMBERED {
                    self.cleaned.clear();
                }
                self.cleaned.insert(address.into(), now_ms);
                return Some(clean);
            }
        }
        if !settings.https_only || self.http_allowed.contains(&authority) {
            return None;
        }
        let upgraded = https_upgrade(address)?;
        if self.upgraded.len() >= MAX_REMEMBERED {
            self.upgraded.clear();
        }
        self.upgraded.insert(upgraded.clone(), address.into());
        Some(upgraded)
    }

    pub fn blocks_image(settings: &PrivacySettings, page_url: &str) -> bool {
        site_blocks(&settings.site_content, page_url, SiteContentBlock::Images)
    }

    pub fn blocks_tracking(
        settings: &PrivacySettings,
        page: &str,
        resource: &str,
        matches_filter: impl FnOnce(&str, &str) -> bool,
    ) -> bool {
        settings.tracking_protection != Protection::Off
            && site_authority(page)
                .is_some_and(|authority| !settings.off_hosts.contains(&authority))
            && Url::parse(resource)
                .is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "ws" | "wss"))
            && matches_filter(resource, page)
    }
}
