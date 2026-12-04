//! sc://settings, as the original's `SettingsPage` with its `settingsParts`: a search and Changed
//! only over the pages of Settings, each page in titled sections of rows, a changed row with its
//! own Reset, and a page with changes with "Reset this page to defaults".
//!
//! Every page is drawn at once; internal.js shows the one named in the address (`#privacy`), and
//! while searching or listing changes it shows the matching rows from all of them, as the original
//! did. Changes go to `sc://settings/change` as `set=<key>&value=<value>`, `reset=<key>` or
//! `reset-group=<page>`, which [`set`] and [`reset`] carry out.
//!
//! Only the settings the Rust browser acts on are listed. Pages with none yet say so.

use std::fmt::Write;

use crate::{
    clear_data::{CLEAR_KINDS, CLEAR_RANGES, ClearKind},
    native_theme::Theme,
    navigation::SEARCH_ENGINES,
    profile::Settings,
    settings::{MAX_STARTUP_PAGES, is_web_address},
    site_font::{SiteFont, site_font_of, with_site_font},
    site_tweaks::MAX_SITE_CSS,
    tab_tools::shortcuts::FIXED_SHORTCUTS,
    web_ui::{
        Size, Variant, button_class, confirm_button_as, escape, icon, icon_button_class,
        input_class, select_class, switch,
    },
};

use super::SETTINGS_GROUPS;

pub const PAGE: &str = "sc://settings/";
pub const CHANGE: &str = "sc://settings/change";
/// Where Clear browsing data sits, as the original's `#privacy/clear-data`.
pub const CLEAR_DATA: &str = "sc://settings/#privacy/clear-data";

/// How a setting is changed: a switch, a list to pick from, or an address typed in.
#[derive(Clone, Copy, Debug)]
pub enum Control {
    Switch,
    Select(&'static [(&'static str, &'static str)]),
    Address { placeholder: &'static str },
}

/// One setting's row: where it sits, what it says, and how it's changed.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub key: &'static str,
    pub group: &'static str,
    pub section: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub keywords: &'static str,
    pub control: Control,
}

const THEMES: &[(&str, &str)] = &[
    ("system", "Match system"),
    ("light", "Light"),
    ("dark", "Dark"),
];
const TAB_LAYOUTS: &[(&str, &str)] = &[
    ("horizontal", "Across the top"),
    ("vertical", "Down the side"),
];
const STARTUP: &[(&str, &str)] = &[
    ("restore", "Reopen previous tabs"),
    ("new-tab", "Open a new tab"),
    ("pages", "Open these pages"),
];
const ENGINES: &[(&str, &str)] = &[
    ("Google", "Google"),
    ("DuckDuckGo", "DuckDuckGo"),
    ("Bing", "Bing"),
    ("Brave", "Brave"),
    ("Wikipedia", "Wikipedia"),
];

/// The settings the Rust browser has, in the original's words, page by page in its order.
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "hold-notifications",
        group: "privacy",
        section: "Notifications",
        label: "Do not disturb",
        hint: "Hold permitted sites’ notifications in the Notifications menu instead of displaying them.",
        keywords: "notifications quiet do not disturb",
        control: Control::Switch,
    },
    Setting {
        key: "startup",
        group: "browsing",
        section: "Startup",
        label: "When scTerra starts",
        hint: "",
        keywords: "restore session open",
        control: Control::Select(STARTUP),
    },
    Setting {
        key: "home-page",
        group: "browsing",
        section: "Startup",
        label: "Home page",
        hint: "Where Home and Alt Home go. Leave it empty for the new tab page.",
        keywords: "home button start",
        control: Control::Address {
            placeholder: "New tab page",
        },
    },
    Setting {
        key: "theme",
        group: "appearance",
        section: "Colours",
        label: "Theme",
        hint: "",
        keywords: "colour scheme dark light mode night",
        control: Control::Select(THEMES),
    },
    Setting {
        key: "tab-layout",
        group: "tabs",
        section: "Layout",
        label: "Tab layout",
        hint: "",
        keywords: "vertical horizontal side",
        control: Control::Select(TAB_LAYOUTS),
    },
    Setting {
        key: "tab-cycle-order",
        group: "tabs",
        section: "Switching tabs",
        label: "Ctrl Tab goes through tabs",
        hint: "",
        keywords: "recent order keyboard switch",
        control: Control::Select(&[
            ("strip", "In order"),
            ("recent", "Most recently used first"),
        ]),
    },
    Setting {
        key: "bookmarks-bar",
        group: "tabs",
        section: "Bookmarks",
        label: "Show bookmarks",
        hint: "",
        keywords: "bar favourites favorites",
        control: Control::Switch,
    },
    Setting {
        key: "search-engine",
        group: "search",
        section: "Search engine",
        label: "Search with",
        hint: "",
        keywords: "search engine default google duckduckgo bing",
        control: Control::Select(ENGINES),
    },
    Setting {
        key: "address-autofill",
        group: "search",
        section: "Address bar",
        label: "Complete addresses as you type",
        hint: "Fills in the rest of a site you've bookmarked, visited or have open. Backspace or Delete takes it away.",
        keywords: "autofill autocomplete inline complete omnibox",
        control: Control::Switch,
    },
    Setting {
        key: "https-only",
        group: "privacy",
        section: "Protection",
        label: "HTTPS-only mode",
        hint: "Moves sites to secure connections, and asks before using an insecure one.",
        keywords: "secure ssl",
        control: Control::Switch,
    },
    Setting {
        key: "clean-links",
        group: "privacy",
        section: "Protection",
        label: "Clean links",
        hint: "Takes tracking tags like utm_source and fbclid off addresses as pages open.",
        keywords: "utm fbclid gclid tracking parameters query strip",
        control: Control::Switch,
    },
    Setting {
        key: "privacy-signal",
        group: "privacy",
        section: "Protection",
        label: "Global Privacy Control",
        hint: "Tells every site you don’t want your data sold or shared. Some places, such as California, make sites honour it.",
        keywords: "gpc do not track dnt sell share",
        control: Control::Switch,
    },
    Setting {
        key: "crash-reports",
        group: "privacy",
        section: "Reports",
        label: "Share crash reports",
        hint: "Off by default. Shares scrubbed crash details only when enabled; the local log stays on this device otherwise.",
        keywords: "crash telemetry diagnostics consent",
        control: Control::Switch,
    },
    Setting {
        key: "usage-stats",
        group: "privacy",
        section: "Reports",
        label: "Share daily usage statistics",
        hint: "Off by default. Sends at most one usage report per UTC day, without browsing history.",
        keywords: "usage telemetry statistics consent",
        control: Control::Switch,
    },
];

pub fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|setting| setting.key == key)
}

