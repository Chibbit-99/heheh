//! Pure matching over visible text already supplied by the caller.
//! This module does not read pages, inspect tabs, or execute browser scripts.

use crate::tab_tools::tabs::{MAX_TAB_TEXT_QUERY, MIN_TAB_TEXT_QUERY, TabId, TabTextMatch};

pub const MAX_TAB_TEXT_UNITS: usize = 500_000;
const MAX_MATCHES: usize = 99;
const BEFORE_UNITS: usize = 48;
const AFTER_UNITS: usize = 72;

fn js_whitespace(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

fn tidy(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut white = false;
    for ch in text.chars() {
        if js_whitespace(ch) {
            if !white {
                result.push(' ');
                white = true;
            }
        } else {
            result.push(ch);
            white = false;
        }
    }
    result
}

fn prefix_units(text: &str, mut units: usize) -> &str {
    for (offset, ch) in text.char_indices() {
        let Some(left) = units.checked_sub(ch.len_utf16()) else {
            return &text[..offset];
        };
        units = left;
    }
    text
}

fn suffix_units(text: &str, mut units: usize) -> &str {
    let mut start = text.len();
    for (offset, ch) in text.char_indices().rev() {
        let Some(left) = units.checked_sub(ch.len_utf16()) else {
            break;
        };
        units = left;
        start = offset;
    }
    &text[start..]
}

// Lowercase search offsets refer to the transformed text. Map them back to
// source bytes so expansions (like İ -> i + combining dot) cannot shift or
// break a snippet. The contextual Greek sigma mapping has the same width
// as its non-contextual form, so per-scalar lowercase widths still align.
fn original_bounds(text: &str, first: usize, end: usize) -> Option<(usize, usize)> {
    if text.is_ascii() {
        return Some((first, end));
    }
    let mut lower_end = 0;
    let mut start = None;
    for (offset, ch) in text.char_indices() {
        lower_end += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if start.is_none() && first < lower_end {
            start = Some(offset);
        }
        if end <= lower_end {
            return Some((start?, offset + ch.len_utf8()));
        }
    }
    None
}

/// A first-hit snippet and count (capped at 99), or none for a short/missing
/// phrase. Query whitespace is collapsed as in the original; matching stays
/// literal against the source text and snippets collapse their own whitespace.
pub fn find_tab_text(id: TabId, text: &str, query: &str) -> Option<TabTextMatch> {
    // Stop reading large caller inputs; a query is at most 200 normalized
    // units, with extra raw room to account for whitespace before normalization.
    let query = tidy(prefix_units(query, MAX_TAB_TEXT_UNITS));
    let lower_query = query.trim_matches(' ').to_lowercase();
    let needle = prefix_units(&lower_query, MAX_TAB_TEXT_QUERY);
    if needle.encode_utf16().count() < MIN_TAB_TEXT_QUERY {
        return None;
    }
    let source = prefix_units(text, MAX_TAB_TEXT_UNITS);
    let lower_source = source.to_lowercase();
    let mut hits = lower_source.match_indices(needle).take(MAX_MATCHES);
    let (first, _) = hits.next()?;
    let count = 1 + hits.count();
    let (start, end) = original_bounds(source, first, first + needle.len())?;

    let left = suffix_units(&source[..start], BEFORE_UNITS);
    let right = prefix_units(&source[end..], AFTER_UNITS);
    let mut before = String::new();
    if left.len() < start {
        before.push('…');
    }
    before.push_str(tidy(left).trim_start_matches(' '));
    let mut after = tidy(right).trim_end_matches(' ').to_owned();
    if end + right.len() < text.len() {
        after.push('…');
    }
    Some(TabTextMatch {
        id,
        before,
        matched: tidy(&source[start..end]),
        after,
        count,
    })
}
