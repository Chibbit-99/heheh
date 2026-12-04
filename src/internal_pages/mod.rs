//! The browser's own sc:// pages, as the original renderer's `InternalApp` laid them out: the
//! sidebar of pages in labelled sections, and the page in a centred column beside it.

pub mod archive;
pub mod bookmarks;
pub mod downloads;
pub mod history;
pub mod settings;
pub mod site_images;

use std::fmt::Write;

use crate::web_ui::{SCRIPT, cx, escape, icon, internal_styles};

/// One page in the sidebar. `bare` pages draw their own heading; `wide` ones use more of the window.
#[derive(Clone, Copy, Debug)]
pub struct PageInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub bare: bool,
    pub wide: bool,
}

const fn page(id: &'static str, title: &'static str, icon: &'static str) -> PageInfo {
    PageInfo {
        id,
        title,
        icon,
        bare: false,
        wide: false,
    }
}

/// Every page of the original sidebar but VPN, which the Rust rewrite leaves out.
pub const PAGES: &[PageInfo] = &[
    PageInfo {
        bare: true,
        ..page("settings", "Settings", "settings")
    },
    page("ai", "AI", "bot"),
    page("assistant", "Assistant", "message-circle"),
    page("history", "History", "history"),
    page("bookmarks", "Bookmarks", "bookmark"),
    page("passwords", "Passwords", "key-round"),
    page("downloads", "Downloads", "download"),
    page("blocker", "Site blocker", "shield-ban"),
    page("tasks", "Task Manager", "activity"),
    page("reading", "Reading list", "book-marked"),
    page("highlights", "Highlights", "highlighter"),
    page("watching", "Watched pages", "eye"),
    page("archive", "Archived tabs", "archive"),
    PageInfo {
        bare: true,
        ..page("briefs", "AI Briefs", "newspaper")
    },
    PageInfo {
        bare: true,
        wide: true,
        ..page("focus", "Focus timer", "alarm-clock")
    },
    page("flags", "Flags", "flask-conical"),
];

/// The sidebar in quiet labelled sections. The rarely needed ones sit apart at the bottom.
pub const NAV: &[(Option<&str>, &[&str])] = &[
    (None, &["settings"]),
    (
        Some("Library"),
        &[
            "history",
            "bookmarks",
            "downloads",
            "reading",
            "highlights",
            "watching",
            "archive",
        ],
    ),
    (Some("AI"), &["assistant", "briefs", "ai"]),
    (Some("Focus"), &["focus", "blocker"]),
    (Some("Privacy"), &["passwords"]),
];
pub const NAV_ADVANCED: &[&str] = &["tasks", "flags"];

/// The pages of Settings, listed under its entry in the sidebar while Settings is open.
pub const SETTINGS_GROUPS: &[(&str, &str, &str, &str)] = &[
    (
        "browsing",
        "General",
        "sliders-horizontal",
        "How scTerra starts, how pages open, downloads and spelling.",
    ),
    (
        "appearance",
        "Appearance",
        "palette",
        "Theme, colours, page zoom and the new tab page.",
    ),
    (
        "tabs",
        "Tabs and bookmarks",
        "panels-top-left",
        "Where tabs sit, how they behave, the bookmarks bar and the toolbar.",
    ),
    (
        "search",
        "Search",
        "search",
        "The search engine, address bar suggestions and search keywords.",
    ),
    (
        "privacy",
        "Privacy and security",
        "shield",
        "Tracking protection, clearing your data, and what scTerra sends.",
    ),
    (
        "sites",
        "Site permissions",
        "globe",
        "What sites may do: notifications, pop-ups, camera, location and more.",
    ),
    (
        "performance",
        "Performance",
        "gauge",
        "Memory, sleeping tabs and Performance Mode.",
    ),
    (
        "ai",
        "AI",
        "bot",
        "The assistant, how it replies, and translation.",
    ),
    (
        "extensions",
        "Extensions and apps",
        "puzzle",
        "Chrome extensions, sites installed as apps, and mini apps.",
    ),
    (
        "data",
        "Your data",
        "database",
        "Sync, importing from another browser, profiles and backups.",
    ),
    (
        "keyboard",
        "Keyboard shortcuts",
        "keyboard",
        "Every shortcut, and your own for any of them.",
    ),
    ("about", "About", "info", "Version, updates and what’s new."),
];

pub fn page_info(id: &str) -> Option<&'static PageInfo> {
    PAGES.iter().find(|page| page.id == id)
}

