//! Search and readable-page extraction for the assistant's web context.

use std::{collections::HashSet, sync::LazyLock, time::Duration};

use futures_util::{StreamExt, future::join_all};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use regex::{Captures, Regex};
use reqwest::{Client, header};
use url::Url;

use super::context::{PageContext, prefix_units};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static web-search pattern")
}

/// Decode the named and numeric references supported by the original search parser.
pub fn decode_entities(text: &str) -> String {
    static ENTITY: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)&#x[0-9a-f]+;|&#\d+;|&\w+;"));
    ENTITY
        .replace_all(text, |caps: &Captures<'_>| {
            let whole = &caps[0];
            let name = &whole[1..whole.len() - 1];
            if let Some(number) = name.strip_prefix('#') {
                let (number, radix) = if let Some(hex) = number
                    .strip_prefix('x')
                    .or_else(|| number.strip_prefix('X'))
                {
                    (hex, 16)
                } else {
                    (number, 10)
                };
                return u32::from_str_radix(number, radix)
                    .ok()
                    .filter(|n| *n > 0)
                    .and_then(char::from_u32)
                    .map_or_else(|| whole.to_owned(), |ch| ch.to_string());
            }
            let value = match name {
                "#x2F" => Some("/"),
                _ => match name.to_ascii_lowercase().as_str() {
                    "amp" => Some("&"),
                    "lt" => Some("<"),
                    "gt" => Some(">"),
                    "quot" => Some("\""),
                    "apos" => Some("'"),
                    "nbsp" => Some(" "),
                    "mdash" => Some("—"),
                    "ndash" => Some("–"),
                    "hellip" => Some("…"),
                    "rsquo" => Some("’"),
                    "lsquo" => Some("‘"),
                    "rdquo" => Some("”"),
                    "ldquo" => Some("“"),
                    _ => None,
                },
            };
            value.unwrap_or(whole).to_owned()
        })
        .into_owned()
}

fn strip_tags(html: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]*>"));
    decode_entities(&TAG.replace_all(html, ""))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Unwrap DuckDuckGo redirects and reject its tracking links and non-web URLs.
pub fn result_address(href: &str) -> Option<String> {
    let raw = decode_entities(href);
    let absolute = if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        format!("https://duckduckgo.com{raw}")
    } else {
        raw
    };
    let url = Url::parse(&absolute).ok()?;
    let host = url.host_str().unwrap_or("");
    let target = if host.ends_with("duckduckgo.com") {
        url.query_pairs()
            .find(|(key, _)| key == "uddg")
            .map(|(_, value)| value.into_owned())?
    } else {
        absolute
    };
    let real = Url::parse(&target).ok()?;
    if !matches!(real.scheme(), "http" | "https")
        || real.host_str().unwrap_or("").ends_with("duckduckgo.com")
        || real.path().ends_with("/y.js")
    {
        return None;
    }
    Some(real.to_string())
}

