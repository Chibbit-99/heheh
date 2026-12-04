use std::{borrow::Cow, fmt::Write, sync::LazyLock};

use regex::Regex;
use serde_json::Value;
use url::Url;

use super::reader::escape_html;

pub const MAX_JSON_CHARS: usize = 8_000_000;
const MAX_TREE_NODES: usize = 20_000;
const MAX_FORMATTED_BYTES: usize = 256 * 1024;
const TOOLBAR_SCRIPT: &str = include_str!("json_viewer_toolbar.js");
const TOOLBAR_HASH: &str = "19RqUbJ9qYL+kRPFyfoL1tOO8AdkBspyMoFgf/0C6JI=";
const STYLE_HASH: &str = "TK3hnYC1vhpWINdxSAB8GodTSXGuRIyaHdp2NzfdIqI=";

fn canonical_inline(source: &'static str) -> Cow<'static, str> {
    // HTML normalizes CRLF before checking CSP hashes, including on Windows checkouts.
    if source.contains("\r\n") {
        Cow::Owned(source.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(source)
    }
}

const STYLE: &str = r#"
:root { color-scheme: light dark; --bg:#fff; --bar:#f6f7f9; --text:#1b1d21; --muted:#6b7280; --line:#e4e6eb; --key:#7c3aed; --string:#0f7b46; --number:#1d4ed8; --literal:#b45309; --hover:#eef0f3; --accent:#0f766e; }
@media (prefers-color-scheme:dark) { :root { --bg:#16181c; --bar:#1d2025; --text:#e6e8eb; --muted:#9aa1ab; --line:#2b2f36; --key:#c4b5fd; --string:#6ee7b7; --number:#93c5fd; --literal:#fcd34d; --hover:#23272d; --accent:#5eead4; } }
body { margin:0; color:var(--text); background:var(--bg); font:13px/1.6 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace; }
header { position:sticky; top:0; display:flex; gap:12px; padding:6px 12px; background:var(--bar); border-bottom:1px solid var(--line); font-family:system-ui,sans-serif; }
header span,.hint { color:var(--muted); }
header { align-items:center; flex-wrap:wrap; }
#json-controls:not([hidden]) { display:flex; flex-wrap:wrap; gap:6px; }
#json-controls button { font:inherit; cursor:pointer; }
#json-controls button[aria-pressed="true"] { color:var(--accent); font-weight:600; }
#json-controls button:disabled { cursor:default; }
.json-toolbar-ready #json-tree > summary,.json-toolbar-ready #json-raw > summary { display:none; }
.tree,.raw { padding:10px 16px 32px; overflow-wrap:anywhere; }
.raw pre { white-space:pre-wrap; }
.tree details,.row { padding-left:16px; }
.tree summary,.row { border-radius:4px; }
summary { cursor:pointer; }
summary:hover,.row:hover { background:var(--hover); }
:focus-visible { outline:2px solid var(--accent); outline-offset:1px; }
.key { color:var(--key); } .string { color:var(--string); } .number { color:var(--number); } .literal { color:var(--literal); }
a { color:inherit; text-decoration:underline; text-decoration-color:var(--muted); text-underline-offset:2px; }
"#;

#[derive(Debug)]
pub struct JsonDocument {
    pub raw: String,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnsupportedJson {
    Address,
    ContentType,
    Size,
    Syntax,
}

pub fn parse_document(
    url: &Url,
    content_type: &str,
    raw: &str,
) -> Result<JsonDocument, UnsupportedJson> {
    static MIME_TYPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(application|text)/([\w.+-]*\+)?json$").unwrap());
    if !matches!(url.scheme(), "http" | "https" | "file") {
        return Err(UnsupportedJson::Address);
    }
    if !MIME_TYPE.is_match(content_type.split(';').next().unwrap_or_default().trim()) {
        return Err(UnsupportedJson::ContentType);
    }
    if raw.trim().is_empty() || raw.encode_utf16().count() > MAX_JSON_CHARS {
        return Err(UnsupportedJson::Size);
    }
    let value = serde_json::from_str(raw).map_err(|_| UnsupportedJson::Syntax)?;
    Ok(JsonDocument {
        raw: raw.to_owned(),
        value,
    })
}

impl JsonDocument {
    pub fn bytes_label(&self) -> String {
        let bytes = self.raw.len();
        if bytes > 1024 * 1024 {
            format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
        } else if bytes > 1024 {
            format!("{} KB", (bytes + 512) / 1024)
        } else {
            format!("{bytes} bytes")
        }
    }

    pub fn render(&self) -> String {
        let mut tree = String::new();
        let mut remaining = MAX_TREE_NODES;
        append_node(&mut tree, &self.value, None, 0, &mut remaining);
        if remaining == 0 {
            tree.push_str("<p class=\"hint\">Open Raw to see the full document.</p>");
        }
        let bytes = self.bytes_label();
        let formatted = (self.raw.len() <= MAX_FORMATTED_BYTES)
            .then(|| serde_json::to_string_pretty(&self.value).ok())
            .flatten();
        let raw = formatted.as_deref().unwrap_or(&self.raw);
        let raw_html = escape_html(raw);
        let style = canonical_inline(STYLE);
        let toolbar_script = canonical_inline(TOOLBAR_SCRIPT);
        // Large documents normally display their original text; do not duplicate it unless
        // the Raw display differs or HTML parsing would normalize a character.
        let original = if raw != self.raw || self.raw.contains(['\r', '\0']) {
            let encoded = serde_json::to_string(&self.raw).expect("a string serializes as JSON");
            format!(
                r#"<template id="json-original">{}</template>"#,
                escape_html(&encoded)
            )
        } else {
            String::new()
        };
        format!(
            r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'sha256-{STYLE_HASH}'; script-src 'sha256-{TOOLBAR_HASH}'; base-uri 'none'; form-action 'none'">
<title>JSON</title><style>{style}</style></head><body>
<header><strong>JSON</strong><span>{bytes}</span>
<div id="json-controls" role="group" aria-label="JSON viewer" hidden>
<button type="button" id="json-show-tree" aria-pressed="true">Tree</button>
<button type="button" id="json-show-raw" aria-pressed="false">Raw</button>
<button type="button" id="json-expand">Expand all</button>
<button type="button" id="json-collapse">Collapse all</button>
<button type="button" id="json-copy">Copy</button>
</div></header>
<details id="json-tree" class="tree" open><summary>Tree</summary>{tree}</details>
<details id="json-raw" class="raw"><summary>Raw</summary><pre><span id="json-raw-text">{raw_html}</span></pre></details>
{original}
<script>{toolbar_script}</script></body></html>"#
        )
    }
}

enum NodeLabel<'a> {
    Index(usize),
    Key(&'a str),
}

fn append_node(
    output: &mut String,
    value: &Value,
    label: Option<NodeLabel<'_>>,
    depth: usize,
    remaining: &mut usize,
) {
    if *remaining == 0 {
        return;
    }
    *remaining -= 1;
    let label = match label {
        Some(NodeLabel::Index(index)) => format!("<span class=\"hint\">{index}: </span>"),
        Some(NodeLabel::Key(key)) => format!(
            "<span class=\"key\">{}: </span>",
            escape_html(&Value::String(key.into()).to_string())
        ),
        None => String::new(),
    };
    if let Some((count, word, open, close)) = match value {
        Value::Array(items) => Some((items.len(), "item", "[", "]")),
        Value::Object(keys) => Some((keys.len(), "key", "{", "}")),
        _ => None,
    } {
        let expanded = if depth < 2 { " open" } else { "" };
        let plural = if count == 1 { "" } else { "s" };
        let _ = write!(
            output,
            "<details{expanded}><summary>{label}<span class=\"hint\">{open}{count} {word}{plural}{close}</span></summary>"
        );
        match value {
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    if *remaining == 0 {
                        break;
                    }
                    append_node(
                        output,
                        item,
                        Some(NodeLabel::Index(index)),
                        depth + 1,
                        remaining,
                    );
                }
            }
            Value::Object(keys) => {
                for (key, item) in keys {
                    if *remaining == 0 {
                        break;
                    }
                    append_node(
                        output,
                        item,
                        Some(NodeLabel::Key(key)),
                        depth + 1,
                        remaining,
                    );
                }
            }
            _ => unreachable!(),
        }
        output.push_str("</details>");
        return;
    }
    let class = match value {
        Value::String(_) => "string",
        Value::Number(_) => "number",
        _ => "literal",
    };
    let text = escape_html(&value.to_string());
    let _ = write!(output, "<div class=\"row\">{label}<span class=\"{class}\">");
    if let Some(link) = value.as_str().filter(|link| {
        !link.chars().any(char::is_whitespace)
            && (link.starts_with("https://") || link.starts_with("http://"))
            && Url::parse(link).is_ok()
    }) {
        let href = escape_html(link);
        let _ = write!(
            output,
            r#"<a href="{href}" target="_blank" rel="noopener noreferrer">{text}</a>"#
        );
    } else {
        output.push_str(&text);
    }
    output.push_str("</span></div>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use url::Url;

    fn url(address: &str) -> Url {
        Url::parse(address).unwrap()
    }

    #[test]
    fn rejects_non_web_schemes() {
        assert_eq!(
            parse_document(
                &url("ftp://example.test/x"),
                "application/json",
                "{\"a\":1}"
            )
            .unwrap_err(),
            UnsupportedJson::Address
        );
    }

    #[test]
    fn rejects_unknown_content_type() {
        assert_eq!(
            parse_document(&url("https://example.test/x"), "text/html", "{\"a\":1}").unwrap_err(),
            UnsupportedJson::ContentType
        );
    }

    #[test]
    fn accepts_json_content_types() {
        for ct in ["application/json", "text/json", "application/vnd.api+json"] {
            assert!(parse_document(&url("https://example.test/x"), ct, "{\"a\":1}").is_ok());
        }
    }

    #[test]
    fn rejects_empty_and_invalid_bodies() {
        assert_eq!(
            parse_document(&url("https://example.test/x"), "application/json", "   ").unwrap_err(),
            UnsupportedJson::Size
        );
        assert_eq!(
            parse_document(
                &url("https://example.test/x"),
                "application/json",
                "{not json"
            )
            .unwrap_err(),
            UnsupportedJson::Syntax
        );
    }

    #[test]
    fn parses_into_a_renderable_document() {
        let doc = parse_document(
            &url("https://example.test/x"),
            "application/json",
            "{\"name\":\"x\"}",
        )
        .unwrap();
        assert_eq!(doc.value["name"], json!("x"));
        let html = doc.render();
        assert!(html.contains("JSON"));
        assert!(html.contains("name"));
    }

    #[test]
    fn sizes_bytes_human_readably() {
        let doc = parse_document(&url("https://example.test/x"), "application/json", "1").unwrap();
        assert_eq!(doc.bytes_label(), "1 bytes");
        let doc = parse_document(
            &url("https://example.test/x"),
            "application/json",
            &format!("\"{}\"", "a".repeat(2046)),
        )
        .unwrap();
        assert_eq!(doc.bytes_label(), "2 KB");
        let doc = parse_document(
            &url("https://example.test/x"),
            "application/json",
            &format!("\"{}\"", "a".repeat(2_000_000)),
        )
        .unwrap();
        assert_eq!(doc.bytes_label(), "1.9 MB");
    }

    #[test]
    fn generated_toolbar_uses_only_its_hash_pinned_assets() {
        fn assert_hash(source: &str, encoded: &str) {
            const BASE64: &[u8] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut bits = 0;
            let mut accumulator = 0u16;
            let mut bytes = Vec::new();
            for ch in encoded.bytes().take_while(|&ch| ch != b'=') {
                let digit = BASE64
                    .iter()
                    .position(|&candidate| candidate == ch)
                    .unwrap() as u16;
                accumulator = (accumulator << 6) | digit;
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    bytes.push((accumulator >> bits) as u8);
                }
            }
            assert_eq!(
                bytes.as_slice(),
                ring::digest::digest(&ring::digest::SHA256, source.as_bytes()).as_ref()
            );
        }

        let doc =
            parse_document(&url("https://example.test/data"), "application/json", "1").unwrap();
        let html = doc.render();
        assert!(html.contains(&format!("script-src 'sha256-{TOOLBAR_HASH}'")));
        assert!(html.contains(&format!("style-src 'sha256-{STYLE_HASH}'")));
        assert!(html.contains("default-src 'none'"));
        assert!(!html.contains("'unsafe-inline'"));
        assert!(!html.contains("'unsafe-eval'"));
        let script = canonical_inline(TOOLBAR_SCRIPT);
        let style = canonical_inline(STYLE);
        assert_hash(&script, TOOLBAR_HASH);
        assert_hash(&style, STYLE_HASH);
        assert!(html.contains(&format!("<script>{script}</script>")));
        assert!(html.contains(&format!("<style>{style}</style>")));
        assert_eq!(canonical_inline("a\r\nb\r\n"), "a\nb\n");
        assert!(html.contains(r#"<details id="json-tree" class="tree" open>"#));
        assert!(html.contains(r#"<details id="json-raw" class="raw">"#));
        for text in ["Tree", "Raw", "Expand all", "Collapse all", "Copy"] {
            assert!(html.contains(&format!(">{text}</button>")));
        }
    }

    #[test]
    fn original_text_roundtrips_without_creating_html_from_payload() {
        let raw = "\r\n{\"value\":\"</script></template><b>fixture &amp; 😺</b>\"}\r\n";
        let doc =
            parse_document(&url("https://example.test/data"), "application/json", raw).unwrap();
        let html = doc.render();
        assert_eq!(html.matches("<script>").count(), 1);
        assert_eq!(html.matches("</script>").count(), 1);
        assert!(!html.contains("<b>fixture"));
        let encoded = html
            .split_once(r#"<template id="json-original">"#)
            .unwrap()
            .1
            .split_once("</template>")
            .unwrap()
            .0;
        let decoded = encoded
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&");
        assert_eq!(serde_json::from_str::<String>(&decoded).unwrap(), raw);
    }

    #[test]
    fn large_raw_text_does_not_duplicate_copy_payload_or_drop_leading_lf() {
        let raw = format!("\n\"{}\"", "x".repeat(MAX_FORMATTED_BYTES));
        let doc =
            parse_document(&url("https://example.test/data"), "application/json", &raw).unwrap();
        let html = doc.render();
        assert!(html.contains("<pre><span id=\"json-raw-text\">\n&quot;"));
        assert!(!html.contains(r#"<template id="json-original">"#));
    }

    #[test]
    fn expanding_the_tree_never_requires_nodes_beyond_the_existing_budget() {
        let raw = format!("[{}null]", "null,".repeat(MAX_TREE_NODES));
        let doc =
            parse_document(&url("https://example.test/data"), "application/json", &raw).unwrap();
        let html = doc.render();
        assert_eq!(
            html.matches(r#"<div class="row">"#).count(),
            MAX_TREE_NODES - 1
        );
        assert!(html.contains("Open Raw to see the full document."));
    }
}
