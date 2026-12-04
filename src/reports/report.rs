use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::chat_extras::Turn;

pub const THEMES: [(&str, &str); 7] = [
    ("clean", "Clean"),
    ("editorial", "Editorial"),
    ("brief", "Brief"),
    ("modern", "Modern"),
    ("magazine", "Magazine"),
    ("academic", "Academic"),
    ("notebook", "Notebook"),
];
pub const DOCUMENT_FORMATS: [ReportFormat; 5] = [
    ReportFormat::Pdf,
    ReportFormat::Pptx,
    ReportFormat::Docx,
    ReportFormat::Html,
    ReportFormat::Md,
];
pub const STRUCTURED_FORMATS: [ReportFormat; 2] = [ReportFormat::Docx, ReportFormat::Pptx];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Pdf,
    Pptx,
    Docx,
    Html,
    Md,
    Csv,
}
impl ReportFormat {
    pub fn details(self) -> (&'static str, &'static str) {
        match self {
            Self::Pdf => ("pdf", "PDF"),
            Self::Pptx => ("pptx", "Slides (PowerPoint)"),
            Self::Docx => ("docx", "Word document"),
            Self::Html => ("html", "Web page (HTML)"),
            Self::Md => ("md", "Markdown"),
            Self::Csv => ("csv", "Quiz cards for Anki (CSV)"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Stat {
    pub value: String,
    pub label: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub when: String,
    pub text: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub title: String,
    pub text: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub question: String,
    pub answer: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ReportBlock {
    Heading {
        text: String,
        level: u8,
    },
    Paragraph {
        text: String,
    },
    List {
        items: Vec<String>,
        ordered: bool,
    },
    Quote {
        text: String,
    },
    Callout {
        text: String,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Spacer,
    Divider,
    Stats {
        items: Vec<Stat>,
    },
    Timeline {
        items: Vec<Event>,
    },
    Proscons {
        pros: Vec<String>,
        cons: Vec<String>,
    },
    Cards {
        items: Vec<Note>,
    },
    Steps {
        items: Vec<Note>,
    },
    Quiz {
        items: Vec<Card>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReportSource {
    pub n: u32,
    pub title: String,
    pub url: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub title: String,
    pub summary: String,
    pub theme: String,
    pub blocks: Vec<ReportBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<ReportSource>>,
}

pub const FENCE: &str = "scterra-report";
const MAX_BLOCKS: usize = 300;
const MAX_TEXT: usize = 8000;
const MAX_ITEMS: usize = 24;
const CONTAINERS: [&str; 11] = [
    "blocks",
    "sections",
    "subsections",
    "children",
    "slides",
    "pages",
    "parts",
    "chapters",
    "content",
    "contents",
    "body",
];
const SECTION_TITLES: [&str; 6] = ["heading", "title", "name", "label", "section", "slide"];
const SKIP_KEYS: [&str; 10] = [
    "type", "level", "ordered", "id", "theme", "style", "kind", "icon", "color", "layout",
];
const TITLES: [&str; 5] = ["title", "heading", "name", "label", "step"];
const BODIES: [&str; 6] = ["text", "body", "description", "content", "detail", "value"];
static DECORATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*|__(.+?)__|`([^`]+)`").unwrap());
static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+").unwrap());
static BULLET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[-*•]|(\d+)[.)])\s+(.*)$").unwrap());
static CAMEL_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z])([A-Z])").unwrap());
static KEY_SEPARATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[_-]+").unwrap());

pub(super) fn prefix(text: &str, limit: usize) -> &str {
    let mut units = 0;
    for (position, ch) in text.char_indices() {
        units += ch.len_utf16();
        if units > limit {
            return &text[..position];
        }
    }
    text
}

fn plain(text: &str) -> String {
    let unmarked = DECORATION.replace_all(text, |cap: &regex::Captures<'_>| {
        (1..=3)
            .find_map(|index| cap.get(index))
            .unwrap()
            .as_str()
            .to_owned()
    });
    HEADER.replace(&unmarked, "").into_owned()
}
fn string(value: &Value) -> Option<String> {
    match value {
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        Value::String(text) if !text.trim().is_empty() => Some(plain(prefix(text, MAX_TEXT))),
        _ => None,
    }
}
fn field<'a>(value: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .find_map(|key| value.get(key).filter(|item| !item.is_null()))
        .unwrap_or(&Value::Null)
}
fn item_text(value: &Value) -> Option<String> {
    string(value).or_else(|| text_of(value))
}
fn text_of(value: &Value) -> Option<String> {
    ["text", "content", "value", "body"]
        .iter()
        .find_map(|key| string(&value[key]))
}
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(item_text)
        .collect()
}
fn pairs(value: &Value, first: &[&str], second: &[&str]) -> Vec<(String, String)> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .take(MAX_ITEMS)
        .filter_map(|item| {
            let pick = |keys: &[&str]| {
                keys.iter()
                    .find_map(|key| string(&item[key]))
                    .unwrap_or_default()
            };
            let (a, b) = match item {
                Value::Array(parts) => (
                    parts.first().and_then(item_text).unwrap_or_default(),
                    parts.get(1).and_then(item_text).unwrap_or_default(),
                ),
                Value::Object(_) => (pick(first), pick(second)),
                _ => (String::new(), item_text(item).unwrap_or_default()),
            };
            (!a.is_empty() || !b.is_empty()).then_some((a, b))
        })
        .collect()
}
fn table_cell(value: &Value) -> String {
    let string = match value {
        Value::Null => String::new(),
        Value::Object(_) => "[object Object]".to_owned(),
        Value::String(raw) => raw.clone(),
        Value::Array(values) => values.iter().map(table_cell).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    };
    prefix(&string, MAX_TEXT).to_owned()
}
fn canonical_type(raw: &str) -> &str {
    match raw {
        "h1" | "h2" | "h3" | "title" | "subheading" | "section" => "heading",
        "p" | "para" | "text" => "paragraph",
        "ul" | "ol" | "bullets" | "bullet_list" | "bulleted_list" | "numbered_list"
        | "ordered_list" => "list",
        "blockquote" => "quote",
        "note" | "tip" | "warning" | "info" | "important" => "callout",
        "hr" | "separator" | "rule" => "divider",
        "stat" | "metrics" | "kpis" | "figures" => "stats",
        "events" | "milestones" | "chronology" => "timeline",
        "pros_cons" | "pros-cons" | "procon" | "proandcon" => "proscons",
        "grid" | "swot" | "card" | "boxes" => "cards",
        "howto" | "procedure" | "instructions" => "steps",
        "flashcards" | "questions" | "practice" | "practice_questions" | "qa" | "faq" | "test" => {
            "quiz"
        }
        _ => raw,
    }
}
fn to_block(value: &Value, raw: &str) -> Option<ReportBlock> {
    use ReportBlock::*;
    match canonical_type(raw) {
        "heading" => Some(Heading {
            text: text_of(value)?,
            level: if value["level"] == 3 || value["level"] == "3" || raw == "h3" {
                3
            } else {
                2
            },
        }),
        "paragraph" => Some(Paragraph {
            text: text_of(value)?,
        }),
        "quote" => Some(Quote {
            text: text_of(value)?,
        }),
        "callout" => Some(Callout {
            text: text_of(value)?,
        }),
        "list" => {
            let items = strings(field(value, &["items", "list", "bullets"]));
            let ordered =
                value["ordered"] == true || matches!(raw, "ol" | "numbered_list" | "ordered_list");
            (!items.is_empty()).then_some(List { items, ordered })
        }
        "table" => {
            let headers: Vec<_> = field(value, &["headers", "columns"])
                .as_array()?
                .iter()
                .map(|column| item_text(column).unwrap_or_default())
                .collect();
            if headers.iter().all(String::is_empty) {
                return None;
            }
            let rows = value["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    let cells: Vec<_> = match row {
                        Value::Array(cells) => cells.iter().map(table_cell).collect(),
                        Value::Object(_) => headers
                            .iter()
                            .map(|header| table_cell(&row[header]))
                            .collect(),
                        _ => Vec::new(),
                    };
                    (!cells.is_empty()).then_some(cells)
                })
                .collect();
            Some(Table { headers, rows })
        }
        "spacer" => Some(Spacer),
        "divider" => Some(Divider),
        "stats" => {
            let items: Vec<_> = pairs(
                field(value, &["items", "stats"]),
                &["value", "number", "figure", "stat"],
                &["label", "text", "caption", "description", "name"],
            )
            .into_iter()
            .map(|(value, label)| Stat { value, label })
            .collect();
            (!items.is_empty()).then_some(Stats { items })
        }
        "timeline" => {
            let items: Vec<_> = pairs(
                field(value, &["items", "events"]),
                &["when", "date", "time", "year", "period", "label"],
                &["text", "event", "description", "title", "body"],
            )
            .into_iter()
            .map(|(when, text)| Event { when, text })
            .collect();
            (!items.is_empty()).then_some(Timeline { items })
        }
        "proscons" => {
            let mut pros = strings(field(value, &["pros", "advantages", "for"]));
            let mut cons = strings(field(value, &["cons", "disadvantages", "against"]));
            pros.truncate(MAX_ITEMS);
            cons.truncate(MAX_ITEMS);
            (!pros.is_empty() || !cons.is_empty()).then_some(Proscons { pros, cons })
        }
        "cards" | "steps" => {
            let items: Vec<_> = pairs(field(value, &["items", "cards", "steps"]), &TITLES, &BODIES)
                .into_iter()
                .map(|(title, text)| Note { title, text })
                .collect();
            (!items.is_empty()).then(|| {
                if raw == "steps" || canonical_type(raw) == "steps" {
                    Steps { items }
                } else {
                    Cards { items }
                }
            })
        }
        "quiz" => {
            let items: Vec<_> = pairs(
                field(value, &["items", "questions", "cards"]),
                &["question", "q", "prompt", "front", "title"],
                &["answer", "a", "back", "solution", "text"],
            )
            .into_iter()
            .map(|(question, answer)| Card { question, answer })
            .collect();
            (!items.is_empty()).then_some(Quiz { items })
        }
        _ => None,
    }
}
fn text_blocks(text: &str) -> Vec<ReportBlock> {
    let mut blocks = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(bullet) = BULLET.captures(line) {
            let ordered = bullet.get(1).is_some();
            let item = plain(&bullet[2]);
            if let Some(ReportBlock::List {
                items,
                ordered: previous,
            }) = blocks.last_mut()
                && *previous == ordered
            {
                items.push(item);
            } else {
                blocks.push(ReportBlock::List {
                    items: vec![item],
                    ordered,
                });
            }
        } else {
            blocks.push(ReportBlock::Paragraph { text: plain(line) });
        }
    }
    blocks
}
fn humanize(key: &str) -> String {
    let words = CAMEL_WORD.replace_all(key, "$1 $2");
    let words = KEY_SEPARATOR.replace_all(&words, " ").trim().to_lowercase();
    let mut chars = words.chars();
    chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect()
}
fn uniform_list(items: &[Value]) -> Option<ReportBlock> {
    let flat = items.iter().all(|item| {
        item.as_object().is_some_and(|record| {
            let content = record
                .iter()
                .filter(|(key, _)| !SKIP_KEYS.contains(&key.as_str()));
            !item["type"].is_string()
                && content.clone().count() <= 2
                && content
                    .into_iter()
                    .all(|(_, field)| !field.is_object() && !field.is_array() && !field.is_null())
        })
    });
    if items.len() < 2 || !flat {
        return None;
    }
    let typ = if items
        .iter()
        .all(|item| item.get("value").is_some() && item.get("label").is_some())
    {
        "stats"
    } else if items.iter().all(|item| {
        ["when", "date", "year"]
            .iter()
            .any(|key| item.get(key).is_some())
    }) {
        "timeline"
    } else {
        "cards"
    };
    to_block(&json!({"items":items}), typ)
}
fn to_blocks(value: &Value, depth: i32) -> Vec<ReportBlock> {
    use ReportBlock::*;
    if depth > 5 {
        return Vec::new();
    }
    match value {
        Value::String(text) => text_blocks(prefix(text, MAX_TEXT)),
        Value::Number(_) | Value::Bool(_) => vec![Paragraph {
            text: value.to_string(),
        }],
        Value::Array(items) => {
            let items = &items[..items.len().min(MAX_BLOCKS)];
            if !items.is_empty()
                && items
                    .iter()
                    .all(|item| item.is_string() || item.is_number())
            {
                let items: Vec<_> = items.iter().filter_map(item_text).collect();
                return if items.is_empty() {
                    Vec::new()
                } else {
                    vec![List {
                        items,
                        ordered: false,
                    }]
                };
            }
            if let Some(block) = uniform_list(items) {
                return vec![block];
            }
            items
                .iter()
                .flat_map(|item| to_blocks(item, depth))
                .take(MAX_BLOCKS)
                .collect()
        }
        Value::Object(record) => {
            let raw = value["type"].as_str().unwrap_or("").to_lowercase();
            let has_container = CONTAINERS.iter().any(|key| value[key].is_array());
            let section = matches!(
                raw.as_str(),
                "section" | "slide" | "page" | "part" | "chapter" | "group" | "subsection"
            );
            let title = SECTION_TITLES
                .iter()
                .find_map(|key| string(&value[key]).map(|heading| (*key, heading)));
            if !(has_container || section && title.is_some()) {
                let block = to_block(value, &raw).or_else(|| {
                    if !raw.is_empty() {
                        return None;
                    }
                    if !field(value, &["headers", "columns"]).is_null() && !value["rows"].is_null()
                    {
                        return to_block(value, "table");
                    }
                    if !field(value, &["pros", "cons"]).is_null() {
                        return to_block(value, "proscons");
                    }
                    None
                });
                if let Some(block) = block {
                    return vec![block];
                }
                if !raw.is_empty() && !section {
                    return Vec::new();
                }
            }
            let mut result = Vec::new();
            if let Some((_, heading)) = &title {
                result.push(Heading {
                    text: heading.clone(),
                    level: if depth <= 0 { 2 } else { 3 },
                });
            }
            for (key, child) in record {
                let key = key.as_str();
                if title.as_ref().is_some_and(|(title, _)| *title == key)
                    || SKIP_KEYS.contains(&key)
                {
                    continue;
                }
                if child.is_array()
                    && let Some(block) = to_block(&json!({"items":child}), key)
                    && !matches!(block, Heading { .. } | Paragraph { .. })
                {
                    result.push(block);
                    continue;
                }
                let blocks = to_blocks(child, depth + 1);
                if blocks.is_empty() {
                    continue;
                }
                if !CONTAINERS.contains(&key)
                    && !matches!(
                        key,
                        "text"
                            | "description"
                            | "details"
                            | "detail"
                            | "points"
                            | "bullets"
                            | "notes"
                            | "items"
                            | "paragraphs"
                            | "value"
                    )
                {
                    result.push(Heading {
                        text: humanize(key),
                        level: if depth < 0 { 2 } else { 3 },
                    });
                }
                result.extend(blocks);
                if result.len() >= MAX_BLOCKS {
                    break;
                }
            }
            result.truncate(MAX_BLOCKS);
            result
        }
        Value::Null => Vec::new(),
    }
}
fn parse_report(mut value: Value) -> Option<Report> {
    if let Value::Object(record) = &mut value
        && record.len() == 1
        && let Some(wrapped) = record.values_mut().next()
        && wrapped.is_object()
        && (wrapped.get("title").is_some() || wrapped.get("blocks").is_some())
    {
        value = wrapped.take();
    }
    let list = value.as_array().or_else(|| value["blocks"].as_array());
    let mut blocks = list
        .into_iter()
        .flatten()
        .take(MAX_BLOCKS)
        .flat_map(|block| to_blocks(block, 0))
        .take(MAX_BLOCKS)
        .collect::<Vec<_>>();
    if blocks.is_empty()
        && let Some(record) = value.as_object()
    {
        let fields = [
            "title", "summary", "theme", "kind", "subtitle", "author", "date",
        ];
        blocks = to_blocks(
            &Value::Object(
                record
                    .iter()
                    .filter(|(key, _)| !fields.contains(&key.as_str()))
                    .map(|(key, item)| (key.clone(), item.clone()))
                    .collect(),
            ),
            -1,
        );
    }
    if blocks.is_empty() {
        return None;
    }
    Some(Report {
        kind: string(&value["kind"]).map(|kind| prefix(&kind, 60).to_owned()),
        title: string(&value["title"]).unwrap_or_else(|| "Report".into()),
        summary: string(&value["summary"]).unwrap_or_default(),
        theme: THEMES
            .iter()
            .map(|(id, _)| *id)
            .find(|id| value["theme"] == *id)
            .unwrap_or("clean")
            .to_owned(),
        blocks,
        sources: None,
    })
}

static AFTER_QUOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*[,:]\s*(?:$|["{\[\]}\-\d/]|true\b|false\b|null\b)"#).unwrap()
});
static AFTER_QUOTE_IN_OBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:,\s*(?:$|["}/])|:\s*(?:$|["{\[\-\d/]|true\b|false\b|null\b))"#).unwrap()
});
static KEY_NEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^"(?:[^"\\]|\\.)*"\s*:"#).unwrap());
static DANGLING_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#",?\s*"[^"]*"\s*:\s*$"#).unwrap());

fn close_count(stack: &[char], run: &[char], rest: &str) -> usize {
    let after = rest.trim_start();
    let matches = run.len() <= stack.len() && run.iter().eq(stack.iter().rev().take(run.len()));
    if matches && !(run.len() == stack.len() && after.starts_with(',')) {
        return run.len();
    }
    if after.is_empty() {
        return stack.len();
    }
    if let Some(after_comma) = after.strip_prefix(',') {
        let want = if KEY_NEXT.is_match(after_comma.trim_start()) {
            '}'
        } else {
            ']'
        };
        return (1..stack.len())
            .rev()
            .filter(|count| stack[stack.len() - 1 - count] == want)
            .min_by_key(|count| count.abs_diff(run.len()))
            .unwrap_or(run.len().min(stack.len()));
    }
    run.len().min(stack.len())
}

fn scan_json(source: &str) -> (Vec<String>, usize) {
    let mut positions = source.char_indices().peekable();
    let mut out = String::new();
    let mut stack = Vec::new();
    let mut checkpoints = std::collections::VecDeque::new();
    let mut quoted = false;
    let mut opened = false;
    while let Some((index, ch)) = positions.next() {
        if quoted {
            match ch {
                '\\' => {
                    let Some((_, next)) = positions.next() else {
                        break;
                    };
                    if "\"\\/bfnrtu".contains(next) {
                        out.push(ch);
                    }
                    out.push(next);
                }
                '"' => {
                    let rest = prefix(&source[index + 1..], 59);
                    let after = rest.trim_start().chars().next();
                    let punctuation = if stack.last() == Some(&'}') {
                        &*AFTER_QUOTE_IN_OBJECT
                    } else {
                        &*AFTER_QUOTE
                    };
                    if after.is_none()
                        || matches!(after, Some('}' | ']'))
                        || matches!(after, Some(',' | ':')) && punctuation.is_match(rest)
                    {
                        quoted = false;
                    } else {
                        out.push('\\');
                    }
                    out.push(ch);
                }
                '\n' => out.push_str("\\n"),
                '\r' => {}
                '\t' => out.push_str("\\t"),
                _ => out.push(ch),
            }
            continue;
        }
        match ch {
            '/' if positions.peek().is_some_and(|(_, next)| *next == '/') => {
                while positions.next().is_some_and(|(_, next)| next != '\n') {}
                out.push('\n');
            }
            '"' => {
                quoted = true;
                out.push(ch);
            }
            '{' | '[' => {
                stack.push(if ch == '{' { '}' } else { ']' });
                opened = true;
                out.push(ch);
            }
            ',' => {
                checkpoints.push_back((out.len(), stack.iter().rev().collect::<String>()));
                if checkpoints.len() > 6 {
                    checkpoints.pop_front();
                }
                out.push(ch);
            }
            '}' | ']' => {
                let mut run = vec![ch];
                let mut end = index + 1;
                let mut run_cursor = positions.clone();
                while let Some((offset, next)) = run_cursor.next() {
                    if matches!(next, '}' | ']') {
                        run.push(next);
                        end = offset + 1;
                        positions = run_cursor.clone();
                    } else if !next.is_whitespace() {
                        break;
                    }
                }
                if let Some(body) = out.trim_end().strip_suffix(',') {
                    out.truncate(body.len());
                }
                for _ in 0..close_count(&stack, &run, prefix(&source[end..], 600)) {
                    if let Some(closer) = stack.pop() {
                        out.push(closer);
                    }
                }
                if opened && stack.is_empty() {
                    return (vec![out], end);
                }
            }
            _ => out.push(ch),
        }
    }
    if quoted {
        out.push('"');
    }
    let without_comma = out.trim_end().strip_suffix(',').unwrap_or(&out);
    let tidy = DANGLING_KEY.replace(without_comma, "");
    let trimmed = tidy.trim_end();
    let tidy = trimmed.strip_suffix([',', ':']).unwrap_or(trimmed);
    let candidates = std::iter::once(format!("{tidy}{}", stack.iter().rev().collect::<String>()))
        .chain(
            checkpoints
                .into_iter()
                .rev()
                .map(|(length, closers)| format!("{}{closers}", &out[..length])),
        )
        .collect();
    (candidates, source.len())
}
fn readings(source: &str) -> (Vec<String>, usize) {
    let (mut candidates, end) = scan_json(source);
    if source.contains(['“', '”']) {
        candidates.extend(scan_json(&source.replace(['“', '”'], "\"")).0);
    }
    if source
        .trim_start()
        .strip_prefix('{')
        .is_some_and(|body| body.trim_start().starts_with("\\\""))
    {
        let trimmed = source.trim();
        let trimmed = trimmed.strip_suffix('"').unwrap_or(trimmed);
        if let Ok(inner) = serde_json::from_str::<String>(&format!("\"{trimmed}\"")) {
            candidates.extend(scan_json(&inner).0);
        }
    }
    (candidates, end)
}
pub fn repair_json(source: &str) -> String {
    let (candidates, _) = scan_json(source);
    candidates
        .iter()
        .find(|candidate| serde_json::from_str::<Value>(candidate).is_ok())
        .unwrap_or(&candidates[0])
        .clone()
}
pub fn to_report(source: &str, repair: bool) -> Option<Report> {
    let parsed = serde_json::from_str::<Value>(source)
        .ok()
        .filter(|value| value.is_array() || value.is_object());
    if let Some(value) = parsed {
        return parse_report(value);
    }
    if !repair {
        return None;
    }
    readings(source)
        .0
        .iter()
        .find_map(|candidate| {
            serde_json::from_str::<Value>(candidate)
                .ok()
                .filter(|value| value.is_array() || value.is_object())
        })
        .and_then(parse_report)
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReplyParts {
    pub before: String,
    pub after: String,
    pub report: Option<Report>,
    pub writing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
}
#[derive(Clone, Copy)]
struct Opening<'a> {
    index: usize,
    start: usize,
    fence: &'a str,
    tagged: bool,
}

static TAGGED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\n)[ \t]*(`{3,}|~{3,})[ \t]*(?:scterra|scdelta)-report[^\n{]*").unwrap()
});
static FENCED_JSON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\n)[ \t]*(`{3,}|~{3,})[ \t]*(?:json)?[ \t]*\r?\n?").unwrap()
});
static BARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:^|\n)[ \t]*(\{\s*"(?:kind|title|summary|theme|blocks|report)")"#).unwrap()
});
static NAMED_REPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)^\s*\{(?:\s*"(?:kind|title|summary|theme|blocks|report)"|.{0,300}?"blocks"\s*:\s*\[\s*\{\s*"type")"#).unwrap()
});
static STRAY_FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:`{3,}|~{3,})[ \t]*(?:\r?\n|$)").unwrap());

fn find_opening(text: &str) -> Option<Opening<'_>> {
    if let Some(tagged) = TAGGED.captures(text) {
        return Some(Opening {
            index: tagged.get(0)?.start(),
            start: tagged.get(0)?.end(),
            fence: tagged.get(1)?.as_str(),
            tagged: true,
        });
    }
    for fenced in FENCED_JSON.captures_iter(text) {
        let matched = fenced.get(0)?;
        if NAMED_REPORT.is_match(&text[matched.end()..]) {
            return Some(Opening {
                index: matched.start(),
                start: matched.end(),
                fence: fenced.get(1)?.as_str(),
                tagged: false,
            });
        }
    }
    let bare = BARE.captures(text)?;
    Some(Opening {
        index: bare.get(0)?.start(),
        start: bare.get(1)?.start(),
        fence: "",
        tagged: false,
    })
}
fn json_end(text: &str, start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quoted = false;
    let mut iter = text[start..].char_indices();
    while let Some((offset, ch)) = iter.next() {
        if quoted {
            if ch == '\\' {
                iter.next();
            } else if ch == '"' {
                quoted = false;
            }
        } else {
            match ch {
                '"' => quoted = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(start + offset + 1);
                    }
                }
                _ => {}
            }
        }
    }
    None
}
fn closing_fence(text: &str, from: usize, fence: &str) -> Option<(usize, usize)> {
    let mark = fence.chars().next()?;
    let mut index = from;
    for line in text[from..].split_inclusive('\n') {
        let content = line.trim_end_matches('\n').trim_end_matches('\r');
        if index > from {
            let content_start = content.trim_start_matches([' ', '\t']);
            let marks = content_start.chars().take_while(|ch| *ch == mark).count();
            if marks >= fence.len() && content_start[marks..].trim_matches([' ', '\t']).is_empty() {
                return Some((index - 1, index + content.len()));
            }
        }
        index += line.len();
    }
    text.rfind(fence)
        .filter(|last| *last > from)
        .map(|last| (last, last + fence.len()))
}
fn stray_fence(text: &str) -> String {
    STRAY_FENCE.replace(text, "").trim_start().to_owned()
}
pub fn split_reply(text: &str, complete: bool) -> ReplyParts {
    let Some(open) = find_opening(text) else {
        return ReplyParts {
            before: text.to_owned(),
            ..ReplyParts::default()
        };
    };
    let before = text[..open.index].trim_end().to_owned();
    let unread = || {
        if open.tagged {
            ReplyParts {
                before: before.clone(),
                unread: Some(text[open.index..].trim().to_owned()),
                ..ReplyParts::default()
            }
        } else {
            ReplyParts {
                before: text.to_owned(),
                ..ReplyParts::default()
            }
        }
    };
    let writing = || ReplyParts {
        before: before.clone(),
        writing: true,
        ..ReplyParts::default()
    };
    let Some(brace) = text[open.start..]
        .find('{')
        .map(|offset| open.start + offset)
    else {
        return if complete { unread() } else { writing() };
    };
    let end = json_end(text, brace);
    if let Some(end) = end {
        let rest = &text[end..];
        let trimmed = rest.trim_start();
        let closing = (!open.fence.is_empty())
            .then(|| trimmed.strip_prefix(open.fence))
            .flatten();
        let whole = if open.fence.is_empty() {
            !trimmed.starts_with(',')
        } else {
            closing.is_some() || trimmed.is_empty()
        };
        if whole && let Some(report) = to_report(&text[brace..end], false) {
            return ReplyParts {
                before,
                after: stray_fence(closing.unwrap_or(rest)),
                report: Some(report),
                ..ReplyParts::default()
            };
        }
    }
    let closing = closing_fence(text, brace, open.fence);
    let body = &text[brace..closing.map_or(text.len(), |(index, _)| index)];
    let read = |candidates: Vec<String>| {
        candidates
            .iter()
            .find_map(|candidate| to_report(candidate, false))
    };
    if !complete
        && if open.fence.is_empty() {
            end.is_none()
        } else {
            closing.is_none()
        }
    {
        return ReplyParts {
            draft: read(scan_json(body).0),
            ..writing()
        };
    }
    let (candidates, scan_end) = readings(body);
    let Some(report) = read(candidates) else {
        return unread();
    };
    ReplyParts {
        before,
        after: stray_fence(closing.map_or(&body[scan_end..], |(_, end)| &text[end..])),
        report: Some(report),
        ..ReplyParts::default()
    }
}