const fn on_off(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

/// A setting's value as its control names it.
pub fn value(settings: &Settings, key: &str) -> Option<String> {
    Some(match key {
        "startup" => (if settings.restore_session {
            "restore"
        } else if settings.open_startup_pages {
            "pages"
        } else {
            "new-tab"
        })
        .into(),
        "home-page" => settings.home_page.clone(),
        "theme" => match settings.theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
        .into(),
        "tab-layout" => (if settings.vertical_tabs {
            "vertical"
        } else {
            "horizontal"
        })
        .into(),
        "tab-cycle-order" => if settings.recent_tab_order {
            "recent"
        } else {
            "strip"
        }
        .into(),
        "bookmarks-bar" => on_off(settings.bookmarks_bar).into(),
        "search-engine" => SEARCH_ENGINES
            .iter()
            .find(|(_, template)| *template == settings.search_template)
            .map_or_else(String::new, |(name, _)| (*name).to_owned()),
        "address-autofill" => on_off(settings.address_autofill).into(),
        "https-only" => on_off(settings.privacy.https_only).into(),
        "clean-links" => on_off(settings.strip_tracking).into(),
        "privacy-signal" => on_off(settings.global_privacy_control).into(),
        "crash-reports" => on_off(settings.crash_reports).into(),
        "usage-stats" => on_off(settings.usage_stats).into(),
        "hold-notifications" => on_off(settings.hold_notifications).into(),
        _ => return None,
    })
}

/// Sets one setting from its control's value. False when the key or value isn't one it knows.
pub fn set(settings: &mut Settings, key: &str, value: &str) -> bool {
    let flag = match value {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    };
    match (key, value, flag) {
        ("startup", "restore" | "new-tab" | "pages", _) => {
            settings.restore_session = value == "restore";
            settings.open_startup_pages = value == "pages";
        }
        // Empty for the new tab page; anything else has to be a web address.
        ("home-page", _, _) if value.trim().is_empty() => settings.home_page.clear(),
        ("home-page", _, _) => match typed_address(value) {
            Some(address) => settings.home_page = address,
            None => return false,
        },
        ("theme", "system", _) => settings.theme = Theme::System,
        ("theme", "light", _) => settings.theme = Theme::Light,
        ("theme", "dark", _) => settings.theme = Theme::Dark,
        ("tab-layout", "vertical" | "horizontal", _) => {
            settings.vertical_tabs = value == "vertical";
        }
        ("search-engine", _, _) => {
            let Some((_, template)) = SEARCH_ENGINES.iter().find(|(name, _)| *name == value) else {
                return false;
            };
            settings.search_template = (*template).into();
        }
        ("tab-cycle-order", "strip" | "recent", _) => settings.recent_tab_order = value == "recent",
        ("bookmarks-bar", _, Some(on)) => settings.bookmarks_bar = on,
        ("address-autofill", _, Some(on)) => settings.address_autofill = on,
        ("https-only", _, Some(on)) => settings.privacy.https_only = on,
        ("clean-links", _, Some(on)) => settings.strip_tracking = on,
        ("privacy-signal", _, Some(on)) => settings.global_privacy_control = on,
        ("crash-reports", _, Some(on)) => settings.crash_reports = on,
        ("usage-stats", _, Some(on)) => settings.usage_stats = on,
        ("hold-notifications", _, Some(on)) => settings.hold_notifications = on,
        _ => return false,
    }
    true
}

/// The original's `typedAddress`: what was typed, with https:// when it names no scheme, if that
/// makes a web address.
pub fn typed_address(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let mut chars = trimmed.chars();
    let has_scheme = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && trimmed.split_once(':').is_some_and(|(scheme, _)| {
            scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        });
    let address = if has_scheme {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    (!trimmed.is_empty() && is_web_address(&address)).then_some(address)
}

/// Why a page couldn't join the startup pages, in the original's words.
pub const NOT_AN_ADDRESS: &str = "That isn’t a web address.";
pub const ALREADY_LISTED: &str = "That page is already in the list.";

/// Adds a typed page to the startup pages, as the original's StartupPages Add.
pub fn add_startup_page(settings: &mut Settings, text: &str) -> Result<(), &'static str> {
    let address = typed_address(text).ok_or(NOT_AN_ADDRESS)?;
    if settings.startup_pages.contains(&address) {
        return Err(ALREADY_LISTED);
    }
    if settings.startup_pages.len() < MAX_STARTUP_PAGES {
        settings.startup_pages.push(address);
    }
    Ok(())
}

/// Takes a page off the startup pages. False when it wasn't there.
pub fn remove_startup_page(settings: &mut Settings, page: &str) -> bool {
    let before = settings.startup_pages.len();
    settings.startup_pages.retain(|other| other != page);
    settings.startup_pages.len() != before
}

/// "Use open tabs": the web pages open now join the list, each once. False when none did.
pub fn add_open_tabs(settings: &mut Settings, addresses: &[String]) -> bool {
    let before = settings.startup_pages.len();
    for address in addresses {
        if settings.startup_pages.len() >= MAX_STARTUP_PAGES {
            break;
        }
        if is_web_address(address) && !settings.startup_pages.contains(address) {
            settings.startup_pages.push(address.clone());
        }
    }
    settings.startup_pages.len() != before
}

/// Whether a setting differs from how scTerra comes.
pub fn is_changed(settings: &Settings, key: &str) -> bool {
    value(settings, key) != value(&Settings::default(), key)
}

/// Puts one setting back as scTerra comes. False for a key it doesn't know.
pub fn reset(settings: &mut Settings, key: &str) -> bool {
    match value(&Settings::default(), key) {
        Some(default) => set(settings, key, &default),
        None => false,
    }
}

/// Puts back every setting on one page, as "Reset this page to defaults". Returns how many.
pub fn reset_group(settings: &mut Settings, group: &str) -> usize {
    let mut count = 0;
    for setting in SETTINGS.iter().filter(|setting| setting.group == group) {
        if is_changed(settings, setting.key) && reset(settings, setting.key) {
            count += 1;
        }
    }
    count
}

/// The page a change goes back to.
pub fn page_for(key: &str) -> String {
    let group = setting(key).map_or("browsing", |setting| setting.group);
    format!("{PAGE}#{group}")
}

fn change_url(pairs: &[(&str, &str)]) -> String {
    let mut url = url::Url::parse(CHANGE).expect("settings change address");
    url.query_pairs_mut().extend_pairs(pairs);
    url.into()
}

/// A browser found on this computer that bookmarks and history can be brought in from.
#[derive(Clone, Debug, Default)]
pub struct ImportSource {
    pub id: String,
    pub name: String,
    /// What the last import from it brought, when it was just run.
    pub result: Option<String>,
}

/// What the page knows beyond the settings themselves.
#[derive(Clone, Debug)]
pub struct SettingsView<'a> {
    pub settings: &'a Settings,
    /// `None` in a private window, which has no importing.
    pub imports: Option<Vec<ImportSource>>,
    /// Just cleared browsing data.
    pub cleared: bool,
    pub version: &'a str,
    pub engine: &'a str,
    /// A home page typed that isn't a web address, shown back with the original's warning.
    pub home_draft: Option<&'a str>,
    /// Why a startup page wasn't added, with what was typed.
    pub startup_problem: Option<(&'a str, &'a str)>,
    /// Page tweaks: the site whose CSS is being written.
    pub css_site: Option<&'a str>,
    /// Page tweaks: what was typed for a site when it isn't one.
    pub css_draft: Option<&'a str>,
    /// The keys this build answers to, as the original's combos such as `Ctrl+Shift+T`.
    pub bound_keys: &'a [String],
}

