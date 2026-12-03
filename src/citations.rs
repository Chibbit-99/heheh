use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use regex::{Captures, Regex};
use std::sync::LazyLock;
use url::Url;

const MAX_QUOTE: usize = 240;
const CITE_PREFIX: &str = "#sc-cite-";
const TIME_PREFIX: &str = "#sc-time-";

// encodeURIComponent leaves these punctuation characters unescaped.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');
const DIRECTIVE: &AsciiSet = &COMPONENT.add(b'-');
const JS_SPACE: &str = r"[\x09-\x0D\x20\u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
static CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s:\x60{3}.*?(?:\x60{3}|\z))|\x60[^\x60\n]*\x60").unwrap());
static QUOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"\[([0-9]{{1,2}}){JS_SPACE}*:{JS_SPACE}*["“]([^"”\n\]]{{1,240}})["”]\]"#
    ))
    .unwrap()
});
static GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\[([0-9]{{1,2}}(?:{JS_SPACE}*,{JS_SPACE}*[0-9]{{1,2}})*)\]"
    ))
    .unwrap()
});
static TIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[((?:[0-9]{1,2}:)?[0-9]{1,2}:[0-9]{2})\]").unwrap());

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextSource {
    Page,
    Transcript,
    Pdf,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationSource {
    pub n: u64,
    pub tab_id: Option<i64>,
    pub title: String,
    pub url: String,
    pub kind: ContextSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationTarget {
    pub quote: Option<String>,
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationLink {
    pub n: u64,
    pub target: CitationTarget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CitationOptions {
    pub sources: usize,
    pub timestamps: bool,
}

pub const CITATION_INSTRUCTIONS: &str = r#"Pages are numbered by the id on their <page> tag. When a sentence of your answer uses a page, cite it straight after, as [1]. Where you can, add a few words copied exactly from the page, as [1: "exact words from it"], so the person can jump to that spot. Keep quotes under 12 words, and never make one up. Video transcripts have a time at the start of each line, like [1:23]; cite moments in a video the same way, as [1:23]. Leave out citations when no page was given."#;

fn js_whitespace(ch: char) -> bool {
    ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
}

fn prefix_utf16(text: &str, mut limit: usize) -> &str {
    for (index, ch) in text.char_indices() {
        if ch.len_utf16() > limit {
            return &text[..index];
        }
        limit -= ch.len_utf16();
    }
    text
}

// Matches Number(...) for the non-negative integer inputs represented here.
fn read_integer(text: &str) -> Option<u64> {
    let text = text.trim_matches(js_whitespace);
    if text.is_empty() {
        return Some(0);
    }
    let radix = match text.as_bytes().get(..2) {
        Some(b"0x" | b"0X") => Some(16),
        Some(b"0o" | b"0O") => Some(8),
        Some(b"0b" | b"0B") => Some(2),
        _ => None,
    };
    if let Some(radix) = radix {
        return u64::from_str_radix(&text[2..], radix).ok();
    }
    if let Ok(value) = text.parse::<u64>() {
        return Some(value);
    }
    let value = text.parse::<f64>().ok()?;
    if value >= 0.0 && value < (u64::MAX as f64) && value.fract() == 0.0 {
        Some(value as u64)
    } else {
        None
    }
}

pub fn parse_timestamp(text: &str) -> Option<u64> {
    let mut fields = text.split(':');
    let first = read_integer(fields.next()?)?;
    let second = read_integer(fields.next()?)?;
    if second > 59 {
        return None;
    }
    let total = first.checked_mul(60)?.checked_add(second)?;
    if let Some(third) = fields.next() {
        let third = read_integer(third)?;
        if third > 59 || fields.next().is_some() {
            return None;
        }
        return total.checked_mul(60)?.checked_add(third);
    }
    Some(total)
}

pub fn format_timestamp(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = seconds % 3600 / 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn replace_unlinked(
    text: &str,
    pattern: &Regex,
    replacement: impl Fn(&Captures<'_>) -> Option<String>,
) -> String {
    let mut written = 0;
    let mut result = String::with_capacity(text.len());
    for capture in pattern.captures_iter(text) {
        let found = capture.get(0).unwrap();
        if text[found.end()..].starts_with('(') {
            continue;
        }
        if let Some(next) = replacement(&capture) {
            result.push_str(&text[written..found.start()]);
            result.push_str(&next);
            written = found.end();
        }
    }
    result.push_str(&text[written..]);
    result
}

fn link_prose(text: &str, options: CitationOptions) -> String {
    let mut out = text.to_owned();
    if options.sources > 0 {
        out = replace_unlinked(&out, &QUOTE, |m| {
            let n = &m[1];
            let number = n.parse::<usize>().ok()?;
            let quote = &m[2];
            if !(1..=options.sources).contains(&number)
                || !(2..=MAX_QUOTE).contains(&quote.encode_utf16().count())
            {
                return None;
            }
            let encoded = utf8_percent_encode(quote.trim_matches(js_whitespace), COMPONENT);
            Some(format!("[{n}]({CITE_PREFIX}{n}~{encoded})"))
        });
        out = replace_unlinked(&out, &GROUP, |m| {
            let numbers: Vec<_> = m[1]
                .split(',')
                .map(|number| number.trim_matches(js_whitespace).parse::<usize>())
                .collect::<Result<_, _>>()
                .ok()?;
            if numbers.iter().any(|n| !(1..=options.sources).contains(n)) {
                return None;
            }
            Some(
                numbers
                    .iter()
                    .map(|n| format!("[{n}]({CITE_PREFIX}{n})"))
                    .collect(),
            )
        });
    }
    if options.timestamps {
        out = replace_unlinked(&out, &TIME, |m| {
            let seconds = parse_timestamp(&m[1])?;
            Some(format!("[{}]({TIME_PREFIX}{seconds})", &m[1]))
        });
    }
    out
}

/// Link source numbers, exact quotes, and transcript times outside code spans.
pub fn link_citations(text: &str, options: CitationOptions) -> String {
    if options.sources == 0 && !options.timestamps {
        return text.to_owned();
    }
    let mut result = String::with_capacity(text.len());
    let mut previous = 0;
    for code in CODE.find_iter(text) {
        result.push_str(&link_prose(&text[previous..code.start()], options));
        result.push_str(code.as_str());
        previous = code.end();
    }
    result.push_str(&link_prose(&text[previous..], options));
    result
}

fn decode_component(value: &str) -> Option<String> {
    let mut bytes = value.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%'
            && !(bytes.next().is_some_and(|b| b.is_ascii_hexdigit())
                && bytes.next().is_some_and(|b| b.is_ascii_hexdigit()))
        {
            return None;
        }
    }
    let decoded = percent_decode_str(value).decode_utf8().ok()?;
    Some(prefix_utf16(&decoded, MAX_QUOTE).to_owned())
}

pub fn parse_citation_href(href: &str) -> Option<CitationLink> {
    if let Some(rest) = href.strip_prefix(CITE_PREFIX) {
        let mut fields = rest.split('~');
        let n = read_integer(fields.next()?)?;
        if n == 0 {
            return None;
        }
        let quote = fields
            .next()
            .filter(|quote| !quote.is_empty())
            .and_then(decode_component);
        return Some(CitationLink {
            n,
            target: CitationTarget {
                quote,
                seconds: None,
            },
        });
    }
    let seconds = read_integer(href.strip_prefix(TIME_PREFIX)?)?;
    Some(CitationLink {
        n: 0,
        target: CitationTarget {
            quote: None,
            seconds: Some(seconds),
        },
    })
}

pub fn is_citation_target(target: &CitationTarget) -> bool {
    target
        .quote
        .as_deref()
        .is_none_or(|quote| quote.encode_utf16().count() <= MAX_QUOTE)
        && target.seconds.is_none_or(|seconds| seconds < 360_000)
}

fn is_web_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    })
}

pub fn is_citation_source(source: &CitationSource) -> bool {
    source.url.encode_utf16().count() <= 8192
        && (is_web_scheme(&source.url)
            || source
                .url
                .split_once(':')
                .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("file")))
}

pub fn text_fragment_url(url: &str, quote: Option<&str>) -> String {
    if let (Some(quote), Ok(mut parsed)) =
        (quote.filter(|quote| !quote.is_empty()), Url::parse(url))
    {
        parsed.set_fragment(Some(&format!(
            ":~:text={}",
            utf8_percent_encode(quote, COMPONENT)
        )));
        return parsed.into();
    }
    url.to_owned()
}

pub fn video_time_url(url: &str, seconds: Option<u64>) -> String {
    let (Some(seconds), Ok(mut parsed)) = (seconds, Url::parse(url)) else {
        return url.to_owned();
    };
    let mut found = false;
    let mut pairs: Vec<_> = parsed
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    // URLSearchParams.set keeps its original position, while clearing duplicate keys.
    pairs.retain_mut(|(key, value)| {
        if key != "t" {
            true
        } else if found {
            false
        } else {
            *value = format!("{seconds}s");
            found = true;
            true
        }
    });
    if !found {
        pairs.push(("t".into(), format!("{seconds}s")));
    }
    parsed.query_pairs_mut().clear().extend_pairs(pairs);
    parsed.into()
}

pub fn highlight_link(page_url: &str, selection: &str) -> Option<String> {
    if !is_web_scheme(page_url) {
        return None;
    }
    let mut url = Url::parse(page_url).ok()?;
    let words: Vec<_> = selection
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .collect();
    let text = words.join(" ");
    if text.is_empty() {
        return None;
    }
    let fragment = if text.encode_utf16().count() <= 80 || words.len() <= 10 {
        format!(":~:text={}", utf8_percent_encode(&text, DIRECTIVE))
    } else {
        format!(
            ":~:text={},{}",
            utf8_percent_encode(&words[..5].join(" "), DIRECTIVE),
            utf8_percent_encode(&words[words.len() - 5..].join(" "), DIRECTIVE),
        )
    };
    url.set_fragment(Some(&fragment));
    Some(url.into())
}