/// Parse both the normal and lite HTML search layouts.
pub fn parse_results(html: &str) -> Vec<SearchResult> {
    static FULL: LazyLock<Regex> = LazyLock::new(|| {
        re(r#"(?is)<a[^>]*class="[^"]*result__a[^"]*"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#)
    });
    static LITE: LazyLock<Regex> = LazyLock::new(|| {
        re(r#"(?is)<a[^>]*href="([^"]+)"[^>]*class=['"]result-link['"][^>]*>(.*?)</a>"#)
    });
    static FULL_SNIPPET: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?is)class="[^"]*result__snippet[^"]*"[^>]*>(.*?)</(?:a|td|div)>"#));
    static LITE_SNIPPET: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?is)class=['"]result-snippet['"][^>]*>(.*?)</td>"#));
    fn collect(html: &str, pattern: &Regex, snippet: &Regex) -> Vec<SearchResult> {
        let captures: Vec<_> = pattern.captures_iter(html).collect();
        let mut seen = HashSet::new();
        let mut results = Vec::new();
        for (index, item) in captures.iter().enumerate() {
            let Some(url) = result_address(&item[1]) else {
                continue;
            };
            if item[2].is_empty() || !seen.insert(url.clone()) {
                continue;
            }
            let start = item.get(0).unwrap().end();
            let end = captures
                .get(index + 1)
                .and_then(|next| next.get(0))
                .map_or(html.len(), |next| next.start());
            let summary = snippet
                .captures(&html[start..end])
                .and_then(|cap| cap.get(1))
                .map_or("", |cap| cap.as_str());
            results.push(SearchResult {
                url,
                title: strip_tags(&item[2]),
                snippet: strip_tags(summary),
            });
        }
        results
    }
    let full = collect(html, &FULL, &FULL_SNIPPET);
    if full.is_empty() {
        collect(html, &LITE, &LITE_SNIPPET)
    } else {
        full
    }
}

/// Extract page text without executing scripts or including navigation and page furniture.
pub fn html_to_text(html: &str) -> (String, String) {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<title[^>]*>(.*?)</title>"));
    static MAIN: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<main\b.*</main>"));
    static ARTICLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<article\b.*</article>"));
    static ARTICLE_START: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<article\b"));
    static BODY: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<body\b.*</body>"));
    static REMOVE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            "script", "style", "noscript", "svg", "template", "iframe", "nav", "footer", "aside",
            "form",
        ]
        .into_iter()
        .map(|tag| re(&format!(r"(?is)<{tag}\b.*?</{tag}>")))
        .collect()
    });
    static HEADER: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<header\b.*?</header>"));
    static HEADLINE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<h1\b"));
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<!--.*?-->"));
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)<(?:br|/p|/div|/li|/h[1-6]|/tr|/section|/article)\b[^>]*>"));
    static LIST: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<li\b[^>]*>"));
    static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]*>"));
    static SPACE: LazyLock<Regex> = LazyLock::new(|| re("[ \\t\\x0c\\x0b\\u{00a0}]+"));
    let title = TITLE
        .captures(html)
        .and_then(|m| m.get(1))
        .map_or_else(String::new, |m| strip_tags(m.as_str()));
    let selected = MAIN
        .find(html)
        .or_else(|| {
            (ARTICLE_START.find_iter(html).count() == 1)
                .then(|| ARTICLE.find(html))
                .flatten()
        })
        .or_else(|| BODY.find(html))
        .map_or(html, |m| m.as_str());
    let mut body = selected.to_owned();
    for pattern in REMOVE.iter() {
        body = pattern.replace_all(&body, " ").into_owned();
    }
    body = HEADER
        .replace_all(&body, |m: &Captures<'_>| {
            if HEADLINE.is_match(&m[0]) {
                m[0].to_owned()
            } else {
                " ".into()
            }
        })
        .into_owned();
    body = COMMENT.replace_all(&body, " ").into_owned();
    body = BREAK.replace_all(&body, "\n").into_owned();
    body = LIST.replace_all(&body, "\n• ").into_owned();
    body = TAG.replace_all(&body, " ").into_owned();
    let text = decode_entities(&body)
        .split('\n')
        .map(|line| SPACE.replace_all(line, " ").trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    (title, text)
}

const SEARCH_TIMEOUT: Duration = Duration::from_secs(10);
const PAGE_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_PAGE_UNITS: usize = 1_500_000;
const PAGE_CHARS: usize = 9_000;
pub const DEFAULT_RESULTS_READ: usize = 4;
const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recency {
    Day,
    Week,
    Month,
}
impl Recency {
    fn code(self) -> &'static str {
        match self {
            Self::Day => "d",
            Self::Week => "w",
            Self::Month => "m",
        }
    }
}

/// The caller supplies a cookie-free client; the native browser session is not connected yet.
pub struct WebSearch {
    client: Client,
    test_endpoint: Option<String>,
}
impl WebSearch {
    pub fn new(client: Client, test_endpoint: Option<String>) -> Self {
        Self {
            client,
            test_endpoint,
        }
    }

    /// Use the original's local search fixture only when end-to-end mode is enabled.
    pub fn from_environment(client: Client) -> Self {
        let test_mode = std::env::var("SCB_E2E").is_ok_and(|value| !value.is_empty());
        let endpoint = std::env::var("SCB_SEARCH_URL")
            .ok()
            .filter(|value| test_mode && !value.is_empty());
        Self::new(client, endpoint)
    }

