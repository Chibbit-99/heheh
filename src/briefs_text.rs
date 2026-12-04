//! Local plain-text formats for saved Briefs. No scheduling, network, or model calls.
use regex::Regex;
use std::sync::LazyLock;

const MAX_BRIEF_TEXT_UNITS: usize = 40_000;
const MAX_BRIEF_TOPIC_UNITS: usize = 500;
pub const MAX_BRIEF_FOLLOW: usize = 120;
pub const DEFAULT_BRIEF_PREVIEW_UNITS: usize = 240;
const WHITE: &str =
    r"[\t-\r \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
const CITATION_BODY: &str = r"\[[0-9]+(?::[^\]]*)?\]";
static CITATION: LazyLock<Regex> = LazyLock::new(|| pattern(CITATION_BODY));
static PADDED_CITATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"{WHITE}*{CITATION_BODY}")));
static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[([^\]]+)\]\([^)]*\)"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"^{WHITE}*#{{1,6}}{WHITE}+([^\r\n\u{{2028}}\u{{2029}}]*)"
    ))
});
static BULLET: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^{WHITE}*[-*+]{WHITE}+")));
static NUMBER_OR_BULLET: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"^{WHITE}*(?:[-*+]|[0-9]+\.){WHITE}+")));
static PREVIEW_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"^{WHITE}*(?:[-*+]|[0-9]+\.|#{{1,6}}){WHITE}+")));
static EXTRA_LINES: LazyLock<Regex> = LazyLock::new(|| pattern(r"\n{3,}"));
static HORIZONTAL_SPACE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[ \t]+"));
static ASKING_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?i-u:(?:please )?(?:can you |could you )?",
        r"(?:research|find(?: me)?|look up|search(?: for)?|summari[sz]e|give me|",
        r"tell me about|get(?: me)?|brief me on|what'?s|what is|what are)",
        r" (?:on |about )?(?:the )?)"
    ))
});
fn pattern(s: &str) -> Regex {
    Regex::new(s).expect("static Briefs text pattern")
}
fn js_whitespace(ch: char) -> bool {
    matches!(ch,'\u{0009}'..='\u{000D}'|' '|'\u{00A0}'|'\u{1680}'|'\u{2000}'..='\u{200A}'|
        '\u{2028}'|'\u{2029}'|'\u{202F}'|'\u{205F}'|'\u{3000}'|'\u{FEFF}')
}
fn trim(text: &str) -> &str {
    text.trim_matches(js_whitespace)
}
fn flatten(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for word in text.split(js_whitespace).filter(|s| !s.is_empty()) {
        if !result.is_empty() {
            result.push(' ');
        }
        result.push_str(word);
    }
    result
}
fn prefix_units(text: &str, mut limit: usize) -> &str {
    for (offset, ch) in text.char_indices() {
        let Some(left) = limit.checked_sub(ch.len_utf16()) else {
            return &text[..offset];
        };
        limit = left;
    }
    text
}
// Emulate JavaScript's multiline ^ with all four line terminators.
fn replace_line_prefixes(text: &str, rule: &Regex, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    let mut skip_until = 0;
    let starts = std::iter::once(0).chain(text.char_indices().filter_map(|(i, c)| {
        matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}').then_some(i + c.len_utf8())
    }));
    for offset in starts {
        if offset < cursor || offset < skip_until {
            continue;
        }
        let suffix = &text[offset..];
        if let Some(m) = rule.captures(suffix) {
            out.push_str(&text[cursor..offset]);
            m.expand(replacement, &mut out);
            cursor = offset + m.get(0).expect("whole match").end();
        } else {
            skip_until = offset + suffix.find(|c| !js_whitespace(c)).unwrap_or(suffix.len());
        }
    }
    out.push_str(&text[cursor..]);
    out
}
fn strip_marks(text: &str, marks: &str) -> String {
    text.chars().filter(|&c| !marks.contains(c)).collect()
}
pub fn brief_plain_text(markdown: &str) -> String {
    let text = PADDED_CITATION.replace_all(prefix_units(markdown, MAX_BRIEF_TEXT_UNITS), "");
    let text = LINK.replace_all(&text, "$1");
    let text = replace_line_prefixes(&text, &HEADING, "$1");
    let text = replace_line_prefixes(&text, &BULLET, "• ");
    let text = strip_marks(&text, "*_\u{0060}>");
    trim(&EXTRA_LINES.replace_all(&text, "\n\n")).to_owned()
}
pub fn speech_text(markdown: &str) -> String {
    let text = PADDED_CITATION.replace_all(prefix_units(markdown, MAX_BRIEF_TEXT_UNITS), "");
    let text = LINK.replace_all(&text, "$1");
    let text = replace_line_prefixes(&text, &HEADING, "${1}.");
    let text = replace_line_prefixes(&text, &NUMBER_OR_BULLET, "");
    let text = strip_marks(&text, "*_\u{0060}>#|");
    trim(&HORIZONTAL_SPACE.replace_all(&text, " ")).to_owned()
}
pub fn brief_query(topic: &str) -> String {
    let topic = prefix_units(topic, MAX_BRIEF_TOPIC_UNITS);
    let collapsed = flatten(topic);
    let query = ASKING_WORDS.replace(&collapsed, "");
    let cleaned = query.trim_end_matches(['.', '?', '!']);
    if cleaned.is_empty() {
        trim(topic).to_owned()
    } else {
        cleaned.to_owned()
    }
}
pub fn brief_title(topic: &str) -> String {
    let query = brief_query(topic);
    let Some(first) = query.chars().next() else {
        return query;
    };
    let mut title = String::with_capacity(query.len());
    if first.len_utf16() == 1 {
        title.extend(first.to_uppercase());
    } else {
        title.push(first);
    }
    title.push_str(&query[first.len_utf8()..]);
    if title.encode_utf16().count() > 60 {
        format!(
            "{}…",
            prefix_units(&title, 57).trim_end_matches(js_whitespace)
        )
    } else {
        title
    }
}
pub fn brief_preview(markdown: &str, max: usize) -> String {
    let text = PADDED_CITATION.replace_all(prefix_units(markdown, MAX_BRIEF_TEXT_UNITS), "");
    let text = replace_line_prefixes(&text, &PREVIEW_PREFIX, "");
    let text = strip_marks(&text, "*_\u{0060}>#");
    prefix_units(&flatten(&text), max).to_owned()
}
pub fn clean_follow(text: &str) -> String {
    let text = CITATION.replace_all(prefix_units(text, MAX_BRIEF_TEXT_UNITS), " ");
    prefix_units(&flatten(&text), MAX_BRIEF_FOLLOW).to_owned()
}

