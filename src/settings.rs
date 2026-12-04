//! Portable helpers from the original shared browser settings. These do not
//! alter the persisted profile or apply preferences to a live browser.

pub const ZOOM_CHOICES: [u16; 11] = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];
pub const MAX_STARTUP_PAGES: usize = 20;
pub const PERFORMANCE_SLEEP_MINUTES: u16 = 5;

/// Validate the `siteAutoplay` field of a settings patch as a whole. Invalid
/// fields are discarded rather than partially applying a site's exceptions.
/// This helper does not apply settings to a profile or running browser.
pub fn sanitize_site_autoplay(
    value: &serde_json::Value,
) -> Option<std::collections::BTreeMap<String, crate::privacy::site_content::SiteAutoplay>> {
    use crate::privacy::site_content::{SiteAutoplay, valid_site_choices};

    if !value.is_object() {
        return None;
    }
    let rules: std::collections::BTreeMap<String, SiteAutoplay> =
        serde_json::from_value(value.clone()).ok()?;
    valid_site_choices(&rules).then_some(rules)
}

/// An HTTP(S) URL within the original UTF-16 input limit, with no JS whitespace.
pub fn is_web_address(address: &str) -> bool {
    let js_space = |c: char| matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}');
    if address.encode_utf16().count() > 2048 || address.chars().any(js_space) {
        return false;
    }
    let Some((scheme, rest)) = address.split_once("://") else {
        return false;
    };
    if rest.is_empty()
        || !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
    {
        return false;
    }
    url::Url::parse(address).is_ok()
}

/// Performance mode only shortens the configured sleep delay; zero means never
/// when the mode is off.
pub fn sleep_minutes(performance_mode: bool, sleep_after_minutes: u16) -> u16 {
    if !performance_mode {
        sleep_after_minutes
    } else if sleep_after_minutes == 0 {
        PERFORMANCE_SLEEP_MINUTES
    } else {
        sleep_after_minutes.min(PERFORMANCE_SLEEP_MINUTES)
    }
}

pub const REPLY_STYLES: [(&str, &str, &str, &str); 4] = [
    ("normal", "Normal", "As it sees fit", ""),
    (
        "concise",
        "Concise",
        "Short and to the point",
        "Keep replies short: lead with the answer, skip preamble and recaps, and use a few bullets at most unless asked for more.",
    ),
    (
        "explanatory",
        "Explanatory",
        "Teaches the why",
        "Explain as a patient teacher would: say why as well as what, define terms the first time they appear, and add a short example where it helps.",
    ),
    (
        "steps",
        "Step by step",
        "Numbered steps",
        "Where the answer is something to do, give it as numbered steps, one action each, and say what the person should see after the steps that change something.",
    ),
];

pub fn reply_style_prompt(style: &str) -> String {
    REPLY_STYLES
        .iter()
        .find(|entry| entry.0 == style)
        .map(|entry| entry.3)
        .filter(|prompt| !prompt.is_empty())
        .map_or_else(String::new, |prompt| format!("\n\nReply style: {prompt}"))
}

pub const SIDEBAR_COLORS: [(&str, &str); 8] = [
    ("default", "Default"),
    ("#c9a27a", "Sand"),
    ("#e0828f", "Rose"),
    ("#e3a052", "Amber"),
    ("#6fae7f", "Sage"),
    ("#4f9fbf", "Ocean"),
    ("#7d86d9", "Iris"),
    ("#7d8794", "Slate"),
];

/// Caller must validate the color before using the result as CSS.
pub fn sidebar_background(color: &str) -> Option<String> {
    (color != "default").then(|| format!("color-mix(in oklab, {color} 18%, var(--color-bg))"))
}
