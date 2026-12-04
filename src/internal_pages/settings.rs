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

/// How a setting is changed: a switch, or a list to pick from.
#[derive(Clone, Copy, Debug)]
pub enum Control {
    Switch,
    Select(&'static [(&'static str, &'static str)]),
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
        key: "startup",
        group: "browsing",
        section: "Startup",
        label: "When scTerra starts",
        hint: "",
        keywords: "restore session open",
        control: Control::Select(STARTUP),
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
        } else {
            "new-tab"
        })
        .into(),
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
        ("startup", "restore" | "new-tab", _) => settings.restore_session = value == "restore",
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
        ("bookmarks-bar", _, Some(on)) => settings.bookmarks_bar = on,
        ("address-autofill", _, Some(on)) => settings.address_autofill = on,
        ("https-only", _, Some(on)) => settings.privacy.https_only = on,
        ("clean-links", _, Some(on)) => settings.strip_tracking = on,
        ("privacy-signal", _, Some(on)) => settings.global_privacy_control = on,
        ("crash-reports", _, Some(on)) => settings.crash_reports = on,
        ("usage-stats", _, Some(on)) => settings.usage_stats = on,
        _ => return false,
    }
    true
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
}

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
    let found_by = words(&[around, label, hint, keywords]);
    let hint = if hint.is_empty() {
        String::new()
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
    };
    let changed = is_changed(view.settings, setting.key).then_some(setting.key);
    row(
        around,
        setting.label,
        setting.hint,
        setting.keywords,
        changed,
        &control,
    )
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
fn group_body(view: &SettingsView, group: (&str, &str)) -> Option<String> {
    let (id, title) = group;
    Some(match id {
        "browsing" => settings_section(view, group, "Startup", "", "", ""),
        "appearance" => {
            let around = format!("{title} Page tweaks hide element css style");
            settings_section(view, group, "Colours", "", "", "")
                + &section(
                    "Page tweaks",
                    "Your own CSS for sites.",
                    &link_row(
                        &around,
                        "Site appearance",
                        "Restyle a site with CSS of your own.",
                        "sc://site-appearance/",
                        "custom stylesheet",
                    ),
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
    fn private_windows_have_no_importing() {
        let settings = Settings::default();
        let mut private = view(&settings);
        private.imports = None;
        assert!(!render(&private).contains("Import from another browser"));
        assert!(render(&view(&settings)).contains("Import from another browser"));
    }
}
