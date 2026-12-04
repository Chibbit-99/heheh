//! Match internal search results and propose ranges without rewriting text.
//! The view separately handles scrolling, timers, and drawing the marks.

use std::cell::OnceCell;
use std::ops::Range;
use std::time::Duration;

pub const HIGHLIGHT_NAME: &str = "sc-found";
pub const SHOWN_FOR: Duration = Duration::from_secs(4);
pub const MAX_RANGES: usize = 200;
pub const MARK_FOUND_CSS: &str = "::highlight(sc-found) { background-color: color-mix(in oklch, var(--sc-group-yellow, #eab308) 40%, transparent); color: inherit; }";

pub fn split_find_words(query: &str) -> Vec<&str> {
    query
        .split_whitespace()
        .filter(|word| !word.is_empty())
        .collect()
}

/// Builds a self-contained CSS Custom Highlight API script matching
/// `markFound.ts` and `AssistantPage.tsx`'s `?find=` URL cleanup.
pub fn mark_found_script(item_selector: &str, words: &[&str]) -> Option<String> {
    let clean_words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| !word.is_empty())
        .collect();
    if item_selector.trim().is_empty() || clean_words.is_empty() {
        return None;
    }
    let selector_json = serde_json::to_string(item_selector).ok()?;
    let words_json = serde_json::to_string(&clean_words).ok()?;
    let name_json = serde_json::to_string(HIGHLIGHT_NAME).ok()?;
    let shown_ms = SHOWN_FOR.as_millis();
    Some(format!(
        r#"(() => {{
  try {{
    const wanted = {words_json}.map((w) => w.toLowerCase()).filter(Boolean);
    if (!wanted.length) return false;
    let item;
    for (const candidate of document.querySelectorAll({selector_json})) {{
      const text = (candidate.textContent ?? '').toLowerCase();
      if (wanted.every((w) => text.includes(w))) {{ item = candidate; break; }}
    }}
    if (!item) return false;
    item.scrollIntoView({{ block: 'center' }});
    if (typeof CSS !== 'undefined' && CSS.highlights && typeof Highlight !== 'undefined') {{
      const ranges = [];
      const walker = document.createTreeWalker(item, NodeFilter.SHOW_TEXT);
      for (let node = walker.nextNode(); node && ranges.length < {MAX_RANGES}; node = walker.nextNode()) {{
        const text = (node.textContent ?? '').toLowerCase();
        for (const word of wanted) {{
          for (let at = 0; (at = text.indexOf(word, at)) !== -1 && ranges.length < {MAX_RANGES}; at += word.length) {{
            if (at + word.length > node.length) break;
            const range = new Range();
            range.setStart(node, at);
            range.setEnd(node, at + word.length);
            ranges.push(range);
          }}
        }}
      }}
      if (ranges.length) {{
        const highlight = new Highlight(...ranges);
        CSS.highlights.set({name_json}, highlight);
        setTimeout(() => {{
          if (CSS.highlights.get({name_json}) === highlight) CSS.highlights.delete({name_json});
        }}, {shown_ms});
      }}
    }}
    const url = new URL(location.href);
    if (url.searchParams.has('find')) {{
      url.searchParams.delete('find');
      history.replaceState(null, '', url.toString());
    }}
    return true;
  }} catch {{ return false; }}
}})()"#
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRange {
    /// Index of the text node in the selected item's document order.
    pub node_index: usize,
    /// Offsets into the original text node, in UTF-16 code units.
    pub utf16: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundItem {
    pub item_index: usize,
    pub ranges: Vec<TextRange>,
}

/// Selects the first item whose concatenated text contains all nonempty
/// words, then marks only full matches within individual text nodes. A term
/// spanning nodes can therefore select an item without contributing a range.
pub fn mark_found(items: &[&[&str]], words: &[&str]) -> Option<FoundItem> {
    let wanted = words
        .iter()
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect::<Vec<_>>();
    if wanted.is_empty() {
        return None;
    }

    let item_index = items.iter().position(|nodes| {
        let text = match **nodes {
            [node] => node.to_lowercase(),
            _ => nodes.concat().to_lowercase(),
        };
        wanted.iter().all(|word| text.contains(word))
    })?;

    let mut ranges = Vec::new();
    'nodes: for (node_index, node) in items[item_index].iter().enumerate() {
        let lowered = node.to_lowercase();
        let ascii = node.is_ascii();
        let offsets = OnceCell::new();
        for word in &wanted {
            for (start, matched) in lowered.match_indices(word) {
                let end = start + matched.len();
                let utf16 = if ascii {
                    Some(start..end)
                } else {
                    offsets
                        .get_or_init(|| LowercaseOffsets::new(node))
                        .range(start, end)
                };
                if let Some(utf16) = utf16 {
                    ranges.push(TextRange { node_index, utf16 });
                    if ranges.len() == MAX_RANGES {
                        break 'nodes;
                    }
                }
            }
        }
    }
    Some(FoundItem { item_index, ranges })
}

struct LowercaseOffsets {
    // End of each original scalar in lowered UTF-8 and original UTF-16.
    ends: Vec<(usize, usize)>,
}

impl LowercaseOffsets {
    fn new(text: &str) -> Self {
        let mut lowered_end = 0;
        let mut source_end = 0;
        let ends = text
            .chars()
            .map(|ch| {
                // Unicode's contextual lowercase (final sigma) does not
                // change the byte length relative to char::to_lowercase.
                lowered_end += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
                source_end += ch.len_utf16();
                (lowered_end, source_end)
            })
            .collect();
        Self { ends }
    }

    fn range(&self, start: usize, end: usize) -> Option<Range<usize>> {
        let first = self.ends.partition_point(|&(lowered, _)| lowered <= start);
        let last = self.ends.partition_point(|&(lowered, _)| lowered < end);
        let original_start = if first == 0 {
            0
        } else {
            self.ends.get(first - 1)?.1
        };
        // If a match covers part of a lowercase expansion (İ -> i + dot),
        // mark that entire source scalar, not the adjacent source text.
        Some(original_start..self.ends.get(last)?.1)
    }
}
