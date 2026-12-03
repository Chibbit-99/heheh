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
