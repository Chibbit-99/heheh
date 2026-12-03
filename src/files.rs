//! In-memory tools for proposed files and edits. A file name is a label,
//! not a validated output path; these helpers do no file I/O or execution.

use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

pub const FILE_FENCE: &str = "scterra-file";
pub const EDIT_FENCE: &str = "scterra-edit";
const MAX_FILE_CHARS: usize = 400_000;
const MAX_NAME: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplySegment {
    Text(String),
    File {
        name: String,
        content: String,
        done: bool,
    },
    Edit {
        name: String,
        edits: Vec<FileEdit>,
        done: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionKind {
    Created,
    Rewritten,
    Edited,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVersion {
    pub name: String,
    pub content: String,
    pub turn: usize,
    pub how: VersionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChange {
    Applied(FileVersion),
    Failed { name: String, error: &'static str },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileHistory {
    pub files: Vec<(String, Vec<FileVersion>)>,
    pub changes: BTreeMap<usize, Vec<FileChange>>,
}

impl FileHistory {
    pub fn versions(&self, name: &str) -> Option<&[FileVersion]> {
        self.files
            .iter()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, versions)| versions.as_slice())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileTurn<'a> {
    pub role: &'a str,
    pub content: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Html,
    Svg,
    Markdown,
    Script,
}

const JS_SPACE: &str = r"[\x09-\x0D\x20\u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
const JS_NONSPACE: &str = r"[^\x09-\x0D\x20\u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";

static OPENING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\A|\n)[ \t]*(\x60{3,}|~{3,})[ \t]*((?i-u:scterra-file|scterra-edit))(?-u:\b)([^\n]*)\n")
        .unwrap()
});
static QUOTED_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?i-u:name|file|path){JS_SPACE}*={JS_SPACE}*["']([^"'\n]+)["']"#
    ))
    .unwrap()
});
static BARE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i-u:name|file|path){JS_SPACE}*={JS_SPACE}*({JS_NONSPACE}+)"
    ))
    .unwrap()
});
static EDIT_PAIRS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^<{5,}[ \t]*FIND[ \t]*\n(?s:(.*?))\n?^={5,}[ \t]*\n(?s:(.*?))\n?^>{5,}[ \t]*REPLACE[ \t]*(?:\r?$|[\r\u{2028}\u{2029}])").unwrap()
});
static REVISE_ASK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\AChange the file ({JS_NONSPACE}+) with this change: (?s:(.*?))\n\nHere is the current file:"
    ))
    .unwrap()
});

fn js_whitespace(ch: char) -> bool {
    ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
}

fn trim(value: &str) -> &str {
    value.trim_matches(js_whitespace)
}

fn prefix_utf16(value: &str, mut units: usize) -> &str {
    for (index, ch) in value.char_indices() {
        if ch.len_utf16() > units {
            return &value[..index];
        }
        units -= ch.len_utf16();
    }
    value
}

pub fn safe_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut name = String::new();
    let mut invalid_run = false;
    for byte in base.bytes() {
        let valid = byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-');
        if !valid && invalid_run {
            continue;
        }
        invalid_run = !valid;
        let byte = if valid { byte } else { b'-' };
        if name.is_empty() && matches!(byte, b'.' | b'-') {
            continue;
        }
        name.push(char::from(byte));
        if name.len() >= MAX_NAME {
            break;
        }
    }
    if name.is_empty() {
        "file.txt".into()
    } else {
        name
    }
}

pub fn language_of(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "html",
        "svg" => "svg",
        "css" => "css",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "tsx" => "typescript",
        "json" => "json",
        "md" => "markdown",
        "py" => "python",
        "rb" => "ruby",
        "go" => "go",
        "rs" => "rust",
        "java" => "java",
        "kt" => "kotlin",
        "swift" => "swift",
        "c" | "h" => "c",
        "cpp" => "cpp",
        "cs" => "csharp",
        "php" => "php",
        "sh" | "bash" => "shell",
        "sql" => "sql",
        "yml" | "yaml" => "yaml",
        "toml" => "toml",
        "xml" => "xml",
        _ => "text",
    }
}

pub fn preview_kind(name: &str) -> Option<PreviewKind> {
    Some(match language_of(name) {
        "html" => PreviewKind::Html,
        "svg" => PreviewKind::Svg,
        "markdown" => PreviewKind::Markdown,
        "javascript" => PreviewKind::Script,
        _ => return None,
    })
}

