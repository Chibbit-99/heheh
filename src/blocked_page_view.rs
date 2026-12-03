//! Passive display labels for an already-blocked page.
//! This module does not decide whether a site is blocked or provide actions.

use url::Url;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockedPageView {
    pub title: &'static str,
    /// HTML-escaped text, not a navigable address.
    pub host_html: String,
    pub heading_html: String,
    pub reason_html: String,
    /// Only the label for a positive wait supplied by the caller.
    pub countdown: Option<String>,
}

/// Build labels from the failed address, heading and reason already available
/// to the caller. No clock, blocker state or browser is consulted.
pub fn blocked_page_view(
    address: &str,
    heading: Option<&str>,
    reason: &str,
    wait_seconds: Option<u32>,
) -> BlockedPageView {
    let parsed = Url::parse(address);
    let host = parsed
        .as_ref()
        .map_or(address, |url| url.host_str().unwrap_or_default());
    BlockedPageView {
        title: "Site blocked",
        host_html: escape_text(host),
        heading_html: escape_text(heading.unwrap_or_default()),
        reason_html: escape_text(reason),
        countdown: wait_seconds
            .filter(|&seconds| seconds > 0)
            .map(|seconds| format!("Wait {seconds} s…")),
    }
}

fn escape_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}