    /// Search the full page first; only production searches fall back to the lite page.
    pub async fn search(
        &self,
        query: &str,
        recency: Option<Recency>,
    ) -> Result<Vec<SearchResult>, reqwest::Error> {
        let compact = query.split_whitespace().collect::<Vec<_>>().join(" ");
        let query = prefix_units(&compact, 300);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut form = vec![("q", query)];
        if let Some(recency) = recency {
            form.push(("df", recency.code()));
        }
        let endpoint = self
            .test_endpoint
            .as_deref()
            .unwrap_or("https://html.duckduckgo.com/html/");
        let full = self
            .client
            .post(endpoint)
            .timeout(SEARCH_TIMEOUT)
            .header(header::ACCEPT, "text/html")
            .form(&form)
            .send()
            .await;
        if let Ok(response) = full
            && response.status().is_success()
            && let Ok(html) = response.text().await
        {
            let results = parse_results(&html);
            if !results.is_empty() {
                return Ok(results);
            }
        }
        if self.test_endpoint.is_some() {
            return Ok(Vec::new());
        }
        let response = self
            .client
            .get("https://lite.duckduckgo.com/lite/")
            .timeout(SEARCH_TIMEOUT)
            .header(header::ACCEPT, "text/html")
            .query(&form)
            .send()
            .await?
            .error_for_status()?;
        Ok(parse_results(&response.text().await?))
    }

    /// Read a result without running its scripts, rejecting non-text and oversized pages.
    pub async fn read_result(&self, result: &SearchResult) -> Option<PageContext> {
        let response = self
            .client
            .get(&result.url)
            .timeout(PAGE_TIMEOUT)
            .header(header::ACCEPT, "text/html,application/xhtml+xml")
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)?
            .to_str()
            .ok()?
            .to_ascii_lowercase();
        if !content_type.contains("html") && !content_type.contains("text/plain") {
            return None;
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_PAGE_UNITS as u64)
        {
            return None;
        }
        let mut bytes = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.ok()?;
            let remaining = (MAX_PAGE_UNITS * 4).saturating_sub(bytes.len());
            bytes.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
            if bytes.len() >= MAX_PAGE_UNITS * 4 {
                break;
            }
        }
        let body = String::from_utf8_lossy(&bytes);
        let (title, text) = html_to_text(prefix_units(&body, MAX_PAGE_UNITS));
        if text.encode_utf16().count() < 200 {
            return None;
        }
        Some(PageContext {
            title: if title.is_empty() {
                result.title.clone()
            } else {
                title
            },
            url: result.url.clone(),
            text: prefix_units(&text, PAGE_CHARS).into(),
            id: None,
        })
    }

    /// Search pinned sites first, filter disabled sites, and append the result list as a source.
    pub async fn web_context(
        &self,
        query: &str,
        is_site_off: impl Fn(&str) -> bool,
        recency: Option<Recency>,
        read: usize,
        sites: &[String],
    ) -> Result<Vec<PageContext>, reqwest::Error> {
        let mut results = self
            .search_context_results(query, &is_site_off, recency, read, sites)
            .await?;
        if results.is_empty() && recency.is_some() {
            results = self
                .search_context_results(query, &is_site_off, None, read, sites)
                .await?;
        }
        if results.is_empty() {
            return Ok(Vec::new());
        }
        let mut pages: Vec<_> = join_all(
            results
                .iter()
                .take(read)
                .map(|result| self.read_result(result)),
        )
        .await
        .into_iter()
        .flatten()
        .collect();
        let text = results
            .iter()
            .enumerate()
            .map(|(index, result)| {
                format!(
                    "{}. {}\n{}\n{}",
                    index + 1,
                    result.title,
                    result.url,
                    result.snippet
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let query_url = format!(
            "https://duckduckgo.com/?q={}",
            utf8_percent_encode(prefix_units(query, 300), URI_COMPONENT)
        );
        pages.push(PageContext {
            title: format!("Web search: {}", prefix_units(query, 80)),
            url: query_url,
            text,
            id: None,
        });
        Ok(pages)
    }

    async fn search_context_results(
        &self,
        query: &str,
        is_site_off: &impl Fn(&str) -> bool,
        recency: Option<Recency>,
        read: usize,
        sites: &[String],
    ) -> Result<Vec<SearchResult>, reqwest::Error> {
        let mut combined = Vec::new();
        for site in sites.iter().take(5) {
            let results = self
                .search(&format!("{query} site:{site}"), recency)
                .await
                .unwrap_or_default();
            combined.extend(results.into_iter().take(2));
        }
        match self.search(query, recency).await {
            Ok(results) => combined.extend(results),
            Err(error) if combined.is_empty() => return Err(error),
            Err(_) => {}
        }
        let mut seen = HashSet::new();
        Ok(combined
            .into_iter()
            .filter(|result| seen.insert(result.url.clone()) && !is_site_off(&result.url))
            .take(8usize.max(read.saturating_add(2)))
            .collect())
    }
}
