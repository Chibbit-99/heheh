use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, VecDeque},
};

pub type TabId = u64;
pub const POPUP_GRACE_MS: u64 = 5_000;
pub const MAX_BLOCKED_POPUPS: usize = 5;
pub const MAX_TREE_DEPTH: u8 = 3;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabState {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub short_title: Option<String>,
    pub favicon_url: Option<String>,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_sleeping: bool,
    pub zoom_percent: u16,
    pub blocked_count: usize,
    pub container: Option<String>,
    pub group: Option<String>,
    pub workspace: String,
    pub pinned: bool,
    pub audible: bool,
    pub muted: bool,
    pub media: Option<Playback>,
    pub media_speed: Option<f64>,
    pub media_at: Option<i64>,
    pub parent_id: Option<TabId>,
    pub depth: u8,
    pub collapsed: bool,
    pub blocked_popups: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabsSnapshot {
    pub tabs: Vec<TabState>,
    pub active_id: Option<TabId>,
    pub split_ids: Vec<TabId>,
    pub split_ratio: f64,
    pub split_linked: bool,
    pub dev_tools_width: i32,
    pub workspaces: Vec<super::schedule::Workspace>,
    pub active_workspace: String,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct TreeFolds {
    pub hidden: HashSet<TabId>,
    pub parents: HashSet<TabId>,
    pub counts: HashMap<TabId, usize>,
}

pub fn tree_folds(tabs: &[TabState]) -> TreeFolds {
    let mut folds = TreeFolds::default();
    let mut folder = None;
    for (i, tab) in tabs.iter().enumerate() {
        if let Some((id, _)) = folder.filter(|&(_, depth)| tab.depth > depth) {
            folds.hidden.insert(tab.id);
            *folds.counts.entry(id).or_default() += 1;
        } else {
            folder = None;
        }
        if tabs.get(i + 1).is_some_and(|next| next.depth > tab.depth) {
            folds.parents.insert(tab.id);
            if tab.collapsed && folder.is_none() {
                folder = Some((tab.id, tab.depth));
            }
        }
    }
    folds
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct PageRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub const SPLIT_GAP: i32 = 6;
pub const DEVTOOLS_BAR: i32 = 30;
pub const SPLIT_MIN: f64 = 0.2;
pub const SPLIT_MAX: f64 = 0.8;
pub const SPLIT_STANDARD: f64 = 0.5;
pub const SPLIT_PAIRS_KEPT: usize = 60;
pub const SPLIT_PAD: i32 = 6;
pub const SPLIT_BAR: i32 = 32;
pub const SPLIT_RADIUS: i32 = 10;

pub fn clamp_split_ratio(ratio: f64) -> f64 {
    ratio.clamp(SPLIT_MIN, SPLIT_MAX)
}
pub fn split_left_width(width: i32, ratio: f64) -> i32 {
    (f64::from(width - SPLIT_GAP) * ratio).floor() as i32
}
pub fn split_room(width: i32) -> i32 {
    (width - 2 * SPLIT_PAD - SPLIT_GAP).max(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPane {
    pub card: PageRect,
    pub page: PageRect,
}

pub fn split_panes(area: PageRect, ratio: f64) -> [SplitPane; 2] {
    let room = split_room(area.width);
    let left_width = (f64::from(room) * ratio).floor() as i32;
    let height = (area.height - 2 * SPLIT_PAD).max(0);
    let pane = |x, width: i32| {
        let y = area.y + SPLIT_PAD;
        SplitPane {
            card: PageRect {
                x,
                y,
                width,
                height,
            },
            page: PageRect {
                x: x + 1,
                y: y + SPLIT_BAR,
                width: (width - 2).max(0),
                height: (height - SPLIT_BAR - 1).max(0),
            },
        }
    };
    let left = area.x + SPLIT_PAD;
    [
        pane(left, left_width),
        pane(left + left_width + SPLIT_GAP, room - left_width),
    ]
}

/// Stored in insertion order so updating a pair makes it the newest entry.
/// Serialized as the original `split:pairs` object. Deserialization also accepts
/// the sequence emitted by earlier Rust versions, so existing profiles migrate.
#[derive(Clone, Debug, Default)]
pub struct SplitRatios(VecDeque<(String, serde_json::Value)>);

impl Serialize for SplitRatios {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, ratio) in &self.0 {
            map.serialize_entry(key, ratio)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for SplitRatios {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RatiosVisitor;
        impl<'de> serde::de::Visitor<'de> for RatiosVisitor {
            type Value = SplitRatios;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a split-pair object or a legacy list of pairs")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut entries: VecDeque<(String, serde_json::Value)> = VecDeque::new();
                while let Some((key, value)) = map.next_entry::<String, serde_json::Value>()? {
                    if let Some((_, old)) =
                        entries.iter_mut().find(|(existing, _)| *existing == key)
                    {
                        *old = value;
                    } else {
                        entries.push_back((key, value));
                    }
                }
                Ok(SplitRatios(entries))
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut entries = VecDeque::new();
                while let Some(entry) = seq.next_element::<(String, serde_json::Value)>()? {
                    entries.push_back(entry);
                }
                Ok(SplitRatios(entries))
            }
        }
        deserializer.deserialize_any(RatiosVisitor)
    }
}

impl SplitRatios {
    pub fn get(&self, left: &str, right: &str) -> Option<f64> {
        let find = |key| {
            self.0
                .iter()
                .find(|(stored, _)| *stored == key)
                .and_then(|(_, ratio)| ratio.as_f64())
                .filter(|ratio| ratio.is_finite())
        };
        find(format!("{left} {right}"))
            .or_else(|| find(format!("{right} {left}")).map(|ratio| 1.0 - ratio))
            .map(clamp_split_ratio)
    }

    pub fn insert(&mut self, left: &str, right: &str, ratio: f64) {
        if !ratio.is_finite() {
            return;
        }
        let key = format!("{left} {right}");
        let swapped = format!("{right} {left}");
        self.0
            .retain(|(stored, _)| *stored != key && *stored != swapped);
        self.0
            .push_back((key, serde_json::Value::from(clamp_split_ratio(ratio))));
        while self.0.len() > SPLIT_PAIRS_KEPT {
            self.0.pop_front();
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct TabSearchRow {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub favicon_url: Option<String>,
    pub is_loading: bool,
    pub pinned: bool,
    pub audible: bool,
    pub muted: bool,
    pub workspace_name: Option<String>,
    pub last_active_at: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TabTextMatch {
    pub id: TabId,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
    pub count: usize,
}

pub const MIN_TAB_TEXT_QUERY: usize = 3;
pub const MAX_TAB_TEXT_QUERY: usize = 200;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TabGroupColour {
    Blue,
    Green,
    Yellow,
    Red,
    Purple,
    Grey,
}
pub const TAB_GROUP_COLOURS: [TabGroupColour; 6] = [
    TabGroupColour::Blue,
    TabGroupColour::Green,
    TabGroupColour::Yellow,
    TabGroupColour::Red,
    TabGroupColour::Purple,
    TabGroupColour::Grey,
];
impl TabGroupColour {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Green => "Green",
            Self::Yellow => "Yellow",
            Self::Red => "Red",
            Self::Purple => "Purple",
            Self::Grey => "Grey",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PutAwayKind {
    Closed,
    Archived,
    Snoozed,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PutAwayTab {
    pub key: String,
    pub kind: PutAwayKind,
    pub title: String,
    pub url: String,
}
pub const PUT_AWAY_LIMIT: usize = 6;

// ECMAScript's /\s/ includes BOM but excludes U+0085, unlike Rust's
// split_whitespace. Use the original set for searches and Markdown titles.
fn js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn match_put_away<'a>(query: &str, rows: &'a [PutAwayTab]) -> Vec<&'a PutAwayTab> {
    let query = query.to_lowercase();
    let words = query
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    if words.is_empty() {
        return Vec::new();
    }
    rows.iter()
        .filter(|row| {
            let text = format!("{} {}", row.title, row.url).to_lowercase();
            words.iter().all(|word| text.contains(*word))
        })
        .take(PUT_AWAY_LIMIT)
        .collect()
}

pub fn match_tabs<'a>(query: &str, rows: &'a [TabSearchRow]) -> Vec<&'a TabSearchRow> {
    let query = query.to_lowercase();
    let words = query
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    let mut found = rows
        .iter()
        .filter(|row| {
            let text = format!(
                "{} {} {}",
                row.title,
                row.url,
                row.workspace_name.as_deref().unwrap_or_default()
            )
            .to_lowercase();
            words.iter().all(|word| text.contains(*word))
        })
        .collect::<Vec<_>>();
    found.sort_by_key(|row| Reverse(row.last_active_at));
    found
}

pub struct CleanupInput {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub last_active_at: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupRow {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub reason: String,
}
pub const DAY_MS: i64 = 86_400_000;
pub const STALE_TAB_DAYS: i64 = 7;

pub fn suggest_cleanup(tabs: &[CleanupInput], active: Option<TabId>, now: i64) -> Vec<CleanupRow> {
    let mut newest = HashMap::<&str, &CleanupInput>::new();
    for tab in tabs {
        if newest.get(tab.url.as_str()).is_none_or(|kept| {
            Some(tab.id) == active
                || (Some(kept.id) != active && tab.last_active_at > kept.last_active_at)
        }) {
            newest.insert(&tab.url, tab);
        }
    }
    tabs.iter()
        .filter(|tab| Some(tab.id) != active)
        .filter_map(|tab| {
            let days = now.saturating_sub(tab.last_active_at).div_euclid(DAY_MS);
            let reason = if newest[tab.url.as_str()].id != tab.id {
                "Open twice".into()
            } else if days >= STALE_TAB_DAYS {
                format!("Not opened for {days} days")
            } else {
                return None;
            };
            let title = if tab.title.is_empty() {
                &tab.url
            } else {
                &tab.title
            };
            Some(CleanupRow {
                id: tab.id,
                title: title.clone(),
                url: tab.url.clone(),
                reason,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Playback {
    Playing,
    Paused,
}
pub const MEDIA_SPEEDS: [f64; 9] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
pub const PAUSED_SHOWN_MS: i64 = 1_800_000;

pub fn now_playing_tab<'a>(
    tabs: &'a [TabState],
    on_screen: &[TabId],
    now: i64,
) -> Option<&'a TabState> {
    let away = || tabs.iter().filter(|tab| !on_screen.contains(&tab.id));
    away()
        .find(|tab| tab.media == Some(Playback::Playing))
        .or_else(|| {
            away()
                .filter(|tab| {
                    tab.media == Some(Playback::Paused)
                        && now.saturating_sub(tab.media_at.unwrap_or(now)) < PAUSED_SHOWN_MS
                })
                .max_by_key(|tab| tab.media_at.unwrap_or_default())
        })
}

pub fn links_markdown(links: &[(&str, &str)]) -> String {
    if let [(_, url)] = links {
        return (*url).into();
    }
    links
        .iter()
        .map(|(title, url)| {
            let title = title
                .split(js_whitespace)
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let title = title
                .replace('\\', "\\\\")
                .replace('[', "\\[")
                .replace(']', "\\]");
            let url = url
                .replace(' ', "%20")
                .replace('(', "%28")
                .replace(')', "%29")
                .replace('<', "%3C")
                .replace('>', "%3E");
            format!("- [{title}]({url})")
        })
        .collect::<Vec<_>>()
        .join("\n")
}
