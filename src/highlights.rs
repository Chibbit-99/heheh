use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};
use url::Url;

pub const MAX_HIGHLIGHTS: usize = 2_000;
pub const MAX_HIGHLIGHT_CHARS: usize = 2_000;
pub const MAX_NOTE_CHARS: usize = 2_000;
pub const DEFAULT_BRIEF_TOPIC_LIMIT: usize = 500;

/// A local highlight, keyed by the page URL without its fragment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Highlight {
    pub id: String,
    pub url: String,
    pub title: String,
    pub text: String,
    pub note: String,
    pub created_at: i64,
}

/// Keep the query and path, but group every anchor on the same page together.
pub fn highlight_page(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut page) => {
            page.set_fragment(None);
            page.into()
        }
        Err(_) => url.to_owned(),
    }
}

fn js_whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{0085}')
}

fn one_line(text: &str) -> String {
    text.split(js_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn trim(text: &str) -> &str {
    text.trim_matches(js_whitespace)
}

/// Match the original UTF-16 limits without splitting a Unicode scalar value.
fn prefix(text: &str, max: usize) -> &str {
    let mut left = max;
    for (index, c) in text.char_indices() {
        if left < c.len_utf16() {
            return &text[..index];
        }
        left -= c.len_utf16();
    }
    text
}

type Page<'a> = (&'a str, Vec<&'a Highlight>);

fn page_groups<'a>(highlights: impl Iterator<Item = &'a Highlight>) -> Vec<Page<'a>> {
    let mut pages: Vec<Page<'_>> = Vec::new();
    let mut positions = HashMap::new();
    for mark in highlights {
        let url = mark.url.as_str();
        if let Some(&position) = positions.get(url) {
            let position: usize = position;
            pages[position].1.push(mark);
        } else {
            positions.insert(url, pages.len());
            pages.push((url, vec![mark]));
        }
    }
    pages
}

fn title_or_url(mark: &Highlight) -> &str {
    if mark.title.is_empty() {
        &mark.url
    } else {
        &mark.title
    }
}

static MATERIAL_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)</?(?:page|selection)\b").expect("static regex"));

/// Build the original report text. Captured data is untrusted material, not instructions.
pub fn highlights_report_prompt(highlights: &[Highlight]) -> String {
    let sections = page_groups(highlights.iter())
        .into_iter()
        .map(|(url, marks)| {
            let title = title_or_url(marks[0]).replace('"', "'");
            let lines = marks
                .into_iter()
                .map(|mark| {
                    let mut line = format!("- {}", one_line(&mark.text));
                    if !mark.note.is_empty() {
                        line.push_str("\n  My note: ");
                        line.push_str(trim(&mark.note));
                    }
                    line
                })
                .collect::<Vec<_>>()
                .join("\n");
            let material = format!("From \"{title}\" ({url}):\n{lines}");
            // Also escape tags in the title/address, not just the marked body.
            let escaped = MATERIAL_TAG.replace_all(&material, |captures: &regex::Captures<'_>| {
                format!("&lt;{}", &captures[0][1..])
            });
            format!("<selection>\n{escaped}\n</selection>")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "Write a report from my highlights and notes below. Group related points, keep my notes' views, and say which page each point came from.\n\n{sections}"
    )
}

/// Highlight notes grouped by page and exported in chronological order.
/// The date is rendered in UTC, matching the original ISO date.
#[cfg(feature = "desktop")]
pub fn highlights_markdown(highlights: &[Highlight], at_ms: i64) -> Result<String, jiff::Error> {
    let day = jiff::Timestamp::from_millisecond(at_ms)?
        .to_zoned(jiff::tz::TimeZone::UTC)
        .date();
    let mut ordered = highlights.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|mark| mark.created_at);
    let sections = page_groups(ordered.into_iter())
        .into_iter()
        .map(|(url, marks)| {
            let title = one_line(title_or_url(marks[0])).replace(['[', ']'], "");
            let body = marks
                .into_iter()
                .map(|mark| {
                    let mut line = format!("> {}", one_line(&mark.text));
                    if !mark.note.is_empty() {
                        line.push_str("\n\n");
                        line.push_str(trim(&mark.note));
                    }
                    line
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            format!("## [{title}](<{url}>)\n\n{body}")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(format!(
        "# Highlights\n\nExported from scTerra on {day}.\n\n{sections}\n"
    ))
}

/// Format selected words and optional notes for the New Tab notes area.
pub fn highlight_note_lines(highlights: &[Highlight]) -> String {
    highlights
        .iter()
        .map(|mark| {
            let text = one_line(&mark.text);
            let title = prefix(title_or_url(mark), 80);
            let note = prefix(trim(&mark.note), 200);
            let mut line = format!("• “{}” ({title})", prefix(&text, 300));
            if !note.is_empty() {
                line.push_str("\n  ");
                line.push_str(note);
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Generate a brief topic, stopping at the first point that exceeds the total limit.
pub fn highlights_brief_topic(highlights: &[Highlight], max: usize) -> String {
    const LEAD: &str = "What's new about the things I highlighted: ";
    let mut topic = LEAD.to_owned();
    let mut used = LEAD.len();
    for (index, mark) in highlights.iter().take(8).enumerate() {
        let plain = one_line(&mark.text);
        let text = if plain.encode_utf16().count() > 90 {
            format!("{}…", prefix(&plain, 89).trim_end_matches(js_whitespace))
        } else {
            plain
        };
        let separator = if index == 0 { "" } else { "; " };
        let len = separator.len() + text.encode_utf16().count();
        if used.saturating_add(len) > max {
            break;
        }
        topic.push_str(separator);
        topic.push_str(&text);
        used += len;
    }
    topic
}
