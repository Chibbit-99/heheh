//! Icons for bookmarked sites, as the original's `siteIcons` with BrowserCore's `needsIcon`,
//! `storeIcon` and `fillMissingIcons`: a page's own icon is kept when a bookmark on its site has
//! none, and a bookmark never visited asks its site for `/favicon.ico` once. Only bookmarked sites
//! are kept, so this keeps no record of browsing, and nothing is kept in a private window.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use base64::Engine;
use cef::*;
use scterra::{
    profile::Data,
    site_icon_validation::{MAX_ICON_BYTES, inspect_site_icon},
};
use url::{Position, Url};

use super::{BrowserWindow, WindowId, flush, pages::SharedProfile, profile_windows, state};

thread_local! {
    /// Sites already asked for `/favicon.ico` since the browser started.
    static TRIED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

/// A web address's host and port, as `new URL(url).host`.
fn host_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let host = &url[Position::BeforeHost..Position::AfterPort];
    (matches!(url.scheme(), "http" | "https") && !host.is_empty()).then(|| host.to_owned())
}

/// The sites with a bookmark that has no icon yet, each with where its `/favicon.ico` would be.
fn wanting(data: &Data) -> BTreeMap<String, String> {
    super::bookmark_actions::library_bookmarks(data)
        .list()
        .into_iter()
        .filter(|bookmark| bookmark.icon.is_none())
        .filter_map(|bookmark| {
            let host = host_of(&bookmark.url)?;
            let address = Url::parse(&bookmark.url).ok()?.join("/favicon.ico").ok()?;
            Some((host, address.into()))
        })
        .collect()
}

/// A page named its icon: kept if a bookmark on its site has none yet.
pub(super) fn page_icon(window: WindowId, page: &str, icon: &str) {
    let Some(state) = state(window) else { return };
    let (profile, mut context) = {
        let state = state.borrow();
        if state.private {
            return;
        }
        (state.profile.clone(), state.context.clone())
    };
    let Some(host) = host_of(page) else { return };
    let wanted = profile
        .lock()
        .is_ok_and(|profile| !profile.is_private() && wanting(&profile.data).contains_key(&host));
    if !wanted {
        return;
    }
    if icon.starts_with("data:image/") {
        // The original keeps an inline icon as it is, up to twice the byte limit in characters.
        if icon.len() <= MAX_ICON_BYTES * 2 {
            store(&profile, &host, icon);
        }
        return;
    }
    if host_of(icon).is_some() {
        fetch(&mut context, profile, host, icon);
    }
}

/// Bookmarks added from elsewhere have never been visited, so each site is asked once.
pub(super) fn fill_missing(window: &BrowserWindow) {
    let (profile, mut context) = {
        let state = window.borrow();
        if state.private {
            return;
        }
        (state.profile.clone(), state.context.clone())
    };
    let hosts = match profile.lock() {
        Ok(profile) if !profile.is_private() => wanting(&profile.data),
        _ => return,
    };
    for (host, address) in hosts {
        if TRIED.with(|tried| tried.borrow_mut().insert(host.clone())) {
            fetch(&mut context, profile.clone(), host, &address);
        }
    }
}

fn fetch(context: &mut RequestContext, profile: SharedProfile, host: String, address: &str) {
    let Some(mut request) = request_create() else {
        return;
    };
    request.set_url(Some(&CefString::from(address)));
    request.set_method(Some(&CefString::from("GET")));
    // Omitting ALLOW_STORED_CREDENTIALS sends and keeps no cookies.
    request.set_flags(sys::cef_urlrequest_flags_t::UR_FLAG_NO_RETRY_ON_5XX.0 as i32);
    let mut client = IconRequest::new(profile, host, Rc::new(RefCell::new(Some(Vec::new()))));
    if let Some(started) = urlrequest_create(Some(&mut request), Some(&mut client), Some(context)) {
        post_delayed_task(
            ThreadId::UI,
            Some(&mut IconTimeout::new(started)),
            ICON_TIMEOUT_MS,
        );
    }
}

/// The original's `ICON_TIMEOUT_MS`.
const ICON_TIMEOUT_MS: i64 = 8_000;