fn name_from(attrs: &str) -> String {
    let matched = QUOTED_NAME
        .captures(attrs)
        .or_else(|| BARE_NAME.captures(attrs))
        .and_then(|m| m.get(1))
        .map(|m| m.as_str());
    safe_file_name(
        matched.unwrap_or_else(|| trim(attrs).split(js_whitespace).next().unwrap_or_default()),
    )
}

/// Unfinished FIND/REPLACE pairs are not returned.
pub fn parse_edits(body: &str) -> Vec<FileEdit> {
    EDIT_PAIRS
        .captures_iter(body)
        .map(|part| FileEdit {
            find: part[1].into(),
            replace: part[2].into(),
        })
        .collect()
}

fn closing_fence(body: &str, fence: &str) -> Option<(usize, usize)> {
    let marker = fence.as_bytes()[0];
    let mut offset = 0usize;
    for line in body.split_inclusive('\n') {
        let candidate = line
            .strip_suffix('\n')
            .unwrap_or(line)
            .trim_matches([' ', '\t']);
        let end = offset + line.len();
        if candidate.len() >= fence.len() && candidate.bytes().all(|ch| ch == marker) {
            // The reference consumes the line break preceding the closing fence.
            return Some((offset.saturating_sub(1), end));
        }
        offset = end;
    }
    None
}

pub fn split_files(text: &str, complete: bool) -> Vec<ReplySegment> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(open) = OPENING.captures(rest) {
        let marker = open.get(0).unwrap();
        let before = &rest[..marker.start()];
        if !trim(before).is_empty() {
            segments.push(ReplySegment::Text(before.into()));
        }

        let body = &rest[marker.end()..];
        let close = closing_fence(body, &open[1]);
        let content = prefix_utf16(
            close.map_or(body, |(start, _)| &body[..start]),
            MAX_FILE_CHARS,
        );
        let done = close.is_some() || complete;
        let name = name_from(&open[3]);
        if open[2].eq_ignore_ascii_case(EDIT_FENCE) {
            segments.push(ReplySegment::Edit {
                name,
                edits: parse_edits(content),
                done,
            });
        } else {
            segments.push(ReplySegment::File {
                name,
                content: content.into(),
                done,
            });
        }
        let Some((_, end)) = close else {
            return segments;
        };
        rest = &body[end..];
    }
    if !trim(rest).is_empty() {
        segments.push(ReplySegment::Text(rest.into()));
    }
    segments
}

/// Returns the unique match after trimming lines; trailing empty FIND lines
/// are ignored. The prefix table avoids re-scanning a long common line prefix.
fn loose_match(content: &str, find: &str) -> Option<(usize, usize)> {
    let mut wanted: Vec<_> = find.split('\n').map(trim).collect();
    while wanted.last() == Some(&"") {
        wanted.pop();
    }
    if wanted.is_empty() {
        return None;
    }
    let mut starts = Vec::new();
    let mut lines = Vec::new();
    let mut offset = 0;
    for line in content.split('\n') {
        starts.push(offset);
        lines.push((trim(line), line.len()));
        offset += line.len() + 1;
    }

    let mut table = vec![0; wanted.len()];
    let mut matched = 0;
    for (i, line) in wanted.iter().enumerate().skip(1) {
        while matched != 0 && *line != wanted[matched] {
            matched = table[matched - 1];
        }
        if *line == wanted[matched] {
            matched += 1;
        }
        table[i] = matched;
    }

    let mut found = None;
    let mut matched = 0;
    for (i, (line, len)) in lines.into_iter().enumerate() {
        while matched != 0 && line != wanted[matched] {
            matched = table[matched - 1];
        }
        if line == wanted[matched] {
            matched += 1;
        }
        if matched == wanted.len() {
            if found.is_some() {
                return None;
            }
            let start = starts[i + 1 - matched];
            found = Some((start, starts[i] + len - start));
            matched = table[matched - 1];
        }
    }
    found
}

const NO_EDITS: &str = "The edit had nothing in it.";
const EMPTY_FIND: &str = "An edit didn’t say what to replace.";
const NO_MATCH: &str = "An edit didn’t match the file, so the file was left as it was.";
const REPEATED_MATCH: &str = "An edit matched more than one place, so the file was left as it was.";
const MISSING_FILE: &str = "There’s no file by that name to edit.";

