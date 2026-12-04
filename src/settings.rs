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

fn is_js_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{0085}')
}

fn valid_keyword_settings(value: &serde_json::Value) -> bool {
    use crate::navigation::{MAX_SEARCH_KEYWORDS, is_keyword_word};
    let Some(items) = value.as_array() else {
        return false;
    };
    if items.len() > MAX_SEARCH_KEYWORDS {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    items.iter().all(|item| {
        let Some(entry) = item.as_object() else {
            return false;
        };
        let (Some(word), Some(name), Some(template)) = (
            entry.get("keyword").and_then(serde_json::Value::as_str),
            entry.get("name").and_then(serde_json::Value::as_str),
            entry.get("template").and_then(serde_json::Value::as_str),
        ) else {
            return false;
        };
        // The original accepts case-insensitive schemes and validates a template
        // as text, not as a parsed URL.
        let prefix_len = if template
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
        {
            Some(8)
        } else if template
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        {
            Some(7)
        } else {
            None
        };
        is_keyword_word(word)
            && seen.insert(word.to_ascii_lowercase())
            && !name.trim_matches(is_js_space).is_empty()
            && name.encode_utf16().count() <= 60
            && template.encode_utf16().count() <= 2048
            && template.contains("%s")
            && prefix_len.is_some_and(|len| {
                !template[len..].is_empty() && !template[len..].chars().any(is_js_space)
            })
    })
}

/// Validate the original new-tab patch shape without filling missing fields.
/// This is separate from typed deserialization: JavaScript accepts integral
/// JSON floats and, because Object.entries([]) is empty, an empty array.
fn valid_new_tab_settings(value: &serde_json::Value) -> bool {
    use serde_json::Value;
    use std::collections::HashSet;

    if let Some(array) = value.as_array() {
        return array.is_empty();
    }
    let Some(fields) = value.as_object() else {
        return false;
    };
    let choice = |value: &Value, options: &[&str]| {
        value.as_str().is_some_and(|text| options.contains(&text))
    };
    let integer = |value: &Value, max: f64| {
        value
            .as_f64()
            .is_some_and(|n| n.is_finite() && n.fract() == 0.0 && n >= 0.0 && n <= max)
    };
    let text = |value: &Value, max: usize| {
        value
            .as_str()
            .is_some_and(|s| s.encode_utf16().count() <= max)
    };
    fields.iter().all(|(key, field)| match key.as_str() {
        "widgets" => field.as_array().is_some_and(|widgets| {
            let mut ids = HashSet::new();
            widgets.iter().all(|widget| {
                let Some(id) = widget.get("id").and_then(Value::as_str) else {
                    return false;
                };
                [
                    "greeting",
                    "clock",
                    "search",
                    "ai",
                    "shortcuts",
                    "bookmarks",
                    "notes",
                    "calendar",
                    "downloads",
                    "reading",
                    "watching",
                    "briefs",
                    "focus",
                    "privacy",
                ]
                .contains(&id)
                    && ids.insert(id)
                    && widget
                        .get("size")
                        .is_some_and(|size| choice(size, &["full", "half"]))
                    && widget
                        .get("when")
                        .is_none_or(|when| choice(when, &["always", "morning", "day", "evening"]))
            })
        }),
        "background" => choice(field, &["none", "color", "image"]),
        "color" => field.as_str().is_some_and(|s| {
            s.len() == 7
                && s.starts_with('#')
                && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }),
        "imageVersion" => integer(field, 9_007_199_254_740_991.0),
        "dim" => integer(field, 80.0),
        "blur" => integer(field, 24.0),
        "clock24" | "clockSeconds" | "topSites" => field.is_boolean(),
        "name" => text(field, 40),
        "align" => choice(field, &["center", "top"]),
        "width" => choice(field, &["narrow", "wide"]),
        "links" => field.as_array().is_some_and(|links| {
            links.len() <= 12
                && links.iter().all(|link| {
                    let Some(title) = link.get("title") else {
                        return false;
                    };
                    let Some(url) = link.get("url").and_then(Value::as_str) else {
                        return false;
                    };
                    text(title, 80)
                        && url.encode_utf16().count() <= 2048
                        && (url
                            .get(..7)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
                            || url
                                .get(..8)
                                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://")))
                })
        }),
        "hiddenSites" => field
            .as_array()
            .is_some_and(|sites| sites.len() <= 100 && sites.iter().all(|site| text(site, 2048))),
        "notes" => text(field, 8000),
        _ => false,
    })
}

fn valid_blocker_settings(value: &serde_json::Value) -> bool {
    use serde_json::Value;

    fn time_text(value: &Value) -> Option<&str> {
        // RegExp.test coerces a one-element array to its element's string in JS.
        match value {
            Value::String(text) => Some(text),
            Value::Array(items) if items.len() == 1 => time_text(&items[0]),
            _ => None,
        }
    }
    fn short_list(value: Option<&Value>, max_count: usize, max_length: usize) -> bool {
        value.and_then(Value::as_array).is_some_and(|items| {
            items.len() <= max_count
                && items.iter().all(|item| {
                    item.as_str().is_some_and(|s| {
                        let length = s.encode_utf16().count();
                        length > 0 && length <= max_length
                    })
                })
        })
    }
    let Some(config) = value.as_object() else {
        return false;
    };
    config.get("enabled").is_some_and(Value::is_boolean)
        && config
            .get("rules")
            .and_then(Value::as_array)
            .is_some_and(|rules| {
                rules.len() <= 500
                    && rules.iter().all(|rule| {
                        let text_within = |key, limit| {
                            rule.get(key)
                                .and_then(Value::as_str)
                                .is_some_and(|s| s.encode_utf16().count() <= limit)
                        };
                        text_within("id", 64)
                            && text_within("domain", 253)
                            && rule
                                .get("when")
                                .and_then(Value::as_str)
                                .is_some_and(|when| ["always", "schedule", "focus"].contains(&when))
                            && rule
                                .get("days")
                                .and_then(Value::as_array)
                                .is_some_and(|days| {
                                    days.iter().all(|day| {
                                        day.as_f64().is_some_and(|n| {
                                            (0.0..=6.0).contains(&n) && n.fract() == 0.0
                                        })
                                    })
                                })
                            && ["start", "end"].iter().all(|key| {
                                rule.get(*key)
                                    .and_then(time_text)
                                    .and_then(crate::privacy::blocker::minutes)
                                    .is_some()
                            })
                    })
            })
        && short_list(config.get("messages"), 100, 500)
        && short_list(config.get("categories"), 50, 80)
        && config
            .get("categoryMode")
            .and_then(Value::as_str)
            .is_some_and(|mode| ["off", "always", "focus"].contains(&mode))
        && short_list(config.get("allowlist"), 1000, 253)
}

/// Retain validated browser fields from a JSON settings patch. This is a
/// deliberately incomplete subset of the original settings schema; it is not
/// a migration or a replacement for the browser's persisted Settings type.
/// Nested fields are accepted or rejected as a whole, never partially applied.
pub fn sanitize_ported_settings_patch(input: &serde_json::Value) -> serde_json::Value {
    use crate::{
        download_rules::is_download_rules,
        page_tools::reader::ReaderStyle,
        privacy::site_content::{
            SiteContentRules, SiteDark, valid_site_choices, valid_site_content,
        },
        sidebar_sites::is_sidebar_sites,
        site_tweaks::{is_hidden_elements, is_site_css, is_site_host},
        tab_tools::{
            schedule::{MAX_ROUTINES, is_routine_input},
            shortcuts::{ShortcutOverrides, valid_overrides},
        },
    };
    use serde_json::{Map, Value};
    use std::collections::BTreeMap;

    let mut clean = Map::new();
    let Some(input) = input.as_object() else {
        return Value::Object(clean);
    };
    let one_of = |v: &Value, choices: &[&str]| v.as_str().is_some_and(|s| choices.contains(&s));
    let integer_in = |v: &Value, min: f64, max: f64| {
        v.as_f64()
            .is_some_and(|n| n.is_finite() && n.fract() == 0.0 && n >= min && n <= max)
    };
    let hosts = |v: &Value, max: usize| {
        v.as_array().is_some_and(|items| {
            items.len() <= max
                && items
                    .iter()
                    .all(|item| item.as_str().is_some_and(is_site_host))
        })
    };
    for (key, value) in input {
        let valid = match key.as_str() {
            "searchSuggestions"
            | "verticalTabsCollapsed"
            | "sidebarAutoHide"
            | "toolbarAutoHide"
            | "addressAutofill"
            | "addressCalculator"
            | "homeButton"
            | "globalPrivacyControl"
            | "blockAutoplay"
            | "protectedContent"
            | "littleWindow"
            | "undoCloseToast"
            | "fullAddresses"
            | "jsonViewer"
            | "tabPreviews"
            | "middleClickScroll"
            | "mouseGestures"
            | "performanceMode"
            | "askWhereToSave"
            | "saveChats"
            | "httpsOnly"
            | "cleanLinks"
            | "linkPreview"
            | "rejectCookieBanners"
            | "accentTint"
            | "tabSleepButton"
            | "tabTree"
            | "sidebarTimer"
            | "mediaControls"
            | "autoPictureInPicture"
            | "splitPairs"
            | "spellCheck"
            | "aiMemory"
            | "assistantStatusLine"
            | "memorySuggestions"
            | "assistantHistory"
            | "voiceInput"
            | "agentPlanFirst"
            | "passwordOfferSave"
            | "passwordOfferLocked"
            | "passwordSuggest"
            | "passwordAutoFill"
            | "keepSignIns"
            | "memorySaver"
            | "focusMode"
            | "syncHistory"
            | "crashReports"
            | "usageStats"
            | "profilesButton"
            | "autoUpdate"
            | "updateOnQuit" => value.is_boolean(),
            "searchEngine" => one_of(
                value,
                &[
                    "google",
                    "duckduckgo",
                    "bing",
                    "brave",
                    "startpage",
                    "ecosia",
                ],
            ),
            "searchKeywords" => valid_keyword_settings(value),
            "suggestionSources" => value.as_array().is_some_and(|items| {
                items
                    .iter()
                    .all(|item| one_of(item, &["tabs", "bookmarks", "history", "assistant"]))
            }),
            "hiddenToolbarItems" => value.as_array().is_some_and(|items| {
                items
                    .iter()
                    .all(|item| one_of(item, &["assistant", "reader", "bookmark", "protection"]))
            }),
            "toolbarOrder" => value.as_array().is_some_and(|items| {
                let mut seen = std::collections::HashSet::new();
                items.iter().all(|item| {
                    item.as_str().is_some_and(|slot| {
                        [
                            "back",
                            "forward",
                            "reload",
                            "home",
                            "vpn",
                            "omnibox",
                            "split",
                            "downloads",
                            "passwords",
                            "extensions",
                        ]
                        .contains(&slot)
                            && seen.insert(slot)
                    })
                })
            }),
            "accent" => one_of(value, &["teal", "ember", "ocean", "forest", "iris", "rose"]),
            "theme" => one_of(value, &["system", "light", "dark"]),
            "tabLayout" | "bookmarksLayout" => one_of(value, &["horizontal", "vertical"]),
            "bookmarksBar" => one_of(value, &["always", "new-tab", "bookmarks-page"]),
            "startup" => one_of(value, &["restore", "new-tab", "pages"]),
            "tabCycleOrder" => one_of(value, &["strip", "recent"]),
            "notificationQuiet" => one_of(value, &["never", "focus", "always"]),
            "trackingProtection" => one_of(value, &["off", "standard", "strict"]),
            "quietNotificationRequests" => one_of(value, &["auto", "always", "never"]),
            "translateTo" => value.as_str().is_some_and(|language| {
                crate::assistant::shared::TRANSLATE_LANGUAGES
                    .iter()
                    .any(|(name, _)| *name == language)
            }),
            "translateEngine" => one_of(value, &["google", "ai"]),
            "extensionDisplay" => one_of(value, &["panel", "window"]),
            "extensionSidePanels" => one_of(value, &["beside", "popover"]),
            "replyStyle" => value
                .as_str()
                .is_some_and(|s| REPLY_STYLES.iter().any(|style| style.0 == s)),
            "sidebarColor" => value.as_str().is_some_and(|s| {
                s == "default"
                    || (s.len() == 7
                        && s.starts_with('#')
                        && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
            }),
            "homePage" => value
                .as_str()
                .is_some_and(|s| s.is_empty() || is_web_address(s)),
            "startupPages" => value.as_array().is_some_and(|pages| {
                pages.len() <= MAX_STARTUP_PAGES
                    && pages
                        .iter()
                        .all(|page| page.as_str().is_some_and(is_web_address))
            }),
            "defaultZoom" => value
                .as_f64()
                .is_some_and(|n| ZOOM_CHOICES.iter().any(|choice| f64::from(*choice) == n)),
            "fontSize" => integer_in(value, 9.0, 32.0),
            "minimumFontSize" => integer_in(value, 0.0, 24.0),
            "sleepAfterMinutes" => integer_in(value, 0.0, 1440.0),
            "assistantWidth"
            | "extensionPanelWidth"
            | "reportWidth"
            | "sidebarWidth"
            | "devToolsWidth"
            | "sidebarSiteWidth" => integer_in(value, 160.0, 2000.0),
            "focusUntil" | "focusBreakUntil" => integer_in(value, 0.0, 9_007_199_254_740_991.0),
            "studyRound" => integer_in(value, 0.0, 12.0),
            "studyRounds" => integer_in(value, 1.0, 12.0),
            "archiveAfterDays" => value
                .as_f64()
                .is_some_and(|n| [0.0, 1.0, 3.0, 7.0, 14.0, 30.0].contains(&n)),
            "passwordLockMinutes" => value
                .as_f64()
                .is_some_and(|n| [0.0, 5.0, 15.0, 60.0].contains(&n)),
            "popupsAllowed" | "mutedSites" | "awakeSites" => hosts(value, 500),
            "forgetOnClose" | "forgetOnTabsClose" => hosts(value, 200),
            "collapsedTabGroups" => value.as_array().is_some_and(|items| {
                items.len() <= 200
                    && items.iter().all(|item| {
                        item.as_str()
                            .is_some_and(|s| s.encode_utf16().count() <= 60)
                    })
            }),
            "tabGroupColours" => value.as_object().is_some_and(|groups| {
                groups.len() <= 200
                    && groups.iter().all(|(name, colour)| {
                        let length = name.encode_utf16().count();
                        (1..=60).contains(&length)
                            && one_of(
                                colour,
                                &["blue", "green", "yellow", "red", "purple", "grey"],
                            )
                    })
            }),
            "spellLanguage" => value.as_str().is_some_and(|s| {
                s.is_empty()
                    || ((2..=16).contains(&s.len())
                        && s.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-'))
            }),
            "siteWorkspaces" => value.as_object().is_some_and(|sites| {
                sites.len() <= 500
                    && sites.iter().all(|(site, id)| {
                        site.encode_utf16().count() <= 255
                            && id.as_str().is_some_and(|id| {
                                (1..=64).contains(&id.len())
                                    && id.bytes().all(|c| {
                                        c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
                                    })
                            })
                    })
            }),
            "routines" => value.as_array().is_some_and(|items| {
                items.len() <= MAX_ROUTINES && items.iter().all(is_routine_input)
            }),
            "sidebarSites" => is_sidebar_sites(value),
            "downloadRules" => is_download_rules(value),
            "hiddenElements" => is_hidden_elements(value),
            "siteCss" => is_site_css(value),
            "readerStyle" => {
                value.is_object() && serde_json::from_value::<ReaderStyle>(value.clone()).is_ok()
            }
            "newTab" => valid_new_tab_settings(value),
            "blocker" => valid_blocker_settings(value),
            // The reference uses JavaScript's `in`, which includes inherited
            // Object.prototype keys. This helper validates but does not apply DNS.
            "secureDns" => one_of(
                value,
                &[
                    "default",
                    "cloudflare",
                    "quad9",
                    "google",
                    "constructor",
                    "__defineGetter__",
                    "__defineSetter__",
                    "hasOwnProperty",
                    "__lookupGetter__",
                    "__lookupSetter__",
                    "isPrototypeOf",
                    "propertyIsEnumerable",
                    "toString",
                    "valueOf",
                    "__proto__",
                    "toLocaleString",
                ],
            ),
            "siteAutoplay" => sanitize_site_autoplay(value).is_some(),
            "siteContent" => {
                value.is_object()
                    && serde_json::from_value::<SiteContentRules>(value.clone())
                        .is_ok_and(|rules| valid_site_content(&rules))
            }
            "siteDark" => {
                value.is_object()
                    && serde_json::from_value::<BTreeMap<String, SiteDark>>(value.clone())
                        .is_ok_and(|rules| valid_site_choices(&rules))
            }
            "shortcuts" => {
                value.is_object()
                    && serde_json::from_value::<ShortcutOverrides>(value.clone())
                        .is_ok_and(|overrides| valid_overrides(&overrides))
            }
            "downloadDir" | "notesFolder" => value
                .as_str()
                .is_some_and(|s| s.encode_utf16().count() <= 4096),
            _ => false,
        };
        if valid {
            clean.insert(key.clone(), value.clone());
        }
    }
    Value::Object(clean)
}
