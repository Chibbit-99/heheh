//! Pure text and metadata for Settings navigation and search.

use percent_encoding::percent_decode_str;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Presentation key from the original; this module does not load icons.
    pub icon: &'static str,
}

pub const SETTINGS_GROUPS: [SettingsGroup; 12] = [
    SettingsGroup {
        id: "browsing",
        title: "General",
        description: "How scTerra starts, how pages open, downloads and spelling.",
        icon: "SlidersHorizontal",
    },
    SettingsGroup {
        id: "appearance",
        title: "Appearance",
        description: "Theme, colours, page zoom and the new tab page.",
        icon: "Palette",
    },
    SettingsGroup {
        id: "tabs",
        title: "Tabs and bookmarks",
        description: "Where tabs sit, how they behave, the bookmarks bar and the toolbar.",
        icon: "PanelsTopLeft",
    },
    SettingsGroup {
        id: "search",
        title: "Search",
        description: "The search engine, address bar suggestions and search keywords.",
        icon: "Search",
    },
    SettingsGroup {
        id: "privacy",
        title: "Privacy and security",
        description: "Tracking protection, clearing your data, and what scTerra sends.",
        icon: "Shield",
    },
    SettingsGroup {
        id: "sites",
        title: "Site permissions",
        description: "What sites may do: notifications, pop-ups, camera, location and more.",
        icon: "Globe",
    },
    SettingsGroup {
        id: "performance",
        title: "Performance",
        description: "Memory, sleeping tabs and Performance Mode.",
        icon: "Gauge",
    },
    SettingsGroup {
        id: "ai",
        title: "AI",
        description: "The assistant, how it replies, and translation.",
        icon: "Bot",
    },
    SettingsGroup {
        id: "extensions",
        title: "Extensions and apps",
        description: "Chrome extensions, sites installed as apps, and mini apps.",
        icon: "Puzzle",
    },
    SettingsGroup {
        id: "data",
        title: "Your data",
        description: "Sync, importing from another browser, profiles and backups.",
        icon: "Database",
    },
    SettingsGroup {
        id: "keyboard",
        title: "Keyboard shortcuts",
        description: "Every shortcut, and your own for any of them.",
        icon: "Keyboard",
    },
    SettingsGroup {
        id: "about",
        title: "About",
        description: "Version, updates and what’s new.",
        icon: "Info",
    },
];

/// Select the category from a URL fragment (with or without the leading '#').
/// A subsection may follow a slash. Unknown or malformed fragments use General.
pub fn settings_group(fragment: &str) -> &'static SettingsGroup {
    let fragment = fragment.strip_prefix('#').unwrap_or(fragment);
    if !well_formed_percent_encoding(fragment) {
        return &SETTINGS_GROUPS[0];
    }
    let Ok(decoded) = percent_decode_str(fragment).decode_utf8() else {
        return &SETTINGS_GROUPS[0];
    };
    let id = decoded.split('/').next().unwrap_or_default().to_lowercase();
    SETTINGS_GROUPS
        .iter()
        .find(|group| group.id == id.as_str())
        .unwrap_or(&SETTINGS_GROUPS[0])
}

fn well_formed_percent_encoding(fragment: &str) -> bool {
    let mut bytes = fragment.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%'
            && !matches!((bytes.next(), bytes.next()), (Some(a), Some(b))
                if a.is_ascii_hexdigit() && b.is_ascii_hexdigit())
        {
            return false;
        }
    }
    true
}

fn js_whitespace(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

/// Settings search is case insensitive and splits on JavaScript whitespace.
pub fn search_words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Match all normalized query words as substrings, in any order.
pub fn holds(words: &[String], text: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let haystack = text.to_lowercase();
    words.iter().all(|word| haystack.contains(word.as_str()))
}

/// Row search context. Only visible plain-text hints are included, as in the
/// original. Category descriptions and section descriptions are not searched.
#[derive(Clone, Copy, Debug, Default)]
pub struct SettingSearchRow<'a> {
    pub group_title: &'a str,
    pub section_title: &'a str,
    pub section_keywords: &'a str,
    pub label: &'a str,
    pub hint: Option<&'a str>,
    pub keywords: &'a str,
}

impl SettingSearchRow<'_> {
    pub fn matches(self, words: &[String]) -> bool {
        if words.is_empty() {
            return true;
        }
        holds(
            words,
            &[
                self.group_title,
                self.section_title,
                self.section_keywords,
                self.label,
                self.hint.unwrap_or_default(),
                self.keywords,
            ]
            .join(" "),
        )
    }
}
