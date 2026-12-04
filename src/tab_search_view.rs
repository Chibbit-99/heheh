//! Presentation model for `TabSearch.tsx` (`560×380` palette overlay).

use std::cmp::Reverse;
use std::collections::HashMap;

use crate::tab_tools::tabs::{
    MIN_TAB_TEXT_QUERY, PutAwayKind, PutAwayTab, TabId, TabSearchRow, TabTextMatch, match_put_away,
    match_tabs,
};

pub const PALETTE_WIDTH: i32 = 560;
pub const PALETTE_HEIGHT: i32 = 380;
pub const TAB_SEARCH_ROW_HEIGHT: i32 = 44;
pub const TEXT_DELAY_MS: u64 = 220;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundBadge {
    Muted,
    PlayingSound,
}

impl SoundBadge {
    pub const fn aria_label(self) -> &'static str {
        match self {
            Self::Muted => "Muted",
            Self::PlayingSound => "Playing sound",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabSearchAction {
    PickTab { id: TabId, find: Option<String> },
    ReopenPutAway { key: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabSearchItem<'a> {
    Tab {
        row: &'a TabSearchRow,
        selected: bool,
        sound: Option<SoundBadge>,
        close_label: String,
    },
    Text {
        row: &'a TabSearchRow,
        matched: &'a TabTextMatch,
        selected: bool,
        sound: Option<SoundBadge>,
        matches_badge: Option<String>,
    },
    Away {
        away: &'a PutAwayTab,
        selected: bool,
        aria_label: String,
        status_label: &'static str,
    },
}

impl TabSearchItem<'_> {
    pub fn action(&self, query: &str) -> TabSearchAction {
        match self {
            Self::Tab { row, .. } => TabSearchAction::PickTab {
                id: row.id,
                find: None,
            },
            Self::Text { row, .. } => TabSearchAction::PickTab {
                id: row.id,
                find: Some(query.trim().to_owned()),
            },
            Self::Away { away, .. } => TabSearchAction::ReopenPutAway {
                key: away.key.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabSearchView<'a> {
    pub dialog_label: &'static str,
    pub input_placeholder: &'static str,
    pub listbox_label: &'static str,
    pub width: i32,
    pub height: i32,
    pub selected_index: usize,
    pub first_text_index: Option<usize>,
    pub first_away_index: Option<usize>,
    pub empty_message: Option<&'static str>,
    pub items: Vec<TabSearchItem<'a>>,
}

pub const fn put_away_word(kind: PutAwayKind) -> &'static str {
    match kind {
        PutAwayKind::Closed => "Closed",
        PutAwayKind::Archived => "Archived",
        PutAwayKind::Snoozed => "Snoozed",
    }
}

fn sound_badge(row: &TabSearchRow) -> Option<SoundBadge> {
    if row.muted {
        Some(SoundBadge::Muted)
    } else if row.audible {
        Some(SoundBadge::PlayingSound)
    } else {
        None
    }
}

pub fn format_match_count(count: usize) -> Option<String> {
    if count <= 1 {
        None
    } else if count >= 99 {
        Some("99+ matches".into())
    } else {
        Some(format!("{count} matches"))
    }
}

pub fn step_selection(current: usize, total: usize, delta: isize) -> usize {
    if total == 0 {
        0
    } else {
        (current as isize + delta).rem_euclid(total as isize) as usize
    }
}

pub fn tab_search_view<'a>(
    query: &str,
    selected: usize,
    rows: &'a [TabSearchRow],
    text_matches: &'a [TabTextMatch],
    put_away: &'a [PutAwayTab],
) -> TabSearchView<'a> {
    let found = match_tabs(query, rows);
    let by_id: HashMap<TabId, &'a TabSearchRow> = rows.iter().map(|row| (row.id, row)).collect();

    let mut in_pages: Vec<(&'a TabSearchRow, &'a TabTextMatch)> = text_matches
        .iter()
        .filter_map(|matched| Some((*by_id.get(&matched.id)?, matched)))
        .collect();
    in_pages.sort_by_key(|(row, _)| Reverse(row.last_active_at));

    let away = match_put_away(query, put_away);
    let total = found.len() + in_pages.len() + away.len();
    let current = if total == 0 {
        0
    } else {
        selected.min(total - 1)
    };

    let first_text_index = (!in_pages.is_empty()).then_some(found.len());
    let first_away_index = (!away.is_empty()).then_some(found.len() + in_pages.len());

    let mut items = Vec::with_capacity(total);
    for row in found {
        let index = items.len();
        items.push(TabSearchItem::Tab {
            row,
            selected: index == current,
            sound: sound_badge(row),
            close_label: format!("Close {}", row.title),
        });
    }
    for (row, matched) in in_pages {
        let index = items.len();
        items.push(TabSearchItem::Text {
            row,
            matched,
            selected: index == current,
            sound: sound_badge(row),
            matches_badge: format_match_count(matched.count),
        });
    }
    for entry in away {
        let index = items.len();
        let word = put_away_word(entry.kind);
        let is_selected = index == current;
        items.push(TabSearchItem::Away {
            away: entry,
            selected: is_selected,
            aria_label: format!("{}, {}", entry.title, word.to_ascii_lowercase()),
            status_label: if is_selected { "Reopen" } else { word },
        });
    }

    let empty_message = items.is_empty().then(|| {
        if query.trim().encode_utf16().count() >= MIN_TAB_TEXT_QUERY {
            "No tab has those words."
        } else {
            "No matching tabs."
        }
    });

    TabSearchView {
        dialog_label: "Search tabs",
        input_placeholder: "Search tabs and the words in them",
        listbox_label: "Tabs",
        width: PALETTE_WIDTH,
        height: PALETTE_HEIGHT,
        selected_index: current,
        first_text_index,
        first_away_index,
        empty_message,
        items,
    }
}