pub fn replies_reports(text: &str) -> Vec<Report> {
    let mut reports = Vec::new();
    let mut text = std::borrow::Cow::Borrowed(text);
    loop {
        let parts = split_reply(&text, true);
        if let Some(report) = parts.report {
            reports.push(report);
        }
        if parts.after.is_empty() {
            return reports;
        }
        text = std::borrow::Cow::Owned(parts.after);
    }
}
pub fn conversation_reports(turns: &[Turn]) -> Vec<Report> {
    turns
        .iter()
        .filter(|turn| turn.role == "assistant")
        .flat_map(|turn| replies_reports(&turn.content))
        .collect()
}

static REVISE_ASK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)^Rewrite the report titled "([^\n]*)" with this change: (.*)\n\nReply with one short sentence, then the complete updated report"#).unwrap()
});
static ANY_FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*(?:`{3,}|~{3,})").unwrap());
static LEADING_FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:`{3,}|~{3,})[^\n]*\n").unwrap());

pub const CONTINUE_PROMPT: &str = "Your last reply was cut off by its length limit. Carry on from exactly where it stopped, starting with the very next character. Do not repeat anything, add an introduction, or open a new code fence.";
pub const REPAIR_PROMPT: &str = "The report in your last reply couldn't be read, because its JSON was not valid. Write the same report again, complete, as one scterra-report block of valid JSON. Check that every bracket and brace you open is closed, in order, and that quotes inside text are escaped.";

