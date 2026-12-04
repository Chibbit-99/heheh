pub mod app_links;
pub mod blocker;
pub mod certificates;
pub mod containers;
pub mod cookie_banners;
#[cfg(feature = "desktop")]
pub mod notification_renderer;
pub mod permissions;
pub mod secrets;
pub mod service;
pub mod site_ai_tweak;
pub mod site_content;
pub mod site_notifications;
pub mod stats;
pub mod totp;

pub use crate::{site_font, site_tweaks};
pub use blocker::{BlockerConfig, BlockerState};
pub use permissions::PermissionStore;
pub use service::PrivacySettings;
pub use site_content::{SiteContentBlock, SiteContentRules, site_blocks};
pub use site_tweaks::site_of;

use std::net::{Ipv4Addr, Ipv6Addr};

use url::Url;

pub fn is_local_host(hostname: &str) -> bool {
    let hostname = hostname.trim_matches(['[', ']']).to_ascii_lowercase();
    if !hostname.contains(['.', ':'])
        || [".local", ".localhost", ".internal", ".lan"]
            .iter()
            .any(|suffix| hostname.ends_with(suffix))
    {
        return true;
    }
    if let Ok(ip) = hostname.parse::<Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local();
    }
    hostname.parse::<Ipv6Addr>().is_ok_and(|ip| {
        ip.is_loopback()
            || ip.is_unique_local()
            || ip.is_unicast_link_local()
            || ip
                .to_ipv4_mapped()
                .is_some_and(|ip| ip.is_loopback() || ip.is_private() || ip.is_link_local())
    })
}

pub fn https_upgrade(address: &str) -> Option<String> {
    let mut url = Url::parse(address).ok()?;
    if url.scheme() != "http" || is_local_host(url.host_str()?) {
        return None;
    }
    url.set_scheme("https").ok()?;
    Some(url.into())
}