wrap_urlrequest_client! {
    struct IconRequest { profile: SharedProfile, host: String, bytes: Rc<RefCell<Option<Vec<u8>>>> }
    impl UrlrequestClient {
        fn on_download_data(&self, request: Option<&mut Urlrequest>, data: *const u8, length: usize) {
            let mut bytes = self.bytes.borrow_mut();
            let Some(kept) = bytes.as_mut() else { return };
            if data.is_null() || kept.len() + length > MAX_ICON_BYTES {
                // Too large to be an icon: give up on it.
                *bytes = None;
                if let Some(request) = request { request.cancel(); }
                return;
            }
            // SAFETY: CEF passes `length` readable bytes at `data` for the length of this call.
            kept.extend_from_slice(unsafe { std::slice::from_raw_parts(data, length) });
        }
        fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
            let Some(request) = request else { return };
            let ok = request.request_status() == UrlrequestStatus::SUCCESS
                && request.response().is_some_and(|response| (200..300).contains(&response.status()));
            let Some(bytes) = self.bytes.borrow_mut().take().filter(|_| ok) else { return };
            if let Some(icon) = data_url(&bytes) {
                store(&self.profile, &self.host, &icon);
            }
        }
    }
}

wrap_task! {
    struct IconTimeout { request: Urlrequest }
    impl Task {
        fn execute(&self) {
            if self.request.request_status() == UrlrequestStatus::IO_PENDING {
                self.request.cancel();
            }
        }
    }
}

/// An icon's bytes as the address the bookmarks list shows, when they are a picture.
fn data_url(bytes: &[u8]) -> Option<String> {
    let format = inspect_site_icon(bytes)?;
    Some(format!(
        "data:{};base64,{}",
        format.mime_type(),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Keeps the icon for the site and shows it on any bookmarks page open now, in place.
fn store(profile: &SharedProfile, host: &str, icon: &str) {
    let Ok(mut profile) = profile.lock() else {
        return;
    };
    if profile.is_private() {
        return;
    }
    profile.data.library.bookmarks.set_icon(host, icon);
    flush(&mut profile);
    drop(profile);
    let (Ok(host), Ok(icon)) = (serde_json::to_string(host), serde_json::to_string(icon)) else {
        return;
    };
    let script = CefString::from(
        format!(
            "for (const old of document.querySelectorAll('[data-icon-host]')) if (old.dataset.iconHost === {host}) {{ const img = document.createElement('img'); img.src = {icon}; img.alt = ''; img.className = 'size-4 shrink-0 rounded-sm object-contain'; old.replaceWith(img) }}"
        )
        .as_str(),
    );
    for window in profile_windows(profile) {
        let views = window
            .borrow()
            .tabs
            .iter()
            .filter(|tab| tab.saved.url.starts_with("sc://bookmarks"))
            .filter_map(|tab| tab.view.clone())
            .collect::<Vec<_>>();
        for view in views {
            if let Some(frame) = view.browser().and_then(|browser| browser.main_frame())
                && CefString::from(&frame.url())
                    .to_string()
                    .starts_with("sc://bookmarks")
            {
                frame.execute_java_script(Some(&script), None, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_sites_have_icons() {
        assert_eq!(
            host_of("https://www.example.com/a?b").as_deref(),
            Some("www.example.com")
        );
        assert_eq!(
            host_of("http://127.0.0.1:8765/a.html").as_deref(),
            Some("127.0.0.1:8765")
        );
        assert_eq!(host_of("sc://bookmarks/"), None);
        assert_eq!(host_of("file:///tmp/a.html"), None);
    }

    #[test]
    fn keeps_only_pictures() {
        let png = b"\x89PNG\r\n\x1a\n0000";
        assert_eq!(
            data_url(png).as_deref(),
            Some("data:image/png;base64,iVBORw0KGgowMDAw")
        );
        assert_eq!(data_url(b"<svg></svg>"), None);
        assert_eq!(data_url(b"<!doctype html>"), None);
        assert_eq!(data_url(&[]), None);
    }
}