/// Page tweaks' error for a site typed that isn't one, as the original's `AddSite`.
pub const NOT_A_SITE: &str = "Enter a site, like example.com";

const ROW: &str = "flex min-h-12 flex-wrap items-center justify-between gap-x-6 gap-y-2 px-3 py-2 first:rounded-t-[inherit] last:rounded-b-[inherit] [&>*:last-child:not(:first-child)]:shrink-0";
const LIST: &str =
    "flex flex-col divide-y divide-border rounded-lg border border-border bg-surface";
const JUMP: &str = "text-left decoration-text-faint underline-offset-2 hover:underline";

/// The words a row is found by: its page, its section and the section's words, and its own.
fn words(parts: &[&str]) -> String {
    escape(&parts.join(" ").to_lowercase())
}

/// The kit's `Row`: its name and what it does on the left, its control on the right. `key` names
/// the setting, for its Reset when changed and for Changed only.
fn row(
    around: &str,
    label: &str,
    hint: &str,
    keywords: &str,
    changed: Option<&str>,
    control: &str,
) -> String {
    row_toned(around, label, hint, keywords, changed, control, false)
}

/// [`row`], with its hint as a warning when `danger`, as the kit's `tone="danger"`.
fn row_toned(
    around: &str,
    label: &str,
    hint: &str,
    keywords: &str,
    changed: Option<&str>,
    control: &str,
    danger: bool,
) -> String {
    let found_by = words(&[around, label, hint, keywords]);
    let hint = if hint.is_empty() {
        String::new()
    } else if danger {
        format!(
            r#"<div class="text-xs text-danger" role="alert">{}</div>"#,
            escape(hint)
        )
    } else {
        format!(
            r#"<div class="text-xs text-text-faint">{}</div>"#,
            escape(hint)
        )
    };
    let (marker, control) = match changed {
        Some(key) => (
            " data-changed",
            format!(
                r#"<div class="flex items-center gap-1"><a href="{}" aria-label="Reset {label} to default" data-tooltip="Reset {label} to default" class="{}">{}</a>{control}</div>"#,
                escape(&change_url(&[("reset", key)])),
                icon_button_class(true, "text-text-faint"),
                icon("rotate-ccw", 12, 2.0, ""),
                label = escape(label),
            ),
        ),
        None => ("", control.to_owned()),
    };
    // The name leads to the setting on its own page in search results; internal.js swaps them.
    format!(
        r#"<div data-setting data-setting-label="{label}" data-words="{words}"{marker} class="{ROW}"><div class="min-w-0 flex-1 basis-48 [overflow-wrap:anywhere]"><div><span data-name>{label}</span><button type="button" data-jump title="Show it on its page" class="{JUMP}" hidden>{label}</button></div>{hint}</div>{control}</div>"#,
        label = escape(label),
        words = found_by,
    )
}

fn setting_row(around: &str, view: &SettingsView, setting: &Setting) -> String {
    let current = value(view.settings, setting.key).unwrap_or_default();
    let control = match setting.control {
        Control::Switch => {
            let on = current == "1";
            switch(
                setting.label,
                on,
                &format!(
                    r#" data-href="{}""#,
                    escape(&change_url(
                        &[("set", setting.key), ("value", on_off(!on)),]
                    ))
                ),
            )
        }
        Control::Select(options) => {
            let mut choices = String::new();
            for (id, name) in options {
                let _ = write!(
                    choices,
                    r#"<option value="{}"{}>{}</option>"#,
                    escape(id),
                    if *id == current { " selected" } else { "" },
                    escape(name)
                );
            }
            format!(
                r#"<form action="{CHANGE}" method="get" class="contents"><input type="hidden" name="set" value="{key}"><select name="value" aria-label="{label}" data-submit-on-change class="{class}">{choices}</select></form>"#,
                key = setting.key,
                label = escape(setting.label),
                class = select_class("w-60 max-w-full shrink-0"),
            )
        }
        Control::Address { placeholder } => {
            // Saved on Enter or on leaving the box, as the original; internal.js sends it on blur.
            let shown = view.home_draft.filter(|_| setting.key == "home-page");
            format!(
                r#"<form action="{CHANGE}" method="get" class="contents"><input type="hidden" name="set" value="{key}"><input name="value" aria-label="{label}" placeholder="{placeholder}" value="{value}" spellcheck="false" autocomplete="off" data-save-on-blur class="{class}"{invalid}></form>"#,
                key = setting.key,
                label = escape(setting.label),
                placeholder = escape(placeholder),
                value = escape(shown.unwrap_or(&current)),
                class = input_class("w-56"),
                invalid = if shown.is_some() {
                    r#" aria-invalid="true""#
                } else {
                    ""
                },
            )
        }
    };
    let changed = is_changed(view.settings, setting.key).then_some(setting.key);
    let problem = setting.key == "home-page" && view.home_draft.is_some();
    row_toned(
        around,
        setting.label,
        if problem {
            NOT_AN_ADDRESS
        } else {
            setting.hint
        },
        setting.keywords,
        changed,
        &control,
        problem,
    )
}