const LINK: &str = "flex h-8 shrink-0 items-center gap-2.5 rounded-md px-2 transition-colors";
const LINK_IDLE: &str = "text-text-muted hover:bg-surface-hover hover:text-text";
const LINK_CURRENT: &str = "bg-surface-active font-medium text-text";
// Settings open shows its pages under it; the page picked there is the one marked, not Settings too.
const LINK_SETTINGS_CURRENT: &str = "font-medium text-text hover:bg-surface-hover";
const GROUP_LINK: &str = "flex h-7 items-center gap-2 rounded-md px-2 text-left text-xs transition-colors hover:bg-surface-hover hover:text-text";

fn nav_link(output: &mut String, page: &PageInfo, current: &str, settings_group: Option<&str>) {
    let is_current = page.id == current;
    let state = match (is_current, page.id) {
        (true, "settings") => LINK_SETTINGS_CURRENT,
        (true, _) => LINK_CURRENT,
        _ => LINK_IDLE,
    };
    let _ = write!(
        output,
        r#"<a href="sc://{id}/" aria-label="{title}" title="{title}"{aria} class="{class}">{icon}<span class="truncate max-[720px]:sr-only">{title}</span></a>"#,
        id = page.id,
        title = escape(page.title),
        aria = if is_current {
            r#" aria-current="page""#
        } else {
            ""
        },
        class = cx(&[LINK, state]),
        icon = icon(page.icon, 14, 1.75, "shrink-0"),
    );
    if page.id == "settings" && is_current {
        settings_sections(output, settings_group);
    }
}