pub fn report_versions(turns: &[Turn], title: &str) -> Vec<Report> {
    let mut roots: HashMap<String, String> = HashMap::new();
    let mut found: Vec<(Report, String)> = Vec::new();
    let mut changing = None;
    for turn in turns {
        if turn.role == "user" {
            changing = REVISE_ASK.captures(&turn.content).map(|asked| {
                roots
                    .get(&asked[1])
                    .cloned()
                    .unwrap_or_else(|| asked[1].to_owned())
            });
            continue;
        }
        for report in replies_reports(&turn.content) {
            if let Some(root) = &changing
                && !roots.contains_key(&report.title)
                && !found
                    .iter()
                    .any(|(earlier, _)| earlier.title == report.title)
            {
                roots.insert(report.title.clone(), root.clone());
            }
            let name = roots
                .get(&report.title)
                .cloned()
                .unwrap_or_else(|| report.title.clone());
            found.push((report, name));
        }
        changing = None;
    }
    let wanted = roots.get(title).map_or(title, String::as_str);
    found
        .into_iter()
        .filter_map(|(report, root)| (root == wanted).then_some(report))
        .collect()
}
pub fn stitch_reply(first: &str, rest: &str) -> String {
    let next = if ANY_FENCE.find_iter(first).count() % 2 == 1 {
        LEADING_FENCE.replace(rest, "")
    } else {
        std::borrow::Cow::Borrowed(rest)
    };
    let floor = first.len().saturating_sub(200);
    let start = first
        .char_indices()
        .find(|(position, _)| *position >= floor)
        .map_or(first.len(), |(position, _)| position);
    let tail = &first[start..];
    let overlap = (12..=tail.len().min(next.len()))
        .rev()
        .find(|length| next.is_char_boundary(*length) && tail.ends_with(&next[..*length]))
        .unwrap_or(0);
    format!("{first}{}", &next[overlap..])
}
pub fn settle_reply(mut turns: Vec<Turn>) -> (Vec<Turn>, bool) {
    if !turns.last().is_some_and(|last| last.role == "assistant") {
        return (turns, false);
    }
    if let [.., earlier, asked, last] = turns.as_slice()
        && earlier.role == "assistant"
        && asked.role == "user"
        && matches!(asked.content.as_str(), CONTINUE_PROMPT | REPAIR_PROMPT)
    {
        let mut replacement = last.clone();
        if replacement.content.is_empty() {
            turns.truncate(turns.len() - 2);
            return (turns, false);
        }
        if replacement.page_title.is_none() {
            replacement.page_title.clone_from(&earlier.page_title);
        }
        let mut extra = earlier.extra.clone();
        extra.extend(replacement.extra);
        replacement.extra = extra;
        if asked.content == CONTINUE_PROMPT {
            replacement.content = stitch_reply(&earlier.content, &last.content);
        }
        turns.truncate(turns.len() - 3);
        turns.push(replacement);
        return (turns, false);
    }
    let repair = turns.last().is_some_and(|last| {
        !last.content.is_empty() && split_reply(&last.content, true).unread.is_some()
    });
    (turns, repair)
}
pub fn shown_message(content: &str) -> std::borrow::Cow<'_, str> {
    if let Some(asked) = REVISE_ASK.captures(content) {
        return format!("Change to “{}”: {}", &asked[1], &asked[2]).into();
    }
    match content {
        CONTINUE_PROMPT => "Continue".into(),
        REPAIR_PROMPT => "Write that report again".into(),
        _ => super::presets::shown_preset_message(content)
            .or_else(|| crate::files::shown_file_message(content))
            .map_or_else(|| content.into(), std::borrow::Cow::Owned),
    }
}
pub fn revise_report_prompt(title: &str, change: &str) -> String {
    format!(
        "Rewrite the report titled \"{title}\" with this change: {change}\n\nReply with one short sentence, then the complete updated report as a new {FENCE} block. Keep exactly the same title, and keep everything else that wasn't asked to change."
    )
}
fn report_block(mut report: Report) -> Option<String> {
    report.sources = None;
    let json = serde_json::to_string(&report).ok()?;
    Some(format!("```{FENCE}\n{json}\n```"))
}
pub fn replace_report(text: &str, target: &Report, next: &Report) -> Option<String> {
    let ReplyParts {
        before,
        after,
        report,
        ..
    } = split_reply(text, true);
    let report = report?;
    let own = report_block(report)?;
    let (block, after) = if own == report_block(target.clone())? {
        (report_block(next.clone())?, after)
    } else {
        (own, replace_report(&after, target, next)?)
    };
    Some(
        [before, block, after]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}

pub fn host_of(url: &str) -> String {
    let Some(parsed) = url::Url::parse(url).ok() else {
        return url.to_owned();
    };
    let name = parsed.host_str().unwrap_or("");
    let name = name.strip_prefix("www.").unwrap_or(name);
    parsed
        .port()
        .map_or_else(|| name.to_owned(), |port| format!("{name}:{port}"))
}

pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn source_name(source: &ReportSource) -> String {
    if source.title.is_empty() {
        host_of(&source.url)
    } else {
        source.title.clone()
    }
}

static TABLE_BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\n\s*").unwrap());

pub fn block_markdown(block: &ReportBlock) -> String {
    fn list(items: &[String], ordered: bool) -> Vec<String> {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                if ordered {
                    format!("{}. {item}", index + 1)
                } else {
                    format!("- {item}")
                }
            })
            .collect()
    }
    match block {
        ReportBlock::Heading { text, level } => {
            format!("{} {text}", "#".repeat(usize::from(*level)))
        }
        ReportBlock::Paragraph { text } => text.clone(),
        ReportBlock::List { items, ordered } => list(items, *ordered).join("\n"),
        ReportBlock::Quote { text } | ReportBlock::Callout { text } => text
            .split('\n')
            .map(|line| format!("> {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        ReportBlock::Table { headers, rows } => {
            let row = |cells: &[String]| {
                let cells = cells
                    .iter()
                    .map(|cell| {
                        TABLE_BREAK
                            .replace_all(&cell.replace('|', "\\|"), " ")
                            .into_owned()
                    })
                    .collect::<Vec<_>>();
                format!("| {} |", cells.join(" | "))
            };
            std::iter::once(row(headers))
                .chain(std::iter::once(row(&vec!["---".to_owned(); headers.len()])))
                .chain(rows.iter().map(|cells| row(cells)))
                .collect::<Vec<_>>()
                .join("\n")
        }
        ReportBlock::Spacer => String::new(),
        ReportBlock::Divider => "---".to_owned(),
        ReportBlock::Stats { items } => items
            .iter()
            .map(|item| format!("- **{}** {}", item.value, item.label))
            .collect::<Vec<_>>()
            .join("\n"),
        ReportBlock::Timeline { items } => items
            .iter()
            .map(|item| format!("- **{}**: {}", item.when, item.text))
            .collect::<Vec<_>>()
            .join("\n"),
        ReportBlock::Proscons { pros, cons } => ["**Pros**".to_owned()]
            .into_iter()
            .chain(list(pros, false))
            .chain([String::new(), "**Cons**".to_owned()])
            .chain(list(cons, false))
            .collect::<Vec<_>>()
            .join("\n"),
        ReportBlock::Cards { items } => items
            .iter()
            .map(|item| format!("**{}**\n{}", item.title, item.text))
            .collect::<Vec<_>>()
            .join("\n\n"),
        ReportBlock::Steps { items } => items
            .iter()
            .enumerate()
            .map(|(index, item)| format!("{}. **{}** {}", index + 1, item.title, item.text))
            .collect::<Vec<_>>()
            .join("\n"),
        ReportBlock::Quiz { items } => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                format!(
                    "{}. **{}**\n   Answer: {}",
                    index + 1,
                    item.question,
                    item.answer
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

pub fn report_markdown(report: &Report) -> String {
    let sources = report
        .sources
        .as_ref()
        .filter(|items| !items.is_empty())
        .map(|items| {
            [
                "## Sources".to_owned(),
                items
                    .iter()
                    .map(|source| format!("{}. {} <{}>", source.n, source_name(source), source.url))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ]
        });
    report
        .kind
        .as_ref()
        .filter(|kind| !kind.is_empty())
        .map(|kind| format!("*{kind}*"))
        .into_iter()
        .chain([format!("# {}", report.title), report.summary.clone()])
        .chain(report.blocks.iter().map(block_markdown))
        .chain(sources.into_iter().flatten())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

pub fn block_html(block: &ReportBlock) -> String {
    let e = escape_html;
    let lis = |items: &[String]| {
        items
            .iter()
            .map(|item| format!("<li>{}</li>", e(item)))
            .collect::<String>()
    };
    match block {
        ReportBlock::Heading { text, level } => {
            let level = if *level == 3 { 3 } else { 2 };
            format!("<h{level}>{}</h{level}>", e(text))
        }
        ReportBlock::Paragraph { text } => format!("<p>{}</p>", e(text)),
        ReportBlock::List { items, ordered } => {
            let tag = if *ordered { "ol" } else { "ul" };
            format!("<{tag}>{}</{tag}>", lis(items))
        }
        ReportBlock::Quote { text } => format!("<blockquote>{}</blockquote>", e(text)),
        ReportBlock::Callout { text } => format!(r#"<div class="callout">{}</div>"#, e(text)),
        ReportBlock::Table { headers, rows } => {
            let headers = headers
                .iter()
                .map(|header| format!("<th>{}</th>", e(header)))
                .collect::<String>();
            let rows = rows
                .iter()
                .map(|row| {
                    format!(
                        "<tr>{}</tr>",
                        row.iter()
                            .map(|cell| format!("<td>{}</td>", e(cell)))
                            .collect::<String>()
                    )
                })
                .collect::<String>();
            format!(
                r#"<div class="table"><table><thead><tr>{headers}</tr></thead><tbody>{rows}</tbody></table></div>"#
            )
        }
        ReportBlock::Spacer => r#"<div class="spacer"></div>"#.to_owned(),
        ReportBlock::Divider => "<hr>".to_owned(),
        ReportBlock::Stats { items } => {
            let items = items.iter().map(|item| format!(r#"<div class="stat"><div class="stat-value">{}</div><div class="stat-label">{}</div></div>"#,e(&item.value),e(&item.label))).collect::<String>();
            format!(r#"<div class="stats">{items}</div>"#)
        }
        ReportBlock::Timeline { items } => {
            let items = items
                .iter()
                .map(|item| {
                    format!(
                        r#"<li><div class="when">{}</div><div>{}</div></li>"#,
                        e(&item.when),
                        e(&item.text)
                    )
                })
                .collect::<String>();
            format!(r#"<ol class="timeline">{items}</ol>"#)
        }
        ReportBlock::Proscons { pros, cons } => format!(
            r#"<div class="proscons"><div class="pros"><div class="side">Pros</div><ul>{}</ul></div><div class="cons"><div class="side">Cons</div><ul>{}</ul></div></div>"#,
            lis(pros),
            lis(cons)
        ),
        ReportBlock::Cards { items } => {
            let items = items
                .iter()
                .map(|item| {
                    format!(
                        r#"<div class="card"><div class="card-title">{}</div><div>{}</div></div>"#,
                        e(&item.title),
                        e(&item.text)
                    )
                })
                .collect::<String>();
            format!(r#"<div class="cards">{items}</div>"#)
        }
        ReportBlock::Steps { items } => {
            let items = items
                .iter()
                .map(|item| {
                    format!(
                        r#"<li><div class="step-title">{}</div><div>{}</div></li>"#,
                        e(&item.title),
                        e(&item.text)
                    )
                })
                .collect::<String>();
            format!(r#"<ol class="steps">{items}</ol>"#)
        }
        ReportBlock::Quiz { items } => {
            let items = items
                .iter()
                .map(|item| {
                    format!(
                        "<li><details><summary>{}</summary><p>{}</p></details></li>",
                        e(&item.question),
                        e(&item.answer)
                    )
                })
                .collect::<String>();
            format!(r#"<ol class="quiz">{items}</ol>"#)
        }
    }
}

pub fn report_html(report: &Report, css: &str) -> String {
    let title = escape_html(&report.title);
    let theme = escape_html(&report.theme);
    let optional = |class: &str, value: &str| {
        if value.is_empty() {
            String::new()
        } else {
            format!("<p class=\"{class}\">{}</p>", escape_html(value))
        }
    };
    let kind = optional("kind", report.kind.as_deref().unwrap_or(""));
    let summary = optional("summary", &report.summary);
    let blocks = report
        .blocks
        .iter()
        .map(block_html)
        .collect::<Vec<_>>()
        .join("\n");
    let sources = report
        .sources
        .as_ref()
        .filter(|items| !items.is_empty())
        .map(|items| {
            let items = items
                .iter()
                .map(|source| {
                    format!(
                        r#"<li value="{}"><span>{}</span> <span class="source-url">{}</span></li>"#,
                        source.n,
                        escape_html(&source_name(source)),
                        escape_html(&source.url)
                    )
                })
                .collect::<String>();
            format!(r#"<section class="sources"><h2>Sources</h2><ol>{items}</ol></section>"#)
        })
        .unwrap_or_default();
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>{title}</title>
<style>
{css}
body {{ margin: 0; padding: 40px 24px; background: var(--sc-surface); color: var(--sc-text); font-family: var(--sc-font-sans); font-size: var(--sc-text-sm); }}
.sc-report {{ max-width: 720px; margin: 0 auto; }}
@media print {{ body {{ padding: 0; }} .sc-report {{ max-width: none; }} }}
</style>
</head>
<body>
<article class="sc-report" data-theme="{theme}">
{kind}
<h1>{title}</h1>
{summary}
{blocks}
{sources}
</article>
</body>
</html>
"#
    )
}

pub const REPORT_INSTRUCTIONS: &str = r###"Usually answer in normal text. When the answer is long, a plan, a comparison or an overview of a topic, write a report instead: a short sentence introducing it, then one fenced block tagged scterra-report holding only JSON.

```scterra-report
{"title":"Title","summary":"One sentence.","theme":"clean","blocks":[
{"type":"heading","level":2,"text":"Section"},
{"type":"paragraph","text":"Plain text."},
{"type":"list","ordered":false,"items":["One","Two"]},
{"type":"table","headers":["A","B"],"rows":[["1","2"]]},
{"type":"callout","text":"Something important."},
{"type":"quote","text":"A quotation."},
{"type":"stats","items":[{"value":"42%","label":"What it measures"}]},
{"type":"timeline","items":[{"when":"2024","text":"What happened"}]},
{"type":"proscons","pros":["A strength"],"cons":["A weakness"]},
{"type":"cards","items":[{"title":"Short title","text":"A sentence or two."}]},
{"type":"steps","items":[{"title":"Do this","text":"How, briefly."}]},
{"type":"quiz","items":[{"question":"A question to test yourself","answer":"Its answer"}]},
{"type":"spacer"},
{"type":"divider"}
]}
```

Everything goes in the one blocks array. When asked for slides, parts or sections, start each with a heading block (such as "Slide 1: ...") followed by its blocks; never make a separate slides or sections list. Use stats for a few key figures, timeline for dates in order, proscons for trade-offs, cards for a grid of 2 to 6 short notes, steps for instructions, and quiz for practice questions with their answers. Only use them where they fit, and never invent figures. "kind" is optional: a short label for what sort of report it is.

Theme is clean for general use, editorial for long reading, brief for short decisions, modern for bold overviews, magazine for features and stories, academic for formal or scholarly writing, or notebook for study notes. Heading levels are 2 or 3. All text is plain: never write HTML, CSS, Markdown or styling, because the design is applied for you.

The block must be valid JSON. Use straight double quotes, escape any double quote inside text as \", write line breaks as \n, and leave no trailing commas. Write each block on its own line, as above, and close every bracket and brace you open, taking care after a table's rows. Don't put backticks or code fences inside text. Stay under about 1,500 words so the report isn't cut off, and write the whole block before any closing remarks."###;