/// Extract up to five distinct site hosts from typed URLs and host names.
pub fn brief_sites(typed: &str) -> Vec<String> {
    let mut hosts = Vec::new();
    for part in typed.split(|c| js_whitespace(c) || c == ',' || c == ';') {
        let lower = trim(part).to_lowercase();
        let without_scheme = match lower.find("://") {
            Some(index) if index > 0 && lower[..index].bytes().all(|b| b.is_ascii_lowercase()) => {
                &lower[index + 3..]
            }
            _ => &lower,
        };
        let without_www = without_scheme
            .strip_prefix("www.")
            .unwrap_or(without_scheme);
        let host = without_www.split(['/', '?', '#']).next().unwrap_or("");
        // Mirrors the reference HOST expression, including its 4–100 character bound.
        let labels: Vec<_> = host.split('.').collect();
        let valid_label = |label: &str| {
            let bytes = label.as_bytes();
            !bytes.is_empty()
                && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
                && (bytes[bytes.len() - 1].is_ascii_lowercase()
                    || bytes[bytes.len() - 1].is_ascii_digit())
                && bytes
                    .iter()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
        };
        if (4..=100).contains(&host.len())
            && labels.len() >= 2
            && labels[..labels.len() - 1]
                .iter()
                .all(|label| valid_label(label))
            && labels
                .last()
                .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_lowercase()))
            && !hosts.iter().any(|old| old == host)
        {
            hosts.push(host.to_owned());
            if hosts.len() == 5 {
                break;
            }
        }
    }
    hosts
}