/// All edits succeed in order, or the caller gets no modified string.
pub fn apply_edits(content: &str, edits: &[FileEdit]) -> Result<String, &'static str> {
    if edits.is_empty() {
        return Err(NO_EDITS);
    }

    let mut next = content.to_owned();
    for FileEdit { find, replace } in edits {
        let Some(first) = find.chars().next() else {
            return Err(EMPTY_FIND);
        };
        let (start, len) = if let Some(at) = next.find(find.as_str()) {
            if next[at + first.len_utf8()..].contains(find.as_str()) {
                return Err(REPEATED_MATCH);
            }
            if matches!(first, ' ' | '\t') {
                let line_start = next[..at].rfind('\n').map_or(0, |at| at + 1);
                if next[line_start..at]
                    .bytes()
                    .all(|ch| matches!(ch, b' ' | b'\t'))
                {
                    (line_start, find.len() + at - line_start)
                } else {
                    (at, find.len())
                }
            } else {
                (at, find.len())
            }
        } else {
            loose_match(&next, find).ok_or(NO_MATCH)?
        };
        next.replace_range(start..start + len, replace);
    }
    Ok(next)
}

pub fn conversation_files(turns: &[FileTurn<'_>]) -> FileHistory {
    let mut history = FileHistory::default();
    let mut index_by_name = HashMap::new();

    for (turn, reply) in turns
        .iter()
        .enumerate()
        .filter(|(_, reply)| reply.role == "assistant")
    {
        let mut changes = Vec::new();
        for segment in split_files(reply.content, true) {
            let version = match segment {
                ReplySegment::Text(_) => continue,
                ReplySegment::File { name, content, .. } => {
                    let how = if index_by_name.contains_key(&name) {
                        VersionKind::Rewritten
                    } else {
                        VersionKind::Created
                    };
                    FileVersion {
                        name,
                        content,
                        turn,
                        how,
                    }
                }
                ReplySegment::Edit { name, edits, .. } => {
                    let latest = index_by_name
                        .get(&name)
                        .and_then(|&index: &usize| history.files[index].1.last());
                    let content = latest.map_or(Err(MISSING_FILE), |latest| {
                        apply_edits(&latest.content, &edits)
                    });
                    match content {
                        Ok(content) => FileVersion {
                            name,
                            content,
                            turn,
                            how: VersionKind::Edited,
                        },
                        Err(error) => {
                            changes.push(FileChange::Failed { name, error });
                            continue;
                        }
                    }
                }
            };
            let index = *index_by_name
                .entry(version.name.clone())
                .or_insert_with(|| {
                    history.files.push((version.name.clone(), Vec::new()));
                    history.files.len() - 1
                });
            history.files[index].1.push(version.clone());
            changes.push(FileChange::Applied(version));
        }
        if !changes.is_empty() {
            history.changes.insert(turn, changes);
        }
    }
    history
}

pub fn revise_file_prompt(name: &str, content: &str, change: &str) -> String {
    format!(
        "Change the file {name} with this change: {change}\n\nHere is the current file:\n\n~~~~text\n{content}\n~~~~\n\nReply with one short sentence, then a {EDIT_FENCE} block for {name}, or the whole file again if most of it changes."
    )
}

pub fn shown_file_message(content: &str) -> Option<String> {
    let asked = REVISE_ASK.captures(content)?;
    Some(format!("Change to {}: {}", &asked[1], &asked[2]))
}

pub const FILE_INSTRUCTIONS: &str = concat!(
    r#"When the person asks you to make a web page, app, game, tool, script, document or other file they could save, write it as a file. Open the block with four backticks and scterra-file, then the file name, and close it with four backticks:

````scterra-file name="index.html"
...the whole file...
````

Write the whole file, never a fragment or "..." in place of code. For anything visual or interactive, prefer one self-contained HTML file with its CSS and JavaScript inside it. It's previewed with no internet access, so don't load scripts, fonts or images from other sites: draw with CSS, SVG or canvas instead. Keep it polished and working.

To change a file you wrote earlier, keep its name and either write it out again in full, or for small changes use an edit block with one or more FIND and REPLACE pairs. Each FIND must copy the current text exactly and appear only once in the file:

````scterra-edit name="index.html"
"#,
    "<<<<<<< FIND\n",
    r#"the exact lines to replace
"#,
    "=======\n",
    r#"the new lines
"#,
    ">>>>>>> REPLACE\n",
    r#"````

Say in a sentence what you made or changed, outside the block. Don't repeat the code in normal text."#,
);
