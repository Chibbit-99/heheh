//! Pure browser-chat title and search helpers over caller-provided text.
//! Callers supply browser chats only, newest first. This reads no records
//! and has no database, model, or UI integration.
use crate::reports::report::shown_message;

pub const CHAT_TITLE_UNITS: usize = 80;
pub const CHAT_SEARCH_MAX_WORDS: usize = 8;
pub const CHAT_SEARCH_MAX_CANDIDATES: usize = 200;
const CHAT_SEARCH_MIN_WORD_UNITS: usize = 2;

fn js_whitespace(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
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

/// Derive the saved title from the first visible user request (not an
/// assistant reply). A missing or empty request is titled "Chat".
pub fn browser_chat_title(first_user_request: Option<&str>) -> String {
    let Some(request) = first_user_request.filter(|request| !request.is_empty()) else {
        return "Chat".into();
    };
    let shown = shown_message(request);
    let mut normalized = String::new();
    for word in shown.split(js_whitespace).filter(|word| !word.is_empty()) {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(word);
    }
    prefix_units(&normalized, CHAT_TITLE_UNITS).to_owned()
}

/// An already-decoded browser chat. Only message contents are searchable;
/// not the ID, title, timestamps, or any backing-store JSON structure.
#[derive(Clone, Copy, Debug)]
pub struct BrowserChatText<'a> {
    pub id: &'a str,
    pub turn_contents: &'a [&'a str],
}

fn mask(chat: &BrowserChatText<'_>, words: &[&str], all: u16) -> u16 {
    let mut seen = 0;
    for &content in chat.turn_contents {
        let content = content.to_lowercase();
        for (index, &word) in words.iter().enumerate() {
            if seen & (1 << index) == 0 && content.contains(word) {
                seen |= 1 << index;
            }
        }
        if seen == all {
            break;
        }
    }
    seen
}

/// Search up to the first eight qualifying terms anywhere in the messages,
/// retaining newest-first input order. The first longest word supplies the
/// original prefilter; at most 200 texts with that term are considered.
/// Unlike SQL's raw JSON/ASCII prefilter, matching uses decoded Unicode text.
pub fn search_browser_chats<'a>(query: &str, chats: &[BrowserChatText<'a>]) -> Vec<&'a str> {
    let normalized = query.to_lowercase();
    let words: Vec<_> = normalized
        .split(js_whitespace)
        .filter(|word| word.encode_utf16().count() >= CHAT_SEARCH_MIN_WORD_UNITS)
        .take(CHAT_SEARCH_MAX_WORDS)
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let longest = (1..words.len()).fold(0, |first, next| {
        if words[next].encode_utf16().count() > words[first].encode_utf16().count() {
            next
        } else {
            first
        }
    });
    let prefilter = 1u16 << longest;
    let all = (1u16 << words.len()) - 1;
    let mut candidates = 0;
    let mut found = Vec::new();
    for chat in chats {
        let seen = mask(chat, &words, all);
        if seen & prefilter == 0 {
            continue;
        }
        candidates += 1;
        if seen == all {
            found.push(chat.id);
        }
        if candidates == CHAT_SEARCH_MAX_CANDIDATES {
            break;
        }
    }
    found
}