/// The original's `StartupPages`: the pages "Open these pages" opens, to add to and take from.
fn startup_pages(view: &SettingsView) -> String {
    let pages = &view.settings.startup_pages;
    let mut out = String::from(r#"<div class="flex flex-col gap-2 px-3 py-2.5">"#);
    if pages.is_empty() {
        out.push_str(r#"<p class="text-xs text-text-faint">No pages yet. Until you add one, a new tab opens.</p>"#);
    } else {
        out.push_str(r#"<ul class="flex flex-col gap-1">"#);
        for page in pages {
            let shown = page
                .strip_prefix("https://")
                .or_else(|| page.strip_prefix("http://"))
                .unwrap_or(page);
            let _ = write!(
                out,
                r#"<li class="flex h-8 items-center gap-2 rounded-md border border-border px-2 text-sm"><span class="min-w-0 flex-1 truncate" title="{page}">{shown}</span><button type="button" aria-label="Remove {page}" data-href="{remove}" class="grid size-6 shrink-0 place-items-center rounded-sm text-text-muted hover:bg-surface-hover hover:text-text">{x}</button></li>"#,
                page = escape(page),
                shown = escape(shown),
                remove = escape(&change_url(&[("startup-remove", page)])),
                x = icon("x", 14, 1.75, ""),
            );
        }
        out.push_str("</ul>");
    }
    let (problem, draft) = view.startup_problem.unwrap_or_default();
    let full = pages.len() >= MAX_STARTUP_PAGES;
    let _ = write!(
        out,
        r#"<form action="{CHANGE}" method="get" class="flex flex-wrap gap-2"><input name="startup-add" required aria-label="Page to open at start" placeholder="example.com" value="{draft}" spellcheck="false" autocomplete="off" class="{input}"><button type="submit" class="{add}"{disabled}{full}>{plus} Add</button><button type="button" data-href="{open_tabs}" class="{ghost}">Use open tabs</button></form>"#,
        draft = escape(draft),
        input = input_class("min-w-0 flex-1 basis-48"),
        add = button_class(Variant::Secondary, Size::Md, ""),
        disabled = if full || draft.trim().is_empty() {
            " disabled"
        } else {
            ""
        },
        // At the most pages, Add stays off whatever is typed.
        full = if full { " data-always-disabled" } else { "" },
        plus = icon("plus", 14, 1.75, ""),
        open_tabs = escape(&change_url(&[("startup-open-tabs", "1")])),
        ghost = button_class(Variant::Ghost, Size::Md, ""),
    );
    if !problem.is_empty() {
        let _ = write!(
            out,
            r#"<p role="alert" class="text-xs text-danger">{}</p>"#,
            escape(problem)
        );
    }
    out.push_str("</div>");
    let found_by = format!("Startup startup pages {}", pages.join(" "));
    searchable(&found_by, &out)
}

const CSS_FIELD: &str = "w-full resize-y rounded-md border border-border bg-field p-2 font-mono text-xs outline-none placeholder:text-text-faint focus-visible:outline-2 focus-visible:outline-focus-ring";

/// The original's `PageTweaks`: parts hidden and the person's own CSS, by site, with its
/// `CssEditor` open on the site being written for and `AddSite` under them otherwise.
fn page_tweaks(view: &SettingsView) -> String {
    let appearance = &view.settings.site_appearance;
    let sites = appearance.sites();
    let editing = view.css_site;
    let mut out = String::new();
    if sites.is_empty() && editing.is_none() {
        out.push_str(r#"<div class="px-3 py-2.5 text-xs text-text-faint">Nothing yet. Right-click a page and pick Hide part of this page to remove something you never want to see, like a sticky banner or a sidebar.</div>"#);
    }
    for site in &sites {
        if editing == Some(*site) {
            out.push_str(&css_editor(site, appearance.css(site)));
            continue;
        }
        let hidden = appearance.hidden_count(site);
        let css = appearance.css(site);
        let mut hint = Vec::new();
        if hidden > 0 {
            hint.push(format!(
                "{hidden} hidden {}",
                if hidden == 1 { "part" } else { "parts" }
            ));
        }
        if !css.is_empty() {
            hint.push("Own CSS".to_owned());
        }
        let ghost = button_class(Variant::Ghost, Size::Md, "");
        let mut actions = format!(
            r#"<a href="{}" class="{ghost}">{}</a>"#,
            escape(&css_editor_url(site)),
            if css.is_empty() {
                "Add CSS"
            } else {
                "Edit CSS"
            }
        );
        if hidden > 0 {
            let _ = write!(
                actions,
                r#"<button type="button" data-href="{}" class="{ghost}">Show all</button>"#,
                escape(&change_url(&[("css-show", site)]))
            );
        }
        let _ = write!(
            out,
            r#"<div class="flex min-h-12 flex-wrap items-center justify-between gap-x-6 gap-y-2 px-3 py-2"><div class="min-w-0 flex-1 basis-48 [overflow-wrap:anywhere]"><div>{}</div><div class="text-xs text-text-faint">{}</div></div><div class="flex shrink-0 gap-1">{actions}</div></div>"#,
            escape(site),
            escape(&hint.join(" · "))
        );
    }
    match editing {
        Some(site) if !sites.contains(site) => out.push_str(&css_editor(site, "")),
        Some(_) => {}
        None => {
            let draft = view.css_draft.unwrap_or_default();
            let problem = if view.css_draft.is_some() {
                format!(r#"<span role="alert" class="text-xs text-danger">{NOT_A_SITE}</span>"#)
            } else {
                String::new()
            };
            let _ = write!(
                out,
                r#"<form action="{CHANGE}" method="get" class="flex items-center gap-2 px-3 py-2"><input name="css-add" required aria-label="Add CSS for a site" placeholder="Add your own CSS for a site, like example.com" value="{draft}" spellcheck="false" autocomplete="off" class="{input}"{invalid}><button type="submit" class="{add}"{disabled}>Add</button>{problem}</form>"#,
                draft = escape(draft),
                input = input_class("min-w-0 flex-1"),
                invalid = if problem.is_empty() {
                    ""
                } else {
                    r#" aria-invalid="true""#
                },
                add = button_class(Variant::Secondary, Size::Md, ""),
                disabled = if draft.trim().is_empty() {
                    " disabled"
                } else {
                    ""
                },
            );
        }
    }
    let mut found_by = String::from("hidden parts own css");
    for site in &sites {
        found_by.push(' ');
        found_by.push_str(site);
    }
    searchable(&found_by, &out)
}

/// Where Add CSS and Edit CSS go: this page with the site's editor open.
pub fn css_editor_url(site: &str) -> String {
    let mut url = url::Url::parse(PAGE).expect("settings address");
    url.query_pairs_mut().append_pair("css-site", site);
    url.set_fragment(Some("appearance"));
    url.into()
}

/// The original's `CssEditor`. A font picked for the site is kept in its CSS, out of sight here.
fn css_editor(site: &str, css: &str) -> String {
    let shown = with_site_font(css, SiteFont::Default);
    format!(
        r#"<form action="{CHANGE}" method="get" class="flex flex-col gap-2 px-3 py-2.5"><div>{site}</div><input type="hidden" name="css-site" value="{site}"><textarea name="css" aria-label="CSS for {site}" rows="6" spellcheck="false" autofocus placeholder=".newsletter-popup {{ display: none !important; }}" maxlength="{MAX_SITE_CSS}" class="{CSS_FIELD}">{css}</textarea><div class="flex gap-2"><button type="submit" class="{save}">Save</button><a href="{cancel}" class="{ghost}">Cancel</a></div></form>"#,
        site = escape(site),
        css = escape(&shown),
        save = button_class(Variant::Primary, Size::Md, ""),
        cancel = escape(&format!("{PAGE}#appearance")),
        ghost = button_class(Variant::Ghost, Size::Md, ""),
    )
}

/// Page tweaks' Save: the CSS written for a site, keeping the font picked for it.
pub fn save_site_css(settings: &mut Settings, site: &str, css: &str) -> bool {
    let font = site_font_of(settings.site_appearance.css(site));
    let css: String = if css.trim().is_empty() {
        String::new()
    } else {
        css.replace("\r\n", "\n")
            .chars()
            .take(MAX_SITE_CSS)
            .collect()
    };
    settings
        .site_appearance
        .save_css(site, with_site_font(&css, font))
}

/// The original's `LinkRow`: another page, with Open.
fn link_row(around: &str, label: &str, hint: &str, address: &str, keywords: &str) -> String {
    row(
        around,
        label,
        hint,
        keywords,
        None,
        &format!(
            r#"<a href="{}" class="{}">Open</a>"#,
            escape(address),
            button_class(Variant::Secondary, Size::Md, "")
        ),
    )
}

/// The kit's `Section`: a quiet title, a line on it, and its rows in one box.
fn section(title: &str, description: &str, rows: &str) -> String {
    let description = if description.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p class="text-xs text-text-faint">{}</p>"#,
            escape(description)
        )
    };
    format!(
        r#"<section aria-label="{title}" data-settings-section class="flex flex-col gap-1.5"><div class="px-1 pb-0.5"><h3 class="text-sm font-medium">{title}</h3>{description}</div><div class="{LIST}">{rows}</div></section>"#,
        title = escape(title)
    )
}

/// The original's `Searchable`: something in a section that isn't a row, found by its words.
fn searchable(words_text: &str, content: &str) -> String {
    format!(
        r#"<div data-setting data-words="{}" class="flex flex-col divide-y divide-border">{content}</div>"#,
        words(&[words_text])
    )
}

/// The rows of one section from [`SETTINGS`], with any `extra` rows after them.
fn settings_section(
    view: &SettingsView,
    group: (&str, &str),
    title: &str,
    description: &str,
    keywords: &str,
    extra: &str,
) -> String {
    let around = format!("{} {title} {keywords}", group.1);
    let mut rows = String::new();
    for setting in SETTINGS
        .iter()
        .filter(|setting| setting.group == group.0 && setting.section == title)
    {
        rows.push_str(&setting_row(&around, view, setting));
    }
    rows.push_str(extra);
    section(title, description, &rows)
}

/// The original's `ClearDataPanel`, as a form for `sc://clear-data/change`.
fn clear_data_panel(group: &str, cleared: bool) -> String {
    let around = format!("{group} Clear browsing data delete erase wipe history cookies cache");
    let mut ranges = String::new();
    for range in CLEAR_RANGES {
        let _ = write!(
            ranges,
            r#"<option value="{}">{}</option>"#,
            range.id(),
            escape(range.label())
        );
    }
    let mut kinds = String::new();
    for kind in CLEAR_KINDS {
        let checked = matches!(kind, ClearKind::History | ClearKind::Cache);
        let _ = write!(
            kinds,
            r#"<label class="flex cursor-pointer items-start gap-2.5 rounded-md px-1 py-1.5 hover:bg-surface-hover"><input class="mt-0.5 size-4 shrink-0 accent-(--sc-accent)" type="checkbox" name="{}" value="1"{}><span class="min-w-0"><span class="block text-sm">{}</span><span class="block text-xs text-text-faint">{}</span></span></label>"#,
            kind.id(),
            if checked { " checked" } else { "" },
            escape(kind.label()),
            escape(kind.hint()),
        );
    }
    let status = if cleared {
        r#"<span role="status" class="mr-auto text-xs text-text-muted">Cleared.</span>"#
    } else {
        ""
    };
    let range_row = row(
        &around,
        "Time range",
        "",
        "clear delete erase history cookies cache",
        None,
        &format!(
            r#"<select name="range" aria-label="Time range" class="{}">{ranges}</select>"#,
            select_class("w-44")
        ),
    );
    format!(
        r#"<form action="sc://clear-data/change" method="get" data-clear-data class="contents"><input type="hidden" name="from" value="settings">{range_row}{}{}</form>"#,
        searchable(
            &format!("{around} clear delete history downloads cookies site data cache"),
            &format!(
                r#"<fieldset role="group" class="flex flex-col gap-0.5 px-3 py-2"><legend class="sr-only">What to clear</legend>{kinds}</fieldset>"#
            )
        ),
        searchable(
            &format!("{around} clear data now"),
            &format!(
                r#"<div class="flex flex-wrap items-center justify-end gap-3 px-3 py-2.5">{status}<button type="submit" class="{}">Clear data</button></div>"#,
                button_class(Variant::Primary, Size::Md, "")
            )
        ),
    )
}

fn import_rows(around: &str, sources: &[ImportSource]) -> String {
    if sources.is_empty() {
        return row(
            around,
            "No other browsers found on this computer",
            "",
            "",
            None,
            "",
        );
    }
    sources
        .iter()
        .map(|source| {
            let hint = source
                .result
                .as_deref()
                .unwrap_or("Bookmarks and history. Passwords are not imported.");
            row(
                around,
                &source.name,
                hint,
                "",
                None,
                &format!(
                    r#"<button type="button" data-href="{}" data-busy-label="Importing…" class="{}">Import</button>"#,
                    escape(&change_url(&[("import", &source.id)])),
                    button_class(Variant::Secondary, Size::Md, "")
                ),
            )
        })
        .collect()
}

/// One page of Settings' sections, or `None` while it has nothing in the Rust build yet.
/// Native accelerators are suspended only while this trusted recorder is focused.
fn keyboard_shortcuts(settings: &Settings) -> String {
    use crate::tab_tools::shortcuts::{SHORTCUT_GROUPS, SHORTCUTS, keys_for};
    let mut output = String::new();
    for group in SHORTCUT_GROUPS {
        let mut rows = String::new();
        for definition in SHORTCUTS
            .iter()
            .filter(|definition| definition.group == group)
        {
            let id = definition.id;
            let keys = keys_for(definition, &settings.shortcut_overrides).join(", ");
            let control = format!(
                r#"<form action="{CHANGE}" method="get" class="flex items-center gap-1"><input type="hidden" name="shortcut" value="{id}"><input type="hidden" name="operation" value="set"><input readonly name="value" data-shortcut-record="{id}" data-current="{keys}" aria-label="Record {label}" {accesskey} placeholder="Disabled" value="{keys}" class="{input}"><button type="submit" disabled data-shortcut-save class="{button}">Save</button><a href="{disable}" class="{button}">Disable</a><a href="{reset}" class="{button}">Reset</a><span role="status" data-shortcut-status class="text-xs text-text-muted"></span></form>"#,
                keys = escape(&keys),
                label = escape(definition.label),
                accesskey = if id == "new-tab" {
                    "accesskey=\"n\""
                } else {
                    ""
                },
                input = input_class("w-40"),
                button = button_class(Variant::Ghost, Size::Sm, ""),
                disable = escape(&change_url(&[("shortcut", id), ("operation", "disable")])),
                reset = escape(&change_url(&[("shortcut", id), ("operation", "reset")])),
            );
            let mut item = row(
                group,
                definition.label,
                "",
                "keyboard shortcuts record binding",
                None,
                &control,
            );
            if settings.shortcut_overrides.contains_key(id) {
                item = item.replacen(
                    "data-setting data-setting-label",
                    "data-setting data-changed data-setting-label",
                    1,
                );
            }
            rows.push_str(&item);
        }
        output.push_str(&section(group, "", &rows));
    }
    output
}

fn group_body(view: &SettingsView, group: (&str, &str)) -> Option<String> {
    let (id, title) = group;
    Some(match id {
        "browsing" => {
            // Startup pages sit under "When scTerra starts" when it opens them, as the original.
            let around = format!("{title} Startup");
            let mut rows = String::new();
            for setting in SETTINGS
                .iter()
                .filter(|setting| setting.group == "browsing")
            {
                rows.push_str(&setting_row(&around, view, setting));
                if setting.key == "startup"
                    && view.settings.open_startup_pages
                    && !view.settings.restore_session
                {
                    rows.push_str(&startup_pages(view));
                }
            }
            section("Startup", "", &rows)
        }
        "appearance" => {
            let around = format!("{title} Page tweaks hide element css style");
            // Fonts and hiding by selector stay on the Site appearance page until the padlock's
            // site controls and Hide part of this page are ported.
            settings_section(view, group, "Colours", "", "", "")
                + &section(
                    "Page tweaks",
                    "Parts of sites you've hidden, and your own CSS for them.",
                    &(page_tweaks(view)
                        + &link_row(
                            &around,
                            "Site appearance",
                            "A site's font, and hiding parts of it by selector.",
                            "sc://site-appearance/",
                            "custom stylesheet font",
                        )),
                )
        }
        "tabs" => {
            let around = format!("{title} Bookmarks");
            settings_section(view, group, "Layout", "", "tabs sidebar", "")
                + &settings_section(
                    view,
                    group,
                    "Bookmarks",
                    "",
                    "",
                    &link_row(
                        &around,
                        "Your bookmarks",
                        "Folders, search, importing and tidying up.",
                        "sc://bookmarks",
                        "manage organise folders import export",
                    ),
                )
        }
        "search" => {
            settings_section(view, group, "Search engine", "", "", "")
                + &settings_section(view, group, "Address bar", "", "", "")
        }
        "privacy" => {
            format!(
                r#"<div id="clear-data" class="scroll-mt-4">{}</div>"#,
                section(
                    "Clear browsing data",
                    "Ctrl Shift Delete opens this.",
                    &clear_data_panel(title, view.cleared)
                )
            ) + &settings_section(view, group, "Protection", "", "", "")
                + &settings_section(
                    view,
                    group,
                    "Reports",
                    "Sharing is optional. Private windows neither log nor send reports.",
                    "telemetry diagnostics consent",
                    r#"<a href="sc://reports/">View local crash log</a>"#,
                )
        }
        "data" => {
            let sources = view.imports.as_ref()?;
            let keywords = "chrome firefox edge brave migrate";
            section(
                "Import from another browser",
                "",
                &import_rows(
                    &format!("{title} Import from another browser {keywords}"),
                    sources,
                ),
            )
        }
        "keyboard" => keyboard_page(view, title),
        "about" => {
            let around = format!("{title} scTerra");
            section(
                "scTerra",
                "",
                &(row(
                    &around,
                    &format!("scTerra {}", view.version),
                    view.engine,
                    "version",
                    None,
                    "",
                ) + &row(
                    &around,
                    "Copyright",
                    "All Rights Reserved. Bundled open source parts keep their own licences.",
                    "licence license",
                    None,
                    r#"<span class="text-xs text-text-muted">© 2026 sc-simpledev</span>"#,
                )),
            )
        }
        _ => return None,
    })
}

/// The original's `KeyCap`: one key, as a key cap.
/// Editable shared bindings, followed by the original fixed-key reference.
fn keyboard_page(view: &SettingsView, title: &str) -> String {
    let page = keyboard_shortcuts(view.settings);
    let around = format!("{title} Fixed keys keyboard shortcuts");
    let fixed: String = FIXED_SHORTCUTS
        .iter()
        .map(|(label, keys)| {
            row(
                &around,
                label,
                "",
                "",
                None,
                &format!(
                    r#"<span class="text-xs text-text-muted">{}</span>"#,
                    escape(keys)
                ),
            )
        })
        .collect();
    page + &section("Fixed keys", "These can’t be changed.", &fixed)
}

/// The original's `Group`: one page of Settings, titled in search results, with a way back to the
/// defaults for its settings when any differ.
fn group(view: &SettingsView, id: &str, title: &str, description: &str) -> String {
    let body = group_body(view, (id, title)).unwrap_or_else(|| {
        r#"<p class="text-sm text-text-muted">These settings aren’t in this build of scTerra yet.</p>"#
            .into()
    });
    let changed = SETTINGS
        .iter()
        .filter(|setting| setting.group == id && is_changed(view.settings, setting.key))
        .count();
    let footer = if changed == 0 {
        String::new()
    } else {
        format!(
            r#"<div data-group-reset class="flex items-center justify-end gap-2 border-t border-border pt-3 text-xs text-text-faint"><span>{changed} {} on this page {} from the defaults.</span>{}</div>"#,
            if changed == 1 { "setting" } else { "settings" },
            if changed == 1 { "differs" } else { "differ" },
            confirm_button_as(
                Variant::Ghost,
                "Reset this page to defaults",
                &if changed == 1 {
                    "Reset it?".into()
                } else {
                    format!("Reset all {changed}?")
                },
                &change_url(&[("reset-group", id)]),
                false,
                "",
            )
        )
    };
    format!(
        r#"<div data-settings-group="{id}" data-title="{title}" data-description="{description}" class="flex flex-col gap-6"><h2 data-group-title class="text-md font-semibold tracking-[-0.01em]" hidden>{title}</h2>{body}{footer}</div>"#,
        title = escape(title),
        description = escape(description),
    )
}

/// The whole page's content, for the frame's column.
pub fn render(view: &SettingsView) -> String {
    let (_, first_title, _, first_description) = SETTINGS_GROUPS[0];
    let mut pages = String::new();
    let mut choices = String::new();
    for (id, title, _, description) in SETTINGS_GROUPS {
        pages.push_str(&group(view, id, title, description));
        let _ = write!(
            choices,
            r#"<option value="{id}">{}</option>"#,
            escape(title)
        );
    }
    format!(
        r##"<div data-settings class="flex flex-col gap-8"><div class="flex gap-2"><div class="min-w-0 flex-1"><div role="search" class="relative">{search_icon}<input type="search" data-settings-search spellcheck="false" aria-label="Search settings" placeholder="Search settings" class="{input}"><button type="button" data-clear-search aria-label="Clear search" class="absolute top-1/2 right-1.5 flex size-6 -translate-y-1/2 items-center justify-center rounded-md text-text-faint hover:bg-surface-hover hover:text-text" hidden>{x}</button></div></div><button type="button" data-changed-only aria-pressed="false" data-on-class="{on}" data-off-class="{off}" class="{off}">Changed only</button><select data-settings-pick aria-label="Settings page" class="{pick}">{choices}</select></div><header class="-mb-2 flex flex-col gap-1"><h1 class="text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase">Settings</h1><h2 data-page-title class="text-display leading-[1.1] font-semibold tracking-[-0.035em] max-[720px]:text-xl">{first_title}</h2><p data-page-description class="text-sm text-text-muted">{first_description}</p></header><div data-settings-results class="flex flex-col gap-10">{pages}</div><p role="status" data-nothing-found class="text-text-muted" hidden></p></div>"##,
        search_icon = icon(
            "search",
            14,
            1.75,
            "pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-text-faint"
        ),
        input = input_class("h-9 w-full pr-8 pl-8 [&::-webkit-search-cancel-button]:hidden"),
        x = icon("x", 13, 2.0, ""),
        on = button_class(
            Variant::Secondary,
            Size::Md,
            "h-9 shrink-0 border border-border-strong bg-surface-active text-text shadow-none"
        ),
        off = button_class(Variant::Secondary, Size::Md, "h-9 shrink-0"),
        pick = select_class("h-9 shrink-0 min-[721px]:hidden"),
        first_title = escape(first_title),
        first_description = escape(first_description),
    )
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;
    #[test]
    fn keyboard_page_renders_actual_definitions_and_escaped_recorders() {
        let mut settings = Settings::default();
        settings
            .shortcut_overrides
            .insert("new-tab".into(), vec!["Ctrl+Shift+Y".into()]);
        let html = keyboard_shortcuts(&settings);
        assert!(html.contains("data-shortcut-record=\"new-tab\""));
        assert!(html.contains("value=\"Ctrl+Shift+Y\""));
        assert!(html.contains("operation=disable"));
        assert!(html.contains("operation=reset"));
        assert_eq!(
            html.matches("data-shortcut-record=").count(),
            crate::tab_tools::shortcuts::SHORTCUTS.len()
        );
        assert!(html.contains("data-setting data-changed data-setting-label=\"New tab\""));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(settings: &Settings) -> SettingsView<'_> {
        SettingsView {
            settings,
            imports: Some(vec![ImportSource {
                id: "chrome".into(),
                name: "Google Chrome".into(),
                result: None,
            }]),
            cleared: false,
            version: "1.0.4",
            engine: "Chromium 158",
            home_draft: None,
            startup_problem: None,
            css_site: None,
            css_draft: None,
            bound_keys: &[],
        }
    }

    #[test]
    fn every_setting_reads_sets_and_resets() {
        let defaults = Settings::default();
        for setting in SETTINGS {
            let original = value(&defaults, setting.key).expect(setting.key);
            let other = match setting.control {
                Control::Switch => on_off(original != "1").to_owned(),
                Control::Select(options) => options
                    .iter()
                    .find(|(id, _)| *id != original)
                    .map(|(id, _)| (*id).to_owned())
                    .expect("another choice"),
                Control::Address { .. } => "https://example.com/".to_owned(),
            };
            let mut settings = Settings::default();
            assert!(set(&mut settings, setting.key, &other), "{}", setting.key);
            assert_eq!(
                value(&settings, setting.key).as_deref(),
                Some(other.as_str())
            );
            assert!(is_changed(&settings, setting.key));
            assert!(reset(&mut settings, setting.key));
            assert_eq!(settings, defaults, "{}", setting.key);
            assert!(SETTINGS_GROUPS.iter().any(|group| group.0 == setting.group));
        }
    }

    #[test]
    fn unknown_values_change_nothing() {
        let mut settings = Settings::default();
        assert!(!set(&mut settings, "theme", "purple"));
        assert!(!set(&mut settings, "https-only", "yes"));
        assert!(!set(&mut settings, "search-engine", "Altavista"));
        assert!(!set(&mut settings, "nonsense", "1"));
        assert!(!set(&mut settings, "home-page", "not an address"));
        assert!(!set(&mut settings, "home-page", "javascript:alert(1)"));
        assert!(!set(&mut settings, "startup", "sometimes"));
        assert!(!reset(&mut settings, "nonsense"));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn reset_group_puts_back_only_that_page() {
        let mut settings = Settings::default();
        set(&mut settings, "https-only", "0");
        set(&mut settings, "privacy-signal", "0");
        set(&mut settings, "theme", "dark");
        assert_eq!(reset_group(&mut settings, "privacy"), 2);
        assert!(settings.privacy.https_only && settings.global_privacy_control);
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(page_for("theme"), "sc://settings/#appearance");
    }

    #[test]
    fn rows_have_the_original_parts() {
        let settings = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        let html = render(&view(&settings));
        for id in SETTINGS_GROUPS.iter().map(|group| group.0) {
            assert!(
                html.contains(&format!(r#"data-settings-group="{id}""#)),
                "{id}"
            );
        }
        assert!(html.contains(r#"aria-label="Search settings""#));
        assert!(html.contains(">Changed only</button>"));
        // A changed row has its own Reset, and its page a way back to the defaults.
        assert!(html.contains(r#"aria-label="Reset Theme to default""#));
        assert!(html.contains("1 setting on this page differs from the defaults."));
        assert_eq!(html.matches("data-changed ").count(), 1);
        assert!(html.contains(r#"<option value="dark" selected>Dark</option>"#));
        // Switches flip through the change address.
        assert!(html.contains(r#"aria-label="HTTPS-only mode""#));
        assert!(html.contains("set=https-only&amp;value=0"));
        assert!(html.contains(r#"id="clear-data""#));
        assert!(html.contains("Google Chrome"));
        assert!(html.contains("scTerra 1.0.4"));
        assert!(html.contains("These settings aren’t in this build of scTerra yet."));
    }

    #[test]
    fn keyboard_page_shows_shared_native_bindings_and_fixed_keys_with_recorders() {
        let mut settings = Settings::default();
        settings
            .shortcut_overrides
            .insert("reopen-tab".into(), vec!["Ctrl+Shift+Y".into()]);
        settings
            .shortcut_overrides
            .insert("back".into(), Vec::new());
        let html = render(&view(&settings));
        assert!(html.contains(r#"data-settings-group="keyboard""#));
        assert!(html.contains(r#"<section aria-label="Tabs and windows""#));
        assert!(html.contains(r#"data-shortcut-record="reopen-tab""#));
        assert!(html.contains(r#"value="Ctrl+Shift+Y""#));
        assert!(html.contains("Disabled"));
        assert!(html.contains("These can’t be changed."));
        assert!(html.contains("Ctrl Alt 1 to 9"));
    }

    #[test]
    fn rows_are_found_by_their_page_section_and_words() {
        let settings = Settings::default();
        let html = render(&view(&settings));
        let start = html
            .find(r#"data-setting-label="Global Privacy Control""#)
            .unwrap();
        let row = &html[start..html[start..].find('>').unwrap() + start];
        for word in ["privacy and security", "protection", "gpc", "california"] {
            assert!(row.contains(word), "{word}");
        }
    }

    #[test]
    fn typed_addresses_are_the_originals() {
        assert_eq!(
            typed_address(" example.com ").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            typed_address("http://a.example/x").as_deref(),
            Some("http://a.example/x")
        );
        assert_eq!(typed_address(""), None);
        assert_eq!(typed_address("file:///etc/passwd"), None);
        assert_eq!(typed_address("two words"), None);
    }

    #[test]
    fn startup_pages_add_once_and_remove() {
        let mut settings = Settings::default();
        assert_eq!(add_startup_page(&mut settings, "example.com"), Ok(()));
        assert_eq!(
            add_startup_page(&mut settings, "https://example.com"),
            Err(ALREADY_LISTED)
        );
        assert_eq!(add_startup_page(&mut settings, "a b"), Err(NOT_AN_ADDRESS));
        assert!(add_open_tabs(
            &mut settings,
            &[
                "https://example.com".into(),
                "sc://newtab/".into(),
                "https://example.org/".into()
            ]
        ));
        assert_eq!(
            settings.startup_pages,
            ["https://example.com", "https://example.org/"]
        );
        assert!(!add_open_tabs(
            &mut settings,
            &["https://example.org/".into()]
        ));
        assert!(remove_startup_page(&mut settings, "https://example.com"));
        assert!(!remove_startup_page(&mut settings, "https://example.com"));
        for n in 0..MAX_STARTUP_PAGES + 5 {
            let _ = add_startup_page(&mut settings, &format!("site{n}.example"));
        }
        assert_eq!(settings.startup_pages.len(), MAX_STARTUP_PAGES);
    }

    #[test]
    fn startup_pages_show_under_open_these_pages() {
        let mut settings = Settings::default();
        let html = render(&view(&settings));
        assert!(html.contains(r#"<option value="pages">Open these pages</option>"#));
        assert!(!html.contains("Page to open at start"));
        assert!(html.contains(r#"aria-label="Home page" placeholder="New tab page""#));
        assert!(html.contains("Where Home and Alt Home go."));
        set(&mut settings, "startup", "pages");
        let html = render(&view(&settings));
        assert!(html.contains("No pages yet. Until you add one, a new tab opens."));
        assert!(html.contains(r#"aria-label="Page to open at start" placeholder="example.com""#));
        assert!(html.contains(">Use open tabs</button>"));
        settings.startup_pages = vec!["https://example.com/a".into()];
        let mut shown = view(&settings);
        shown.startup_problem = Some((ALREADY_LISTED, "example.com/a"));
        let html = render(&shown);
        assert!(html.contains(r#"title="https://example.com/a">example.com/a</span>"#));
        assert!(html.contains(r#"aria-label="Remove https://example.com/a""#));
        assert!(html.contains(
            r#"<p role="alert" class="text-xs text-danger">That page is already in the list.</p>"#
        ));
        assert!(html.contains(r#"value="example.com/a""#));
    }

    #[test]
    fn a_home_page_that_isnt_an_address_is_shown_back() {
        let settings = Settings::default();
        let mut shown = view(&settings);
        shown.home_draft = Some("not here");
        let html = render(&shown);
        assert!(html.contains(
            r#"<div class="text-xs text-danger" role="alert">That isn’t a web address.</div>"#
        ));
        assert!(html.contains(
            r#"value="not here" spellcheck="false" autocomplete="off" data-save-on-blur"#
        ));
        assert!(html.contains(r#"aria-invalid="true""#));
    }

    #[test]
    fn private_windows_have_no_importing() {
        let settings = Settings::default();
        let mut private = view(&settings);
        private.imports = None;
        assert!(!render(&private).contains("Import from another browser"));
        assert!(render(&view(&settings)).contains("Import from another browser"));
    }

    #[test]
    fn page_tweaks_list_sites_and_open_the_css_editor() {
        let mut settings = Settings::default();
        let empty = render(&view(&settings));
        assert!(empty.contains("Nothing yet. Right-click a page and pick Hide part of this page"));
        assert!(empty.contains(r#"aria-label="Add CSS for a site" placeholder="Add your own CSS for a site, like example.com""#));

        assert!(
            settings
                .site_appearance
                .hide_selector("example.com", ".banner")
        );
        assert!(save_site_css(
            &mut settings,
            "news.example.org",
            "p { color: red; }\r\n"
        ));
        let listed = render(&view(&settings));
        assert!(!listed.contains("Nothing yet."));
        assert!(listed.contains(
            "<div>example.com</div><div class=\"text-xs text-text-faint\">1 hidden part</div>"
        ));
        assert!(listed.contains(
            "<div>news.example.org</div><div class=\"text-xs text-text-faint\">Own CSS</div>"
        ));
        assert!(listed.contains(&format!(
            r#"href="{}" class="#,
            escape(&css_editor_url("example.com"))
        )));
        assert!(listed.contains(">Add CSS</a>") && listed.contains(">Edit CSS</a>"));
        assert_eq!(listed.matches(">Show all</button>").count(), 1);
        assert!(listed.contains("css-show=example.com"));

        let mut editing = view(&settings);
        editing.css_site = Some("news.example.org");
        let editor = render(&editing);
        assert!(editor.contains(r#"aria-label="CSS for news.example.org""#));
        assert!(editor.contains(">p { color: red; }\n</textarea>"));
        assert!(editor.contains(">Save</button>") && editor.contains(">Cancel</a>"));
        // While the editor is open there's nothing to add.
        assert!(!editor.contains(r#"name="css-add""#));

        let mut refused = view(&settings);
        refused.css_draft = Some("not a site");
        let refused = render(&refused);
        assert!(refused.contains(r#"value="not a site""#));
        assert!(refused.contains(NOT_A_SITE));
    }

    #[test]
    fn saving_css_keeps_the_sites_font() {
        let mut settings = Settings::default();
        let with_font = with_site_font("a { color: blue; }", SiteFont::Serif);
        assert!(settings.site_appearance.save_css("example.com", with_font));
        assert!(save_site_css(
            &mut settings,
            "example.com",
            "b { color: green; }"
        ));
        let css = settings.site_appearance.css("example.com");
        assert_eq!(site_font_of(css), SiteFont::Serif);
        assert!(css.contains("b { color: green; }"));
        assert!(!css.contains("a { color: blue; }"));
        // Emptying it clears the site's own CSS.
        assert!(save_site_css(&mut settings, "example.com", "  "));
        assert_eq!(
            settings.site_appearance.css("example.com"),
            with_site_font("", SiteFont::Serif)
        );
    }
}
