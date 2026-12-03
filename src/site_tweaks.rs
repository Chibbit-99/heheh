//! Host matching and CSS composition for per-site appearance tweaks.

use serde_json::Value;
use url::Url;

mod settings;
pub use settings::{SiteAppearance, typed_site};

pub const MAX_TWEAKED_SITES: usize = 500;
pub const MAX_HIDDEN_PER_SITE: usize = 100;
pub const MAX_SITE_CSS: usize = 20_000;
const MAX_SELECTOR: usize = 1_000;

// Match ECMAScript's trim and regexp whitespace sets, including BOM but
// excluding U+0085, which Rust's Unicode White_Space includes.
fn js_whitespace(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}'..='\u{000D}'
            | ' '
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

pub fn site_base(host: &str) -> String {
    let lower = host.trim_matches(js_whitespace).to_lowercase();
    let base = lower.strip_prefix("www.").unwrap_or(&lower);
    base.strip_suffix('.').unwrap_or(base).to_owned()
}

pub fn belongs_to_site(host: &str, base: &str) -> bool {
    let lower = host.to_lowercase();
    let clean = lower.strip_prefix('.').unwrap_or(&lower);
    clean == base
        || clean
            .strip_suffix(base)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

pub fn site_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.host_str()
        .filter(|host| !host.is_empty())
        .map(site_base)
}

fn host_letter_or_digit(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

pub fn is_site_host(host: &str) -> bool {
    // All accepted characters are ASCII, so the byte limit also enforces the
    // original JavaScript string length.
    if host.len() > 253 {
        return false;
    }
    if let Some(bracketed) = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        // This validates stored host keys, not actual IP addresses.
        return !bracketed.is_empty()
            && bracketed
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f' | b':'));
    }

    host.split('.').all(|label| {
        label
            .as_bytes()
            .first()
            .copied()
            .is_some_and(host_letter_or_digit)
            && label
                .as_bytes()
                .last()
                .copied()
                .is_some_and(host_letter_or_digit)
            && label
                .bytes()
                .all(|byte| host_letter_or_digit(byte) || byte == b'-')
    })
}

pub fn is_safe_selector(selector: &str) -> bool {
    // No braces, semicolons, or @ directives, escaped or otherwise.
    !selector.is_empty()
        && selector.encode_utf16().take(MAX_SELECTOR + 1).count() <= MAX_SELECTOR
        && selector.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '_' | '-' | '>' | '.' | '#' | ':' | '(' | ')' | '\\')
                || js_whitespace(ch)
        })
}

pub fn is_hidden_elements(value: &Value) -> bool {
    value.as_object().is_some_and(|entries| {
        entries.len() <= MAX_TWEAKED_SITES
            && entries.iter().all(|(host, list)| {
                is_site_host(host)
                    && list.as_array().is_some_and(|list| {
                        list.len() <= MAX_HIDDEN_PER_SITE
                            && list
                                .iter()
                                .all(|v| v.as_str().is_some_and(is_safe_selector))
                    })
            })
    })
}

pub fn is_site_css(value: &Value) -> bool {
    value.as_object().is_some_and(|entries| {
        entries.len() <= MAX_TWEAKED_SITES
            && entries.iter().all(|(host, css)| {
                is_site_host(host)
                    && css.as_str().is_some_and(|css| {
                        css.encode_utf16().take(MAX_SITE_CSS + 1).count() <= MAX_SITE_CSS
                    })
            })
    })
}

/// Combines matching site rules, preserving the caller's entry order because
/// relative order can affect the CSS cascade.
pub fn site_tweak_css(host: &str, hidden: &[(&str, &[&str])], css: &[(&str, &str)]) -> String {
    let base = site_base(host);
    let mut out = String::new();
    for &(site, selectors) in hidden {
        if !belongs_to_site(&base, site) {
            continue;
        }
        for &selector in selectors {
            if is_safe_selector(selector) {
                if !out.is_empty() {
                    out.push_str(",\n");
                }
                out.push_str(selector);
            }
        }
    }
    if !out.is_empty() {
        out.push_str(" { display: none !important; }");
    }
    for &(site, rule) in css {
        if belongs_to_site(&base, site) && !rule.trim_matches(js_whitespace).is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(rule);
        }
    }
    out
}
