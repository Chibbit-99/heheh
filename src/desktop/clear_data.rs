use scterra::{
    clear_data::{ClearKind, ClearRange, clear_since},
    library::clear_history_since,
    profile::now_ms,
};

use super::{BrowserWindow, TabId, flush, load_tab, pages, refresh_profile_chrome};
use cef::{ImplCookieManager, ImplRequestContext};
use url::Url;

/// Ctrl Shift Delete opens Clear browsing data in Settings, as the original.
pub const PAGE: &str = scterra::internal_pages::settings::CLEAR_DATA;
/// Back there after clearing, saying so.
const CLEARED: &str = "sc://settings/?cleared=1#privacy/clear-data";

pub fn apply(window: &BrowserWindow, tab: TabId, route: &Url) {
    let Some(range) = ClearRange::parse(&pages::parameter(route, "range")) else {
        return;
    };
    let now = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    let since = u64::try_from(clear_since(range, now)).unwrap_or_default();
    let selected = |kind: ClearKind| {
        route
            .query_pairs()
            .any(|(name, value)| name == kind.id() && value == "1")
    };
    let (profile, context) = {
        let window = window.borrow();
        (window.profile.clone(), window.context.clone())
    };

    if let Ok(mut profile) = profile.lock() {
        if selected(ClearKind::History) {
            clear_history_since(&mut profile.data.history, since);
        }
        if selected(ClearKind::Downloads) {
            profile
                .data
                .downloads
                .retain(|item| item.status.active() || item.changed_ms < since);
        }
        profile.changed();
        flush(&mut profile);
    }
    if selected(ClearKind::Cookies)
        && let Some(cookies) = context.cookie_manager(None)
    {
        cookies.delete_cookies(None, None, None);
    }
    if selected(ClearKind::Cache) {
        context.clear_http_cache(None);
    }
    refresh_profile_chrome(&profile);
    load_tab(window, tab, CLEARED);
}
