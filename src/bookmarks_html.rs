//! In-memory import/export helpers for Netscape-format bookmark files.
//! Parsing never loads, previews, or evaluates the supplied HTML.

use regex::{Captures, Regex};
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};
use std::sync::{Arc, LazyLock};
use url::Url;

pub const MAX_BOOKMARK_FILE_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_IMPORTED_BOOKMARKS: usize = 20_000;
pub const MAX_FOLDER_DEPTH: usize = 8;
const MAX_TITLE_UNITS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportBookmark<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub created_at: i64,
    pub group_id: Option<i64>,
    pub position: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportFolder<'a> {
    pub id: i64,
    pub name: &'a str,
    pub parent_id: Option<i64>,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    pub url: String,
    pub title: String,
    /// Shared so a long folder name is not duplicated across all its links.
    pub folder: Vec<Arc<str>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookmarkFileTooLarge;

impl fmt::Display for BookmarkFileTooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Bookmark file exceeds the 20 MiB import limit.")
    }
}

impl std::error::Error for BookmarkFileTooLarge {}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Entry<'a> {
    Folder(ExportFolder<'a>),
    Bookmark(ExportBookmark<'a>),
}

impl Entry<'_> {
    fn position(self) -> i64 {
        match self {
            Self::Folder(folder) => folder.position,
            Self::Bookmark(bookmark) => bookmark.position,
        }
    }
}

enum ExportAction<'a> {
    WriteEntry(Entry<'a>, usize),
    EndFolder(usize),
}

/// Preserve the shared item/folder order, and escape attributes and labels.
pub fn bookmarks_html(
    bookmarks: &[ExportBookmark<'_>],
    folders: &[ExportFolder<'_>],
    now: i64,
) -> String {
    let mut groups = HashMap::<Option<i64>, Vec<Entry<'_>>>::new();
    for &folder in folders {
        groups
            .entry(folder.parent_id)
            .or_default()
            .push(Entry::Folder(folder));
    }
    for &bookmark in bookmarks {
        groups
            .entry(bookmark.group_id)
            .or_default()
            .push(Entry::Bookmark(bookmark));
    }
    for entries in groups.values_mut() {
        entries.sort_by_key(|entry| entry.position());
    }

    let mut out = String::from(concat!(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n",
        "<!-- This is an automatically generated file.\n",
        "     It will be read and overwritten.\n",
        "     DO NOT EDIT! -->\n",
        "<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n",
        "<TITLE>Bookmarks</TITLE>\n",
        "<H1>Bookmarks</H1>\n",
        "<DL><p>\n",
    ));
    let seconds = now.div_euclid(1000);
    writeln!(
        out,
        "    <DT><H3 ADD_DATE=\"{seconds}\" LAST_MODIFIED=\"{seconds}\" PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>\n    <DL><p>"
    )
    .unwrap();

    let mut stack: Vec<_> = groups
        .remove(&None)
        .unwrap_or_default()
        .into_iter()
        .rev()
        .map(|entry| ExportAction::WriteEntry(entry, 2))
        .collect();
    let mut visited = HashSet::new();
    while let Some(action) = stack.pop() {
        match action {
            ExportAction::EndFolder(depth) => {
                writeln!(out, "{:width$}</DL><p>", "", width = depth * 4).unwrap();
            }
            ExportAction::WriteEntry(Entry::Folder(folder), depth) => {
                if !visited.insert(folder.id) {
                    continue;
                }
                let width = depth * 4;
                writeln!(
                    out,
                    "{:width$}<DT><H3 ADD_DATE=\"{seconds}\">{}</H3>\n{:width$}<DL><p>",
                    "",
                    escape(folder.name),
                    "",
                )
                .unwrap();
                stack.push(ExportAction::EndFolder(depth));
                for entry in groups
                    .remove(&Some(folder.id))
                    .unwrap_or_default()
                    .into_iter()
                    .rev()
                {
                    stack.push(ExportAction::WriteEntry(entry, depth + 1));
                }
            }
            ExportAction::WriteEntry(Entry::Bookmark(bookmark), depth) => {
                let title = if bookmark.title.is_empty() {
                    bookmark.url
                } else {
                    bookmark.title
                };
                writeln!(
                    out,
                    "{:width$}<DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>",
                    "",
                    escape(bookmark.url),
                    bookmark.created_at.div_euclid(1000),
                    escape(title),
                    width = depth * 4,
                )
                .unwrap();
            }
        }
    }
    out.push_str("    </DL><p>\n</DL><p>\n");
    out
}

static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<h3(?-u:\b)([^>]*)>(.*?)</h3>|<a(?-u:\b)([^>]*)>(.*?)</a>|(<dl(?-u:\b)[^>]*>)|</dl>"#).unwrap()
});
static MARKUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static ENTITIES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)&(#x[0-9a-f]+|#[0-9]+|[a-z]+);").unwrap());

fn js_whitespace(ch: char) -> bool {
    ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
}

fn trim(text: &str) -> &str {
    text.trim_matches(js_whitespace)
}

fn decode(text: &str) -> String {
    ENTITIES
        .replace_all(text, |capture: &Captures<'_>| {
            let name = capture[1].to_ascii_lowercase();
            if let Some(body) = name.strip_prefix('#') {
                let (digits, radix) = body.strip_prefix('x').map_or((body, 10), |hex| (hex, 16));
                if let Some(ch) = u32::from_str_radix(digits, radix)
                    .ok()
                    .filter(|&value| value != 0)
                    .and_then(char::from_u32)
                {
                    return ch.to_string();
                }
                return capture[0].to_owned();
            }
            match name.as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "nbsp" => " ",
                _ => &capture[0],
            }
            .to_owned()
        })
        .into_owned()
}

