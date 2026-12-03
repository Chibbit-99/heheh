use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetId {
    Greeting,
    Clock,
    Search,
    Ai,
    Shortcuts,
    Bookmarks,
    Notes,
    Calendar,
    Downloads,
    Reading,
    Watching,
    Briefs,
    Focus,
    Privacy,
}

pub const WIDGETS: &[(WidgetId, &str)] = &[
    (WidgetId::Greeting, "Greeting"),
    (WidgetId::Clock, "Clock"),
    (WidgetId::Search, "Search"),
    (WidgetId::Ai, "Quick AI"),
    (WidgetId::Shortcuts, "Shortcuts"),
    (WidgetId::Bookmarks, "Bookmarks"),
    (WidgetId::Notes, "Notes"),
    (WidgetId::Calendar, "Calendar"),
    (WidgetId::Downloads, "Recent downloads"),
    (WidgetId::Reading, "Reading list"),
    (WidgetId::Watching, "Watched pages"),
    (WidgetId::Briefs, "AI Briefs"),
    (WidgetId::Focus, "Focus timer"),
    (WidgetId::Privacy, "Privacy this week"),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetTime {
    #[default]
    Always,
    Morning,
    Day,
    Evening,
}

impl WidgetTime {
    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::Morning => "Mornings",
            Self::Day => "Daytime",
            Self::Evening => "Evenings",
        }
    }

    pub fn shown_at(self, hour: u8) -> bool {
        match self {
            Self::Always => true,
            Self::Morning => (5..12).contains(&hour),
            Self::Day => (12..18).contains(&hour),
            Self::Evening => hour < 5 || (18..24).contains(&hour),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetSize {
    Full,
    Half,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub id: WidgetId,
    pub size: WidgetSize,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_when"
    )]
    pub when: Option<WidgetTime>,
}

fn optional_when<'de, D: serde::Deserializer<'de>>(
    source: D,
) -> Result<Option<WidgetTime>, D::Error> {
    WidgetTime::deserialize(source).map(Some)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    None,
    Color,
    Image,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Center,
    Top,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    Narrow,
    Wide,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTabConfig {
    pub widgets: Vec<Widget>,
    pub background: Background,
    pub color: String,
    pub image_version: u64,
    pub dim: u8,
    pub blur: u8,
    pub clock24: bool,
    pub clock_seconds: bool,
    pub name: String,
    pub align: Align,
    pub width: Width,
    pub links: Vec<Link>,
    pub top_sites: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_sites: Vec<String>,
    pub notes: String,
}

pub const MAX_HIDDEN_SITES: usize = 100;
pub const MAX_LINKS: usize = 12;
pub const MAX_NOTES_LENGTH: usize = 8000;
pub const MAX_BACKGROUND_BYTES: usize = 25 * 1024 * 1024;

impl Default for NewTabConfig {
    fn default() -> Self {
        Self {
            widgets: [
                WidgetId::Clock,
                WidgetId::Search,
                WidgetId::Ai,
                WidgetId::Shortcuts,
            ]
            .into_iter()
            .map(|id| Widget {
                id,
                size: WidgetSize::Full,
                when: None,
            })
            .collect(),
            background: Background::None,
            color: "#2f3b45".into(),
            image_version: 0,
            dim: 25,
            blur: 0,
            clock24: false,
            clock_seconds: false,
            name: String::new(),
            align: Align::Center,
            width: Width::Narrow,
            links: Vec::new(),
            top_sites: true,
            hidden_sites: Vec::new(),
            notes: String::new(),
        }
    }
}

impl NewTabConfig {
    pub fn from_settings(value: serde_json::Value) -> Option<Self> {
        if !value.is_object() {
            return None;
        }
        let config: Self = serde_json::from_value(value).ok()?;
        config.valid().then_some(config)
    }

    pub fn valid(&self) -> bool {
        let mut seen = HashSet::new();
        self.widgets.iter().all(|widget| seen.insert(widget.id))
            && rgb(&self.color).is_some()
            && self.image_version < (1_u64 << 53)
            && self.dim <= 80
            && self.blur <= 24
            && utf16_len(&self.name) <= 40
            && self.links.len() <= MAX_LINKS
            && self.links.iter().all(|link| {
                let scheme = link.url.get(..8).unwrap_or(&link.url).to_ascii_lowercase();
                utf16_len(&link.title) <= 80
                    && utf16_len(&link.url) <= 2048
                    && (scheme.starts_with("https://") || scheme.starts_with("http://"))
            })
            && self.hidden_sites.len() <= MAX_HIDDEN_SITES
            && self.hidden_sites.iter().all(|url| utf16_len(url) <= 2048)
            && utf16_len(&self.notes) <= MAX_NOTES_LENGTH
    }
}

fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}

pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        return Some("image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF8") {
        return Some("image/gif");
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    if matches!(bytes.get(4..12), Some(b"ftypavif" | b"ftypavis")) {
        return Some("image/avif");
    }
    None
}

fn rgb(color: &str) -> Option<[u8; 3]> {
    let hexdigits = color.strip_prefix('#')?;
    if hexdigits.len() != 6 || !hexdigits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hexdigits, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

pub fn is_dark_color(color: &str) -> bool {
    rgb(color).is_some_and(|[r, g, b]| {
        0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b) < 140.0
    })
}
