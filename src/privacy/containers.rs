use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Container {
    pub id: &'static str,
    pub name: &'static str,
    pub hue: u16,
}

pub const CONTAINERS: [Container; 4] = [
    Container {
        id: "personal",
        name: "Personal",
        hue: 240,
    },
    Container {
        id: "work",
        name: "Work",
        hue: 40,
    },
    Container {
        id: "shopping",
        name: "Shopping",
        hue: 330,
    },
    Container {
        id: "banking",
        name: "Banking",
        hue: 150,
    },
];

pub fn container_partition(id: &str) -> String {
    format!("persist:container-{id}")
}

pub const TOOLBAR_ITEMS: [(&str, &str); 4] = [
    ("assistant", "Assistant"),
    ("reader", "Reader view"),
    ("bookmark", "Bookmark star"),
    ("protection", "Tracking protection"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolbarSlot {
    Back,
    Forward,
    Reload,
    Home,
    Omnibox,
    Split,
    Downloads,
    Passwords,
    Extensions,
}

pub const TOOLBAR_SLOTS: [ToolbarSlot; 9] = [
    ToolbarSlot::Back,
    ToolbarSlot::Forward,
    ToolbarSlot::Reload,
    ToolbarSlot::Home,
    ToolbarSlot::Omnibox,
    ToolbarSlot::Split,
    ToolbarSlot::Downloads,
    ToolbarSlot::Passwords,
    ToolbarSlot::Extensions,
];

pub fn is_toolbar_order(order: &[ToolbarSlot]) -> bool {
    let unique: HashSet<_> = order.iter().collect();
    unique.len() == order.len()
}

pub fn full_toolbar_order(order: &[ToolbarSlot]) -> Vec<ToolbarSlot> {
    let mut full = order.to_vec();
    for (index, slot) in TOOLBAR_SLOTS.into_iter().enumerate() {
        if !full.contains(&slot) {
            let previous = TOOLBAR_SLOTS[..index]
                .iter()
                .rev()
                .find_map(|one| full.iter().position(|existing| existing == one));
            full.insert(previous.map_or(0, |position| position + 1), slot);
        }
    }
    full
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserFlag {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub fun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub new_tab: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExtensionDisplay {
    Panel,
    Window,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionSummary {
    pub display: ExtensionDisplay,
    pub unpinned: Vec<String>,
    pub panel_on_click: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPanelState {
    pub extension_id: String,
    pub name: String,
}

pub const SIDE_PANEL_CHANNEL: &str = "scb:side-panel";
pub const SIDE_PANEL_EVENT: &str = "scb:side-panel-event";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSource {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportResult {
    pub bookmarks: u64,
    pub history: u64,
}

pub const BROWSER_FLAGS: [BrowserFlag; 17] = [
    BrowserFlag {
        id: "no-gpu",
        name: "Turn off hardware acceleration",
        description: "Try this if pages flicker or the window draws incorrectly.",
        fun: false,
    },
    BrowserFlag {
        id: "no-smooth-scrolling",
        name: "Turn off smooth scrolling",
        description: "Pages jump when scrolled instead of gliding.",
        fun: false,
    },
    BrowserFlag {
        id: "force-dark-pages",
        name: "Force dark pages",
        description: "Darkens websites that have no dark theme of their own, keeping pictures and video as they are.",
        fun: false,
    },
    BrowserFlag {
        id: "site-colours",
        name: "Site colours",
        description: "The toolbar takes on a tint of the colour each website asks for.",
        fun: true,
    },
    BrowserFlag {
        id: "day-cycle",
        name: "Accent follows the sun",
        description: "The accent colour drifts through the day, from indigo nights to a warm dusk.",
        fun: true,
    },
    BrowserFlag {
        id: "aurora",
        name: "Aurora new tab",
        description: "Slow northern lights behind a new tab, when it has no colour or picture of its own.",
        fun: true,
    },
    BrowserFlag {
        id: "retro-screen",
        name: "Retro screen",
        description: "Faint scanlines and darker corners on scTerra’s own screens, like an old monitor.",
        fun: true,
    },
    BrowserFlag {
        id: "wobbly-tabs",
        name: "Wobbly tabs",
        description: "Tabs give a little wiggle when the pointer lands on them.",
        fun: true,
    },
    BrowserFlag {
        id: "clicky-keys",
        name: "Clicky address bar",
        description: "Typing in the address bar sounds like a mechanical keyboard.",
        fun: true,
    },
    BrowserFlag {
        id: "download-sparkles",
        name: "Download sparkles",
        description: "A small burst from the downloads button when a download finishes.",
        fun: true,
    },
    BrowserFlag {
        id: "snowfall",
        name: "Snowfall",
        description: "Gentle snow drifts down behind a new tab.",
        fun: true,
    },
    BrowserFlag {
        id: "starry-night",
        name: "Starry night",
        description: "Twinkling stars behind a new tab, when it has no picture of its own.",
        fun: true,
    },
    BrowserFlag {
        id: "rainbow-loading",
        name: "Rainbow loading",
        description: "Loading tabs spin through every colour.",
        fun: true,
    },
    BrowserFlag {
        id: "disco-accent",
        name: "Disco accent",
        description: "The accent colour slowly cycles through the rainbow.",
        fun: true,
    },
    BrowserFlag {
        id: "neon-address-bar",
        name: "Neon address bar",
        description: "The address bar glows in the accent colour while you type.",
        fun: true,
    },
    BrowserFlag {
        id: "squishy-buttons",
        name: "Squishy buttons",
        description: "Buttons squash a little when pressed.",
        fun: true,
    },
    BrowserFlag {
        id: "typewriter",
        name: "Typewriter",
        description: "scTerra’s own screens use a monospaced typewriter font.",
        fun: true,
    },
];