pub const ACCENTS: &[(&str, &str)] = &[
    ("teal", "scSpace teal"),
    ("ember", "Ember"),
    ("ocean", "Ocean"),
    ("forest", "Forest"),
    ("iris", "Iris"),
    ("rose", "Rose"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteCommand {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: Option<&'static str>,
}

pub fn match_commands(query: &str, commands: &[PaletteCommand]) -> Vec<PaletteCommand> {
    let query = query.to_lowercase();
    commands
        .iter()
        .copied()
        .filter(|command| {
            let label = command.label.to_lowercase();
            query.split_whitespace().all(|word| label.contains(word))
        })
        .collect()
}

pub fn shortcut_label(shortcut: &str, platform: &str) -> String {
    if platform != "darwin" {
        return shortcut.to_owned();
    }
    shortcut
        .split(' ')
        .map(|word| match word {
            "Ctrl" => "⌘",
            "Alt" => "⌥",
            "Shift" => "⇧",
            word => word,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub const PALETTE_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        id: "new-tab",
        label: "New tab",
        shortcut: Some("Ctrl T"),
    },
    PaletteCommand {
        id: "private-window",
        label: "New private window",
        shortcut: Some("Ctrl Shift N"),
    },
    PaletteCommand {
        id: "reopen-tab",
        label: "Reopen closed tab",
        shortcut: Some("Ctrl Shift T"),
    },
    PaletteCommand {
        id: "find",
        label: "Find in page",
        shortcut: Some("Ctrl F"),
    },
    PaletteCommand {
        id: "bookmark",
        label: "Bookmark this page",
        shortcut: Some("Ctrl D"),
    },
    PaletteCommand {
        id: "bookmark-all-tabs",
        label: "Bookmark all tabs in a new folder",
        shortcut: Some("Ctrl Shift D"),
    },
    PaletteCommand {
        id: "bookmarks-bar",
        label: "Show or hide bookmarks bar",
        shortcut: Some("Ctrl Shift B"),
    },
    PaletteCommand {
        id: "reader",
        label: "Reader view",
        shortcut: Some("F9"),
    },
    PaletteCommand {
        id: "read-aloud",
        label: "Read this page aloud",
        shortcut: None,
    },
    PaletteCommand {
        id: "focus-mode",
        label: "Turn Focus Mode on or off",
        shortcut: None,
    },
    PaletteCommand {
        id: "focus-15",
        label: "Focus for 15 minutes",
        shortcut: None,
    },
    PaletteCommand {
        id: "focus-25",
        label: "Focus for 25 minutes",
        shortcut: None,
    },
    PaletteCommand {
        id: "focus-50",
        label: "Focus for 50 minutes",
        shortcut: None,
    },
    PaletteCommand {
        id: "study-timer",
        label: "Focus timer",
        shortcut: None,
    },
    PaletteCommand {
        id: "study-toggle",
        label: "Start or stop the focus timer",
        shortcut: None,
    },
    PaletteCommand {
        id: "study-session",
        label: "Start a focus countdown (rounds with breaks, like Pomodoro)",
        shortcut: None,
    },
    PaletteCommand {
        id: "performance-mode",
        label: "Turn Performance Mode on or off",
        shortcut: None,
    },
    PaletteCommand {
        id: "site-blocker",
        label: "Site blocker",
        shortcut: None,
    },
    PaletteCommand {
        id: "passwords",
        label: "Passwords",
        shortcut: None,
    },
    PaletteCommand {
        id: "fill-password",
        label: "Fill a saved password",
        shortcut: Some("Ctrl Shift L"),
    },
    PaletteCommand {
        id: "assistant",
        label: "Open assistant",
        shortcut: Some("Ctrl Shift A"),
    },
    PaletteCommand {
        id: "summarise",
        label: "Summarise this page",
        shortcut: None,
    },
    PaletteCommand {
        id: "translate",
        label: "Translate this page",
        shortcut: None,
    },
    PaletteCommand {
        id: "organise-tabs",
        label: "Organise tabs into groups",
        shortcut: None,
    },
    PaletteCommand {
        id: "cleanup-tabs",
        label: "Clean up tabs",
        shortcut: None,
    },
    PaletteCommand {
        id: "tidy-titles",
        label: "Tidy tab titles with AI",
        shortcut: None,
    },
    PaletteCommand {
        id: "new-workspace",
        label: "New workspace",
        shortcut: None,
    },
    PaletteCommand {
        id: "ungroup-tabs",
        label: "Remove tab groups",
        shortcut: None,
    },
    PaletteCommand {
        id: "vertical-tabs",
        label: "Switch tab layout",
        shortcut: None,
    },
    PaletteCommand {
        id: "split",
        label: "Split view with the next tab",
        shortcut: None,
    },
    PaletteCommand {
        id: "new-window",
        label: "New window",
        shortcut: Some("Ctrl N"),
    },
    PaletteCommand {
        id: "install-app",
        label: "Install this site as an app",
        shortcut: None,
    },
    PaletteCommand {
        id: "task-manager",
        label: "Task Manager",
        shortcut: Some("Shift Esc"),
    },
    PaletteCommand {
        id: "link-hints",
        label: "Link hints: click links and buttons with the keyboard",
        shortcut: Some("Ctrl ."),
    },
    PaletteCommand {
        id: "qr-code",
        label: "QR code for this page",
        shortcut: None,
    },
    PaletteCommand {
        id: "open-file",
        label: "Open file",
        shortcut: Some("Ctrl O"),
    },
    PaletteCommand {
        id: "view-source",
        label: "View page source",
        shortcut: Some("Ctrl U"),
    },
    PaletteCommand {
        id: "search-tabs",
        label: "Search tabs",
        shortcut: Some("Ctrl Shift E"),
    },
    PaletteCommand {
        id: "pin-tab",
        label: "Pin or unpin this tab",
        shortcut: None,
    },
    PaletteCommand {
        id: "mute-tab",
        label: "Mute or unmute this tab",
        shortcut: None,
    },
    PaletteCommand {
        id: "history",
        label: "History",
        shortcut: Some("Ctrl H"),
    },
    PaletteCommand {
        id: "bookmarks",
        label: "Bookmarks",
        shortcut: Some("Ctrl Shift O"),
    },
    PaletteCommand {
        id: "downloads",
        label: "Downloads",
        shortcut: Some("Ctrl J"),
    },
    PaletteCommand {
        id: "settings",
        label: "Settings",
        shortcut: Some("Ctrl ,"),
    },
    PaletteCommand {
        id: "ai-settings",
        label: "AI settings",
        shortcut: None,
    },
    PaletteCommand {
        id: "screenshot",
        label: "Take a screenshot of this page",
        shortcut: Some("Ctrl Shift S"),
    },
    PaletteCommand {
        id: "screenshot-markup",
        label: "Screenshot and mark up: boxes, arrows, blur",
        shortcut: None,
    },
    PaletteCommand {
        id: "notifications",
        label: "Notifications from sites, and Do not disturb",
        shortcut: None,
    },
    PaletteCommand {
        id: "ask-region",
        label: "Ask AI about part of the page",
        shortcut: None,
    },
    PaletteCommand {
        id: "hide-part",
        label: "Hide part of this page",
        shortcut: None,
    },
    PaletteCommand {
        id: "tweak-site",
        label: "Change how this site looks with AI",
        shortcut: None,
    },
    PaletteCommand {
        id: "recap",
        label: "Recap what I read yesterday",
        shortcut: None,
    },
    PaletteCommand {
        id: "recap-week",
        label: "Recap what I read this week",
        shortcut: None,
    },
    PaletteCommand {
        id: "add-to-sidebar",
        label: "Add this site to the sidebar",
        shortcut: None,
    },
    PaletteCommand {
        id: "watch-page",
        label: "Watch this page for changes",
        shortcut: None,
    },
    PaletteCommand {
        id: "reading-list-add",
        label: "Add this page to the reading list",
        shortcut: None,
    },
    PaletteCommand {
        id: "reading-list",
        label: "Reading list",
        shortcut: None,
    },
    PaletteCommand {
        id: "highlights",
        label: "Highlights",
        shortcut: None,
    },
    PaletteCommand {
        id: "watched-pages",
        label: "Watched pages",
        shortcut: None,
    },
    PaletteCommand {
        id: "ai-briefs",
        label: "AI Briefs",
        shortcut: None,
    },
    PaletteCommand {
        id: "research-tabs",
        label: "Research my open tabs into one report",
        shortcut: None,
    },
    PaletteCommand {
        id: "save-split",
        label: "Save this split view as a pair",
        shortcut: None,
    },
    PaletteCommand {
        id: "get-started",
        label: "Get started with scTerra",
        shortcut: None,
    },
    PaletteCommand {
        id: "archived-tabs",
        label: "Archived tabs",
        shortcut: None,
    },
    PaletteCommand {
        id: "reopen-group",
        label: "Reopen closed tab group",
        shortcut: None,
    },
    PaletteCommand {
        id: "forget-site",
        label: "Forget this site",
        shortcut: None,
    },
    PaletteCommand {
        id: "save-page",
        label: "Save page",
        shortcut: Some("Ctrl S"),
    },
    PaletteCommand {
        id: "clear-data",
        label: "Clear browsing data",
        shortcut: Some("Ctrl Shift Delete"),
    },
    PaletteCommand {
        id: "go-home",
        label: "Go to the home page",
        shortcut: Some("Alt Home"),
    },
    PaletteCommand {
        id: "close-duplicates",
        label: "Close duplicate tabs",
        shortcut: None,
    },
    PaletteCommand {
        id: "copy-tab-links",
        label: "Copy links of all tabs",
        shortcut: None,
    },
    PaletteCommand {
        id: "mute-site",
        label: "Mute or unmute this site in every tab",
        shortcut: None,
    },
    PaletteCommand {
        id: "move-tab-window",
        label: "Move this tab to a new window",
        shortcut: None,
    },
    PaletteCommand {
        id: "keyboard-shortcuts",
        label: "Keyboard shortcuts",
        shortcut: None,
    },
    PaletteCommand {
        id: "print",
        label: "Print",
        shortcut: Some("Ctrl P"),
    },
    PaletteCommand {
        id: "fullscreen",
        label: "Full screen",
        shortcut: Some("F11"),
    },
    PaletteCommand {
        id: "devtools",
        label: "Developer tools",
        shortcut: Some("F12"),
    },
];
