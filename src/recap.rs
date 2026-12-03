use std::sync::LazyLock;

use regex::Regex;

pub const MAX_RECAP_PAGES: usize = 120;
pub const MAX_RECAP_UNREAD: usize = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecapSpan {
    Yesterday,
    Week,
}

/// A history item already selected and approved by the caller.
#[derive(Clone, Copy, Debug)]
pub struct RecapVisit<'a> {
    pub title: &'a str,
    pub url: &'a str,
    pub last_visit: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct RecapReadingItem<'a> {
    pub title: &'a str,
    pub url: &'a str,
}

/// Local calendar boundaries represented as Unix milliseconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecapRange {
    pub after: i64,
    pub before: i64,
}

static MATERIAL_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)</?(?:page|selection)\b").expect("static regex"));

fn escape_material(text: &str) -> String {
    MATERIAL_TAG
        .replace_all(text, |captures: &regex::Captures<'_>| {
            format!("&lt;{}", &captures[0][1..])
        })
        .into_owned()
}

fn js_whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{0085}')
}

fn prefix_utf16(text: &str, limit: usize) -> &str {
    let mut remaining = limit;
    for (byte_index, character) in text.char_indices() {
        if remaining < character.len_utf16() {
            return &text[..byte_index];
        }
        remaining -= character.len_utf16();
    }
    text
}

fn page_label(title: &str, url: &str) -> String {
    let source = if title.is_empty() { url } else { title };
    let title = source
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let title = escape_material(&title);
    let address = escape_material(prefix_utf16(url, 160));
    format!("{} ({address})", prefix_utf16(&title, 120))
}

/// Format the bounded recap from values the caller has chosen. This never
/// obtains history, fetches pages, sends anything, or calls a model.
pub fn recap_prompt_with_clock(
    span: RecapSpan,
    visits: &[RecapVisit<'_>],
    unread: &[RecapReadingItem<'_>],
    local_time_label: impl Fn(i64) -> String,
) -> String {
    let (day, time, week_hint) = match span {
        RecapSpan::Yesterday => ("yesterday", "time", ""),
        RecapSpan::Week => (
            "over the past week",
            "day and time",
            " It covers a week, so group by theme across the days, and say which days each was busiest.",
        ),
    };
    let pages = visits
        .iter()
        .take(MAX_RECAP_PAGES)
        .map(|item| {
            format!(
                "{} {}",
                escape_material(&local_time_label(item.last_visit)),
                page_label(item.title, item.url)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let later = unread
        .iter()
        .take(MAX_RECAP_UNREAD)
        .map(|item| format!("- {}", page_label(item.title, item.url)))
        .collect::<Vec<_>>()
        .join("\n");
    let (later_hint, later_section) = if later.is_empty() {
        ("", String::new())
    } else {
        (
            ", including anything relevant from my unread reading list",
            format!("\n\nUnread reading list:\n{later}"),
        )
    };
    format!(
        "Recap what I was doing in my browser {day}, from the pages below ({time}, title, address).{week_hint} Group them into the few things I was working on or reading about, say in a line what each was, and link the two or three most useful pages of each as Markdown links. Then list what looks unfinished and worth picking up again{later_hint}. You only have titles and addresses, so say so rather than guessing at contents. Keep it short.\n\n<selection>\nPages:\n{pages}{later_section}\n</selection>"
    )
}

#[cfg(feature = "desktop")]
pub fn recap_prompt(
    span: RecapSpan,
    visits: &[RecapVisit<'_>],
    unread: &[RecapReadingItem<'_>],
) -> String {
    recap_prompt_in(span, visits, unread, &jiff::tz::TimeZone::system())
}

#[cfg(feature = "desktop")]
pub fn recap_prompt_in(
    span: RecapSpan,
    visits: &[RecapVisit<'_>],
    unread: &[RecapReadingItem<'_>],
    zone: &jiff::tz::TimeZone,
) -> String {
    use jiff::{Timestamp, civil::Weekday};
    recap_prompt_with_clock(span, visits, unread, |at| {
        let Ok(instant) = Timestamp::from_millisecond(at) else {
            return if span == RecapSpan::Week {
                "Invalid Date Invalid Date".to_owned()
            } else {
                "Invalid Date".to_owned()
            };
        };
        let local = instant.to_zoned(zone.clone());
        let prefix = if span == RecapSpan::Week {
            match local.weekday() {
                Weekday::Monday => "Mon ",
                Weekday::Tuesday => "Tue ",
                Weekday::Wednesday => "Wed ",
                Weekday::Thursday => "Thu ",
                Weekday::Friday => "Fri ",
                Weekday::Saturday => "Sat ",
                Weekday::Sunday => "Sun ",
            }
        } else {
            ""
        };
        format!("{prefix}{:02}:{:02}", local.hour(), local.minute())
    })
}

#[cfg(feature = "desktop")]
pub fn week_range(now: i64) -> Option<RecapRange> {
    recap_range_in(RecapSpan::Week, now, &jiff::tz::TimeZone::system())
}

#[cfg(feature = "desktop")]
pub fn yesterday_range(now: i64) -> Option<RecapRange> {
    recap_range_in(RecapSpan::Yesterday, now, &jiff::tz::TimeZone::system())
}

#[cfg(feature = "desktop")]
pub fn recap_range_in(span: RecapSpan, now: i64, zone: &jiff::tz::TimeZone) -> Option<RecapRange> {
    use jiff::{Span, Timestamp};

    let local = Timestamp::from_millisecond(now)
        .ok()?
        .to_zoned(zone.clone());
    // Resolve today's midnight before moving to the preceding local date,
    // exactly as Date.setHours() followed by Date.setDate() does.
    let midnight = zone.to_zoned(local.date().at(0, 0, 0, 0)).ok()?;
    let days = if span == RecapSpan::Week { 6 } else { 1 };
    let earlier = midnight
        .datetime()
        .checked_sub(Span::new().days(days))
        .ok()?;
    let after = zone.to_zoned(earlier).ok()?.timestamp().as_millisecond();
    let before = if span == RecapSpan::Week {
        now
    } else {
        midnight.timestamp().as_millisecond()
    };
    Some(RecapRange { after, before })
}
