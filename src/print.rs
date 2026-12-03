//! Shared print-dialog data and page-range parsing. No printer or file I/O.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_DESTINATION_UNITS: usize = 512;
pub const MAX_PAGE_RANGE_UNITS: usize = 200;
pub const MAX_COPIES: u8 = 99;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterChoice {
    pub name: String,
    pub display_name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintChoice {
    /// An installed printer's name, or "pdf".
    pub destination: String,
    pub pages: String,
    pub copies: u8,
    pub landscape: bool,
    pub color: bool,
    pub two_sided: bool,
}

pub const DEFAULT_PRINT: PrintChoice = PrintChoice {
    destination: String::new(),
    pages: String::new(),
    copies: 1,
    landscape: false,
    color: true,
    two_sided: false,
};

impl Default for PrintChoice {
    fn default() -> Self {
        DEFAULT_PRINT
    }
}

/// Validate untrusted choice JSON before converting it into the native model.
pub fn print_choice_from_value(value: &Value) -> Option<PrintChoice> {
    let choice = value.as_object()?;
    let destination = choice.get("destination")?.as_str()?;
    let pages = choice.get("pages")?.as_str()?;
    let copies = choice.get("copies")?.as_f64()?;
    if destination.encode_utf16().count() > MAX_DESTINATION_UNITS
        || pages.encode_utf16().count() > MAX_PAGE_RANGE_UNITS
        || !(1.0..=f64::from(MAX_COPIES)).contains(&copies)
        || copies.fract() != 0.0
    {
        return None;
    }
    Some(PrintChoice {
        destination: destination.into(),
        pages: pages.into(),
        copies: copies as u8,
        landscape: choice.get("landscape")?.as_bool()?,
        color: choice.get("color")?.as_bool()?,
        two_sided: choice.get("twoSided")?.as_bool()?,
    })
}

pub fn is_print_choice(value: &Value) -> bool {
    print_choice_from_value(value).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRange {
    pub from: u32,
    pub to: u32,
}

fn trim(text: &str) -> &str {
    // ECMAScript's whitespace set has a BOM, but excludes U+0085.
    text.trim_matches(|ch: char| ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}'))
}

fn page_number(text: &str) -> Option<u32> {
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// Read one-based page ranges in the person's input order. Empty covers every page.
pub fn parse_page_ranges(text: &str, page_count: u32) -> Option<Vec<PageRange>> {
    let text = trim(text);
    if text.is_empty() {
        return Some(vec![PageRange {
            from: 1,
            to: page_count,
        }]);
    }
    text.split(',')
        .map(|part| {
            let part = trim(part);
            let (from, to) = match part.split_once('-') {
                Some((first, last)) => (page_number(trim(first))?, page_number(trim(last))?),
                None => {
                    let page = page_number(part)?;
                    (page, page)
                }
            };
            (from >= 1 && from <= to && to <= page_count).then_some(PageRange { from, to })
        })
        .collect()
}

/// Yield the covered pages in ascending order, each once. Merging intervals
/// first avoids materializing every page in a very large range.
pub fn pages_in(ranges: &[PageRange]) -> impl Iterator<Item = u32> {
    let mut sorted: Vec<_> = ranges
        .iter()
        .copied()
        .filter(|range| range.from <= range.to)
        .collect();
    sorted.sort_unstable_by_key(|range| range.from);
    let mut merged: Vec<PageRange> = Vec::with_capacity(sorted.len());
    for range in sorted {
        if let Some(last) = merged
            .last_mut()
            .filter(|last| range.from <= last.to.saturating_add(1))
        {
            last.to = last.to.max(range.to);
        } else {
            merged.push(range);
        }
    }
    merged.into_iter().flat_map(|range| range.from..=range.to)
}
