use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

pub const MAX_SIDEBAR_SITES: usize = 12;
pub const MAX_SIDEBAR_URL_LENGTH: usize = 2_048;
pub const MAX_SIDEBAR_TITLE_LENGTH: usize = 200;

/// A site saved in the sidebar.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SidebarSite {
    pub url: String,
    pub title: String,
}

impl SidebarSite {
    pub fn is_valid(&self) -> bool {
        valid_site(&self.url, &self.title)
    }
}

/// The open sidebar panel's state as consumed by its header.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarSiteState {
    pub url: String,
    /// The saved address, kept even if the panel navigates elsewhere.
    pub home: String,
    pub title: String,
    pub can_go_back: bool,
    pub loading: bool,
}

fn valid_site(url: &str, title: &str) -> bool {
    url.encode_utf16().take(MAX_SIDEBAR_URL_LENGTH + 1).count() <= MAX_SIDEBAR_URL_LENGTH
        && title
            .encode_utf16()
            .take(MAX_SIDEBAR_TITLE_LENGTH + 1)
            .count()
            <= MAX_SIDEBAR_TITLE_LENGTH
        && (url
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
            || url
                .get(..8)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://")))
        && Url::parse(url).is_ok()
}

/// Validate untrusted stored or user-supplied settings without opening any sites.
pub fn is_sidebar_sites(value: &Value) -> bool {
    value.as_array().is_some_and(|sites| {
        sites.len() <= MAX_SIDEBAR_SITES
            && sites.iter().all(|site| {
                let Some(url) = site.get("url").and_then(Value::as_str) else {
                    return false;
                };
                let Some(title) = site.get("title").and_then(Value::as_str) else {
                    return false;
                };
                valid_site(url, title)
            })
    })
}

/// Sidebar pages stay on the web; embedded assistant previews must never gain
/// a host through a panel, even if the preview protocol is registered later.
pub fn allows_navigation(address: &str, main_frame: bool) -> bool {
    Url::parse(address).is_ok_and(|url| {
        if main_frame {
            matches!(url.scheme(), "http" | "https")
        } else {
            !matches!(url.scheme(), "sc" | "sc-preview")
        }
    })
}

#[derive(Clone, Copy)]
pub enum HiddenFor {
    Resizing,
    Fullscreen,
}

/// Reasons are independent: ending a resize must not reveal a fullscreen panel.
#[derive(Clone, Copy, Default)]
pub struct HiddenReasons(u8);
impl HiddenReasons {
    pub fn set(&mut self, reason: HiddenFor, hidden: bool) {
        let bit = match reason {
            HiddenFor::Resizing => 1,
            HiddenFor::Fullscreen => 2,
        };
        if hidden {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }
    pub fn is_hidden(self) -> bool {
        self.0 != 0
    }
}

#[cfg(test)]
mod panel_policy_tests {
    use super::*;
    #[test]
    fn panel_main_frames_stay_web_only_and_subframes_cannot_embed_privileged_schemes() {
        for address in ["https://example.test/", "http://localhost:80/"] {
            assert!(allows_navigation(address, true));
        }
        for address in [
            "sc://settings/",
            "SC-PREVIEW://id/file.html",
            "file:///etc/passwd",
            "about:blank",
            "javascript:alert(1)",
        ] {
            assert!(!allows_navigation(address, true));
        }
        for address in ["sc://settings/", "SC-PREVIEW://id/file.html"] {
            assert!(!allows_navigation(address, false));
        }
        for address in ["about:blank", "data:text/html,hello", "https://embed.test/"] {
            assert!(allows_navigation(address, false));
        }
    }
    #[test]
    fn ending_one_hidden_reason_does_not_cancel_another() {
        let mut reasons = HiddenReasons::default();
        assert!(!reasons.is_hidden());
        reasons.set(HiddenFor::Resizing, true);
        reasons.set(HiddenFor::Fullscreen, true);
        reasons.set(HiddenFor::Resizing, false);
        assert!(reasons.is_hidden());
        reasons.set(HiddenFor::Fullscreen, false);
        assert!(!reasons.is_hidden());
    }
}