fn attribute(mut tag: &str, wanted: &str) -> Option<String> {
    // Parse actual attribute names only, even if some other quoted attribute
    // contains the word HREF. No HTML renderer or script evaluation is used.
    while !tag.is_empty() {
        tag = tag.trim_start_matches(js_whitespace);
        let name_end = tag
            .find(|ch| js_whitespace(ch) || ch == '=')
            .unwrap_or(tag.len());
        if name_end == 0 {
            tag = tag.strip_prefix('=').unwrap_or_default();
            continue;
        }
        let name = &tag[..name_end];
        tag = tag[name_end..].trim_start_matches(js_whitespace);
        let Some(after_equals) = tag.strip_prefix('=') else {
            continue;
        };
        tag = after_equals.trim_start_matches(js_whitespace);
        let attribute_value;
        if let Some(quote @ ('"' | '\'')) = tag.chars().next() {
            let value = &tag[1..];
            let end = value.find(quote)?;
            attribute_value = &value[..end];
            tag = &value[end + 1..];
        } else {
            let end = tag.find(js_whitespace).unwrap_or(tag.len());
            attribute_value = &tag[..end];
            tag = &tag[end..];
        }
        if name.eq_ignore_ascii_case(wanted) {
            return Some(decode(attribute_value));
        }
    }
    None
}

fn plain_label(text: &str) -> String {
    trim(&decode(&MARKUP.replace_all(text, ""))).to_owned()
}

fn limit_title(text: &mut String) {
    let mut remaining = MAX_TITLE_UNITS;
    for (index, ch) in text.char_indices() {
        if ch.len_utf16() > remaining {
            text.truncate(index);
            break;
        }
        remaining -= ch.len_utf16();
    }
}

fn is_web_url(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, _)| {
        (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
            && Url::parse(url).is_ok()
    })
}

/// Return only HTTP(S) bookmarks, in document order, with the toolbar wrapper flattened.
pub fn parse_bookmarks_html(html: &str) -> Result<Vec<ImportedBookmark>, BookmarkFileTooLarge> {
    if html.len() > MAX_BOOKMARK_FILE_BYTES {
        return Err(BookmarkFileTooLarge);
    }
    let mut found = Vec::new();
    // A frame remembers whether it added a name to the first eight folders.
    let mut frames = Vec::new();
    let mut folder: Vec<Arc<str>> = Vec::new();
    let mut pending = None;
    for token in TOKENS.captures_iter(html) {
        if let Some(heading) = token.get(2) {
            let is_toolbar = attribute(&token[1], "personal_toolbar_folder")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            pending = if is_toolbar {
                None
            } else {
                let name = plain_label(heading.as_str());
                Some(if name.is_empty() {
                    "Folder".into()
                } else {
                    name
                })
            };
        } else if let Some(title) = token.get(4) {
            let Some(url) = attribute(&token[3], "href") else {
                continue;
            };
            let url = trim(&url);
            if !is_web_url(url) {
                continue;
            }
            let mut title = plain_label(title.as_str());
            limit_title(&mut title);
            found.push(ImportedBookmark {
                url: url.into(),
                title,
                folder: folder.clone(),
            });
            if found.len() == MAX_IMPORTED_BOOKMARKS {
                break;
            }
        } else if token.get(5).is_some() {
            let name = pending.take().filter(|_| folder.len() < MAX_FOLDER_DEPTH);
            frames.push(name.is_some());
            if let Some(name) = name {
                folder.push(Arc::from(name));
            }
        } else if frames.pop() == Some(true) {
            folder.pop();
        }
    }
    Ok(found)
}
