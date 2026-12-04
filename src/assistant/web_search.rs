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

fn js_whitespace(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn compact_whitespace(text: &str) -> String {
    text.split(js_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

// Intentional Rust boundary behavior: JavaScript's slice can leave a lone
// surrogate, which a Rust String cannot represent. At this UTF-8 boundary a
// split pair becomes U+FFFD, preserving the sliced UTF-16 length and matching
// JavaScript's conversion to a UTF-8/USVString value.
fn utf16_prefix_lossy(text: &str, units: usize) -> String {
    let prefix = prefix_units(text, units);
    let used = prefix.encode_utf16().count();
    let split_pair = text[prefix.len()..]
        .chars()
        .next()
        .is_some_and(|ch| ch.len_utf16() == 2 && used + 1 == units);
    if split_pair {
        format!("{prefix}\u{fffd}")
    } else {
        prefix.to_owned()
    }
}

// encodeURIComponent throws URIError if JS slice leaves a lone surrogate.
fn uri_query_prefix(text: &str, units: usize) -> Result<&str, &'static str> {
    let prefix = prefix_units(text, units);
    let used = prefix.encode_utf16().count();
    if text[prefix.len()..]
        .chars()
        .next()
        .is_some_and(|ch| ch.len_utf16() == 2 && used + 1 == units)
    {
        Err("URI malformed")
    } else {
        Ok(prefix)
    }
}

fn configured_test_endpoint() -> Option<String> {
    let test_mode = std::env::var("SCB_E2E").is_ok_and(|value| !value.is_empty());
    std::env::var("SCB_SEARCH_URL")
        .ok()
        .filter(|value| test_mode && !value.is_empty())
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
    compact_whitespace(&decode_entities(&TAG.replace_all(html, "")))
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
        .map(|line| {
            SPACE
                .replace_all(line, " ")
                .trim_matches(js_whitespace)
                .to_owned()
        })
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
        Self::new(client, configured_test_endpoint())
    }

    /// Search the full page first; only production searches fall back to the lite page.
    pub async fn search(
        &self,
        query: &str,
        recency: Option<Recency>,
    ) -> Result<Vec<SearchResult>, reqwest::Error> {
        let compact = compact_whitespace(query);
        let query = utf16_prefix_lossy(&compact, 300);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut form = vec![("q", query.as_str())];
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
        let (title, text) = html_to_text(&utf16_prefix_lossy(&body, MAX_PAGE_UNITS));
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
            text: utf16_prefix_lossy(&text, PAGE_CHARS),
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
    ) -> Result<Vec<PageContext>, Box<dyn std::error::Error + Send + Sync>> {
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
            utf8_percent_encode(uri_query_prefix(query, 300)?, URI_COMPONENT)
        );
        pages.push(PageContext {
            title: format!("Web search: {}", utf16_prefix_lossy(query, 80)),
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

/// CEF request-context transport for the browser's assistant integration.
#[cfg(feature = "desktop")]
pub mod cef_transport {
    use cef::*;
    use std::{
        cell::RefCell,
        collections::HashMap,
        rc::{Rc, Weak},
    };

    type Done = Rc<RefCell<Option<Box<dyn FnOnce(Result<Response, String>)>>>>;

    pub struct FetchOptions<'a> {
        pub method: &'a str,
        pub accept: &'a str,
        pub form: Option<&'a str>,
        pub timeout_ms: i64,
        pub max_bytes: Option<usize>,
    }

    #[derive(Clone, Debug)]
    pub struct Response {
        pub status: u16,
        pub content_type: String,
        pub content_length: Option<u64>,
        pub body: String,
    }

    /// Owns CEF requests on the creating CEF thread, using that window's request context.
    pub struct Transport {
        context: RequestContext,
        next_id: u64,
        active: HashMap<u64, Urlrequest>,
    }
    pub type SharedTransport = Rc<RefCell<Transport>>;

    pub fn transport(context: RequestContext) -> SharedTransport {
        Rc::new(RefCell::new(Transport {
            context,
            next_id: 0,
            active: HashMap::new(),
        }))
    }

    /// Starts one request, omitting stored credentials and enforcing its own timeout.
    pub fn fetch(
        transport: &SharedTransport,
        address: &str,
        options: FetchOptions<'_>,
        done: impl FnOnce(Result<Response, String>) + 'static,
    ) {
        let done: Done = Rc::new(RefCell::new(Some(Box::new(done))));
        if currently_on(ThreadId::UI) == 0 {
            if let Some(done) = done.borrow_mut().take() {
                done(Err("Web search must start on the CEF UI thread".into()));
            }
            return;
        }
        let Some(mut request) = request_create() else {
            if let Some(done) = done.borrow_mut().take() {
                done(Err("Could not create request".into()));
            }
            return;
        };
        request.set_url(Some(&CefString::from(address)));
        request.set_method(Some(&CefString::from(options.method)));
        request.set_flags(sys::cef_urlrequest_flags_t::UR_FLAG_NO_RETRY_ON_5XX.0 as i32);
        request.set_header_by_name(
            Some(&CefString::from("Accept")),
            Some(&CefString::from(options.accept)),
            1,
        );
        if let Some(form) = options.form {
            request.set_header_by_name(
                Some(&CefString::from("Content-Type")),
                Some(&CefString::from("application/x-www-form-urlencoded")),
                1,
            );
            let (Some(mut data), Some(mut element)) =
                (post_data_create(), post_data_element_create())
            else {
                if let Some(done) = done.borrow_mut().take() {
                    done(Err("Could not create request body".into()));
                }
                return;
            };
            element.set_to_bytes(form.len(), form.as_ptr());
            if data.add_element(Some(&mut element)) == 0 {
                if let Some(done) = done.borrow_mut().take() {
                    done(Err("Could not attach request body".into()));
                }
                return;
            }
            request.set_post_data(Some(&mut data));
        }
        let (id, mut context) = {
            let mut transport = transport.borrow_mut();
            transport.next_id += 1;
            (transport.next_id, transport.context.clone())
        };
        let body = Rc::new(RefCell::new(Vec::new()));
        let truncated = Rc::new(std::cell::Cell::new(false));
        let mut client = FetchClient::new(
            Rc::downgrade(transport),
            id,
            body,
            truncated,
            options.max_bytes,
            done.clone(),
        );
        if let Some(request) =
            urlrequest_create(Some(&mut request), Some(&mut client), Some(&mut context))
        {
            transport.borrow_mut().active.insert(id, request);
            post_delayed_task(
                ThreadId::UI,
                Some(&mut FetchTimeout::new(Rc::downgrade(transport), id)),
                options.timeout_ms,
            );
        } else if let Some(done) = done.borrow_mut().take() {
            done(Err("Could not start request".into()));
        }
    }

    wrap_urlrequest_client! {
        struct FetchClient { transport: Weak<RefCell<Transport>>, id: u64, body: Rc<RefCell<Vec<u8>>>, truncated: Rc<std::cell::Cell<bool>>, max_bytes: Option<usize>, done: Done }
        impl UrlrequestClient {
            fn on_download_data(&self, request: Option<&mut Urlrequest>, data: *const u8, length: usize) {
                if data.is_null() || length == 0 { return; }
                let mut body = self.body.borrow_mut();
                let remaining = self.max_bytes.map_or(length, |max| max.saturating_sub(body.len()));
                // CEF owns this buffer for the duration of the callback.
                let bytes = unsafe { std::slice::from_raw_parts(data, length) };
                body.extend_from_slice(&bytes[..length.min(remaining)]);
                if length > remaining {
                    self.truncated.set(true);
                    drop(body);
                    if let Some(request) = request { request.cancel(); }
                }
            }
            fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
                if let Some(transport) = self.transport.upgrade() { transport.borrow_mut().active.remove(&self.id); }
                let result = match request {
                    None => Err("Request was lost".into()),
                    Some(request) if request.request_status() != UrlrequestStatus::SUCCESS && !self.truncated.get() => Err(format!("Request failed: {:?}", request.request_error())),
                    Some(request) => match request.response() {
                        None => Err("Response was lost".into()),
                        Some(response) => {
                            let content_type = CefString::from(&response.header_by_name(Some(&CefString::from("Content-Type")))).to_string();
                            let content_length = CefString::from(&response.header_by_name(Some(&CefString::from("Content-Length")))).to_string().parse().ok();
                            Ok(Response { status: response.status() as u16, content_type, content_length, body: String::from_utf8_lossy(&self.body.borrow()).into_owned() })
                        }
                    }
                };
                if let Some(done) = self.done.borrow_mut().take() { done(result); }
            }
        }
    }

    wrap_task! {
        struct FetchTimeout { transport: Weak<RefCell<Transport>>, id: u64 }
        impl Task {
            fn execute(&self) {
                let request = self.transport.upgrade().and_then(|transport| transport.borrow().active.get(&self.id).cloned());
                if let Some(request) = request { request.cancel(); }
            }
        }
    }
}

#[cfg(feature = "desktop")]
pub mod cef_web_context {
    use cef::RequestContext;
    use std::{cell::RefCell, collections::HashSet, rc::Rc};

    use super::{
        PageContext, Recency, SearchResult, URI_COMPONENT,
        cef_transport::{self, FetchOptions, SharedTransport},
        compact_whitespace, configured_test_endpoint, html_to_text, parse_results,
        uri_query_prefix, utf16_prefix_lossy,
    };
    use percent_encoding::utf8_percent_encode;

    type Completion = Box<dyn FnOnce(Result<Vec<PageContext>, String>)>;
    type SearchCompletion = Box<dyn FnOnce(Result<Vec<SearchResult>, String>)>;
    type PageCompletion = Box<dyn FnOnce(Option<PageContext>)>;
    type Filter = Box<dyn Fn(&str) -> bool>;

    pub struct Options {
        pub recency: Option<Recency>,
        pub read: usize,
        pub sites: Vec<String>,
        pub test_endpoint: Option<String>,
    }

    impl Default for Options {
        fn default() -> Self {
            Self {
                recency: None,
                read: super::DEFAULT_RESULTS_READ,
                sites: Vec::new(),
                test_endpoint: None,
            }
        }
    }

    struct Operation {
        transport: SharedTransport,
        query: String,
        recency: Option<Recency>,
        test_endpoint: Option<String>,
        sites: Vec<String>,
        site_index: usize,
        read: usize,
        filter: Filter,
        combined: Vec<SearchResult>,
        results: Vec<SearchResult>,
        pages: Vec<Option<PageContext>>,
        pending_pages: usize,
        completion: Option<Completion>,
    }
    type SharedOperation = Rc<RefCell<Operation>>;

    /// Search using the browser's request context without sending stored credentials.
    pub fn search_web(
        context: RequestContext,
        query: String,
        recency: Option<Recency>,
        test_endpoint: Option<String>,
        completion: impl FnOnce(Result<Vec<SearchResult>, String>) + 'static,
    ) {
        search_one(
            cef_transport::transport(context),
            query,
            recency,
            test_endpoint.or_else(configured_test_endpoint),
            Box::new(completion),
        );
    }

    /// Read one result using the browser's request context.
    pub fn read_result(
        context: RequestContext,
        result: SearchResult,
        completion: impl FnOnce(Option<PageContext>) + 'static,
    ) {
        read_one(
            cef_transport::transport(context),
            result,
            Box::new(completion),
        );
    }

    /// Starts the original pinned-site search and page-reading sequence on the CEF UI thread.
    pub fn web_context(
        context: RequestContext,
        query: String,
        options: Options,
        is_site_off: impl Fn(&str) -> bool + 'static,
        completion: impl FnOnce(Result<Vec<PageContext>, String>) + 'static,
    ) {
        let operation = Rc::new(RefCell::new(Operation {
            transport: cef_transport::transport(context),
            query,
            recency: options.recency,
            test_endpoint: options.test_endpoint.or_else(configured_test_endpoint),
            sites: options.sites.into_iter().take(5).collect(),
            site_index: 0,
            read: options.read,
            filter: Box::new(is_site_off),
            combined: Vec::new(),
            results: Vec::new(),
            pages: Vec::new(),
            pending_pages: 0,
            completion: Some(Box::new(completion)),
        }));
        next_search(operation);
    }

    fn search_one(
        transport: SharedTransport,
        query: String,
        recency: Option<Recency>,
        test_endpoint: Option<String>,
        done: SearchCompletion,
    ) {
        let compact = compact_whitespace(&query);
        let query = utf16_prefix_lossy(&compact, 300);
        if query.is_empty() {
            done(Ok(Vec::new()));
            return;
        }
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer.append_pair("q", &query);
        if let Some(recency) = recency {
            serializer.append_pair("df", recency.code());
        }
        let form = serializer.finish();
        let lite_form = form.clone();
        let endpoint = test_endpoint
            .as_deref()
            .unwrap_or("https://html.duckduckgo.com/html/")
            .to_owned();
        let next_transport = transport.clone();
        cef_transport::fetch(
            &transport,
            &endpoint,
            FetchOptions {
                method: "POST",
                accept: "text/html",
                form: Some(&form),
                timeout_ms: 10_000,
                max_bytes: None,
            },
            move |response| {
                if let Ok(response) = response
                    && (200..300).contains(&response.status)
                {
                    let results = parse_results(&response.body);
                    if !results.is_empty() {
                        done(Ok(results));
                        return;
                    }
                }
                if test_endpoint.is_some() {
                    done(Ok(Vec::new()));
                    return;
                }
                let address = format!("https://lite.duckduckgo.com/lite/?{lite_form}");
                cef_transport::fetch(
                    &next_transport,
                    &address,
                    FetchOptions {
                        method: "GET",
                        accept: "text/html",
                        form: None,
                        timeout_ms: 10_000,
                        max_bytes: None,
                    },
                    move |response| match response {
                        Ok(response) if (200..300).contains(&response.status) => {
                            done(Ok(parse_results(&response.body)))
                        }
                        Ok(response) => {
                            done(Err(format!("The search failed ({}).", response.status)))
                        }
                        Err(error) => done(Err(error)),
                    },
                );
            },
        );
    }

    fn next_search(operation: SharedOperation) {
        let (transport, query, recency, test_endpoint, pinned) = {
            let mut operation = operation.borrow_mut();
            let pinned = operation.site_index < operation.sites.len();
            let query = if pinned {
                let query = format!(
                    "{} site:{}",
                    operation.query, operation.sites[operation.site_index]
                );
                operation.site_index += 1;
                query
            } else {
                operation.query.clone()
            };
            (
                operation.transport.clone(),
                query,
                operation.recency,
                operation.test_endpoint.clone(),
                pinned,
            )
        };
        let next = operation.clone();
        search_one(
            transport,
            query,
            recency,
            test_endpoint,
            Box::new(move |result| {
                if pinned {
                    if let Ok(results) = result {
                        next.borrow_mut()
                            .combined
                            .extend(results.into_iter().take(2));
                    }
                    next_search(next);
                    return;
                }
                {
                    let mut operation = next.borrow_mut();
                    match result {
                        Ok(results) => operation.combined.extend(results),
                        Err(error) if operation.combined.is_empty() => {
                            let completion = operation.completion.take();
                            drop(operation);
                            if let Some(completion) = completion {
                                completion(Err(error));
                            }
                            return;
                        }
                        Err(_) => {}
                    }
                    let mut seen = HashSet::new();
                    let combined = std::mem::take(&mut operation.combined);
                    let limit = 8usize.max(operation.read.saturating_add(2));
                    operation.results = combined
                        .into_iter()
                        .filter(|result| {
                            seen.insert(result.url.clone()) && !(operation.filter)(&result.url)
                        })
                        .take(limit)
                        .collect();
                    if operation.results.is_empty() && operation.recency.is_some() {
                        operation.recency = None;
                        operation.site_index = 0;
                        drop(operation);
                        next_search(next);
                        return;
                    }
                }
                read_pages(next);
            }),
        );
    }

    fn read_pages(operation: SharedOperation) {
        let (transport, results) = {
            let mut operation = operation.borrow_mut();
            let results: Vec<_> = operation
                .results
                .iter()
                .take(operation.read)
                .cloned()
                .collect();
            operation.pending_pages = results.len();
            operation.pages = vec![None; results.len()];
            (operation.transport.clone(), results)
        };
        if results.is_empty() {
            finish(operation);
            return;
        }
        for (index, result) in results.into_iter().enumerate() {
            let next = operation.clone();
            read_one(
                transport.clone(),
                result,
                Box::new(move |page| {
                    let finished = {
                        let mut operation = next.borrow_mut();
                        operation.pages[index] = page;
                        operation.pending_pages -= 1;
                        operation.pending_pages == 0
                    };
                    if finished {
                        finish(next);
                    }
                }),
            );
        }
    }

    fn read_one(transport: SharedTransport, result: SearchResult, completion: PageCompletion) {
        let address = result.url.clone();
        let keep_alive = transport.clone();
        cef_transport::fetch(
            &transport,
            &address,
            FetchOptions {
                method: "GET",
                accept: "text/html,application/xhtml+xml",
                form: None,
                timeout_ms: 8_000,
                max_bytes: Some(6_000_000),
            },
            move |response| {
                let _keep_alive = keep_alive;
                let page = response.ok().and_then(|response| {
                    let kind = response.content_type.to_ascii_lowercase();
                    if !(200..300).contains(&response.status)
                        || (!kind.contains("html") && !kind.contains("text/plain"))
                        || response
                            .content_length
                            .is_some_and(|length| length > 1_500_000)
                    {
                        return None;
                    }
                    let (title, text) =
                        html_to_text(&utf16_prefix_lossy(&response.body, 1_500_000));
                    if text.encode_utf16().count() < 200 {
                        return None;
                    }
                    Some(PageContext {
                        title: if title.is_empty() {
                            result.title
                        } else {
                            title
                        },
                        url: result.url,
                        text: utf16_prefix_lossy(&text, 9_000),
                        id: None,
                    })
                });
                completion(page);
            },
        );
    }

    fn finish(operation: SharedOperation) {
        let invalid_query = {
            let operation = operation.borrow();
            !operation.results.is_empty() && uri_query_prefix(&operation.query, 300).is_err()
        };
        if invalid_query {
            let completion = operation.borrow_mut().completion.take();
            if let Some(completion) = completion {
                completion(Err("URI malformed".into()));
            }
            return;
        }
        let (completion, pages) = {
            let mut operation = operation.borrow_mut();
            let mut pages: Vec<_> = std::mem::take(&mut operation.pages)
                .into_iter()
                .flatten()
                .collect();
            if !operation.results.is_empty() {
                let text = operation
                    .results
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
                pages.push(PageContext {
                    title: format!("Web search: {}", utf16_prefix_lossy(&operation.query, 80)),
                    url: format!(
                        "https://duckduckgo.com/?q={}",
                        utf8_percent_encode(
                            uri_query_prefix(&operation.query, 300).expect("query was checked"),
                            URI_COMPONENT
                        )
                    ),
                    text,
                    id: None,
                });
            }
            (operation.completion.take(), pages)
        };
        if let Some(completion) = completion {
            completion(Ok(pages));
        }
    }
}