fn settings_sections(output: &mut String, current: Option<&str>) {
    output.push_str(r#"<div class="mb-1 ml-3 flex flex-col gap-px border-l border-border pl-1.5 max-[720px]:hidden">"#);
    let on = cx(&[GROUP_LINK, "bg-surface-active font-medium text-text"]);
    let off = cx(&[GROUP_LINK, "text-text-muted"]);
    let current = current.unwrap_or(SETTINGS_GROUPS[0].0);
    for (id, title, icon_name, _) in SETTINGS_GROUPS {
        let is_current = *id == current;
        let _ = write!(
            output,
            r##"<a href="#{id}" data-settings-group="{id}" data-on-class="{on}" data-off-class="{off}"{aria} class="{class}">{icon}<span class="truncate">{title}</span></a>"##,
            aria = if is_current {
                r#" aria-current="page""#
            } else {
                ""
            },
            class = if is_current { &on } else { &off },
            icon = icon(icon_name, 13, 1.75, "shrink-0 opacity-75"),
            title = escape(title),
        );
    }
    output.push_str("</div>");
}

/// The sidebar of pages, with `current` marked.
pub fn sidebar(current: &str, settings_group: Option<&str>) -> String {
    let mut output = String::from(
        r#"<nav aria-label="Browser pages" class="sc-scroll-quiet flex w-52 shrink-0 flex-col overflow-y-auto border-r border-border bg-bg p-2.5 text-sm [scrollbar-width:thin] max-[720px]:w-14 max-[720px]:px-2">"#,
    );
    for (label, section) in NAV {
        output.push_str(r#"<div class="flex shrink-0 flex-col gap-px">"#);
        if let Some(label) = label {
            let _ = write!(
                output,
                r#"<h2 class="px-2 pt-4 pb-1.5 text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase max-[720px]:sr-only">{label}</h2>"#
            );
        }
        for id in *section {
            if let Some(page) = page_info(id) {
                nav_link(&mut output, page, current, settings_group);
            }
        }
        output.push_str("</div>");
    }
    output.push_str(r#"<div class="mt-auto flex shrink-0 flex-col gap-px pt-3.5">"#);
    for id in NAV_ADVANCED {
        if let Some(page) = page_info(id) {
            nav_link(&mut output, page, current, settings_group);
        }
    }
    output.push_str("</div></nav>");
    output
}

/// How a page is drawn: its theme as Settings forces it (or the system's), and its accent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look<'a> {
    pub theme: Option<&'a str>,
    pub accent: Option<&'a str>,
}

fn document(title: &str, look: Look, extra_css: &str, body: &str) -> String {
    let theme = look
        .theme
        .map(|theme| format!(r#" data-theme="{}""#, escape(theme)))
        .unwrap_or_default();
    let accent = escape(look.accent.unwrap_or("teal"));
    format!(
        r#"<!doctype html><html lang="en"{theme} data-accent="{accent}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>{css}{extra_css}</style></head><body><div id="root">{body}</div><script>{SCRIPT}</script></body></html>"#,
        title = escape(title),
        css = internal_styles(),
    )
}

/// A whole page in the original's frame: the sidebar and the page's column. `content` is markup.
pub fn framed_page(
    page: &PageInfo,
    look: Look,
    settings_group: Option<&str>,
    content: &str,
    extra_css: &str,
) -> String {
    let heading = if page.bare {
        String::new()
    } else {
        format!(
            r#"<h1 class="text-display leading-[1.1] font-semibold tracking-[-0.035em] max-[720px]:text-xl">{}</h1>"#,
            escape(page.title)
        )
    };
    let width = if page.wide { "max-w-264" } else { "max-w-180" };
    // A steady gutter, so a page doesn't shift sideways when it's long enough to scroll.
    let body = format!(
        r#"<div class="flex h-full">{nav}<main class="sc-scroll-quiet min-w-0 flex-1 overflow-y-auto [scrollbar-gutter:stable] [scrollbar-width:thin]"><div class="{column}">{heading}{content}</div></main></div>"#,
        nav = sidebar(page.id, settings_group),
        column = cx(&[
            "mx-auto flex flex-col gap-6 px-10 py-10 max-[720px]:px-5 max-[720px]:py-6",
            width
        ]),
    );
    document(page.title, look, extra_css, &body)
}

/// A page with no frame, such as the new tab page, drawn with the same stylesheet and script.
pub fn bare_document(title: &str, look: Look, extra_css: &str, body: &str) -> String {
    document(title, look, extra_css, body)
}

/// What a sidebar page not yet in the Rust build shows.
pub fn not_ported(page: &PageInfo) -> String {
    crate::web_ui::empty_state(
        page.icon,
        &format!("{} isn't in this build yet", page.title),
        "This page is still being brought over from the previous version of scTerra.",
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_marks_the_open_page_and_keeps_the_original_order() {
        let nav = sidebar("history", None);
        let order = [
            "settings",
            "history",
            "bookmarks",
            "downloads",
            "reading",
            "highlights",
            "watching",
            "archive",
            "assistant",
            "briefs",
            "ai",
            "focus",
            "blocker",
            "passwords",
            "tasks",
            "flags",
        ];
        let mut at = 0;
        for id in order {
            let found = nav[at..]
                .find(&format!(r#"href="sc://{id}/""#))
                .unwrap_or_else(|| panic!("{id} out of order"));
            at += found + 1;
        }
        assert!(nav.contains(r#"href="sc://history/" aria-label="History" title="History" aria-current="page" class="flex h-8 shrink-0 items-center gap-2.5 rounded-md px-2 transition-colors bg-surface-active font-medium text-text""#));
        assert!(!nav.contains("sc://vpn/"));
        assert!(!nav.contains("data-settings-group"));
    }

    #[test]
    fn settings_lists_its_pages_under_it() {
        let nav = sidebar("settings", Some("privacy"));
        assert!(nav.contains(r#"class="flex h-8 shrink-0 items-center gap-2.5 rounded-md px-2 transition-colors font-medium text-text hover:bg-surface-hover""#));
        assert_eq!(
            nav.matches("data-settings-group=").count(),
            SETTINGS_GROUPS.len()
        );
        assert!(nav.contains(r##"href="#privacy" data-settings-group="privacy""##));
        let privacy = nav.find(r#"data-settings-group="privacy""#).unwrap();
        assert!(
            nav[privacy..]
                .split('>')
                .next()
                .unwrap()
                .contains(r#"aria-current="page""#)
        );
    }

    #[test]
    fn framed_pages_have_headings_unless_bare() {
        let history = framed_page(
            page_info("history").unwrap(),
            Look {
                theme: Some("dark"),
                accent: None,
            },
            None,
            "<p>x</p>",
            "",
        );
        assert!(history.contains(r#"<html lang="en" data-theme="dark" data-accent="teal">"#));
        assert!(history.contains("<title>History</title>"));
        assert!(history.contains(">History</h1>"));
        assert!(history.contains("max-w-180"));
        let focus = framed_page(page_info("focus").unwrap(), Look::default(), None, "", "");
        assert!(!focus.contains("</h1>"));
        assert!(focus.contains("max-w-264"));
    }
}
