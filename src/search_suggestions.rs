//! Cookie-free search-engine completion requests for the address bar.
//!
//! Each request uses reqwest without a cookie store, so browser-session cookies
//! are never attached. Starting a new request cancels the previous one.

use std::{
    sync::{Mutex, OnceLock},
    time::Duration,
};

use tokio::sync::oneshot;

const TIMEOUT: Duration = Duration::from_millis(1_500);
const MAX_QUERY_UTF16: usize = 200;
const MAX_SUGGESTIONS: usize = 8;
const PLACEHOLDER: &str = concat!("%", "s");

static IN_FLIGHT: OnceLock<Mutex<Option<oneshot::Sender<()>>>> = OnceLock::new();

fn in_flight() -> &'static Mutex<Option<oneshot::Sender<()>>> {
    IN_FLIGHT.get_or_init(|| Mutex::new(None))
}

fn encode_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Builds the endpoint URL, replacing only the first placeholder.
pub fn suggestion_url(template: &str, query: &str) -> String {
    template.replacen(PLACEHOLDER, &encode_component(query), 1)
}

/// Reads the search-engine response shape: [query, [suggestion, ...]].
pub fn parse_suggestions(body: &serde_json::Value) -> Vec<String> {
    body.as_array()
        .and_then(|response| response.get(1))
        .and_then(serde_json::Value::as_array)
        .map(|phrases| {
            phrases
                .iter()
                .filter_map(serde_json::Value::as_str)
                .take(MAX_SUGGESTIONS)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Fetches up to eight suggestions. Empty, overlong, unsupported, failed,
/// timed-out, or superseded requests return an empty list.
pub async fn fetch_search_suggestions(query: &str, suggest_template: Option<&str>) -> Vec<String> {
    let trimmed = query.trim();
    let mut cancellation = None;
    if let Ok(mut current) = in_flight().lock() {
        if let Some(previous) = current.take() {
            let _ = previous.send(());
        }
        if !trimmed.is_empty()
            && trimmed.encode_utf16().count() <= MAX_QUERY_UTF16
            && suggest_template.is_some_and(|template| !template.is_empty())
        {
            let (sender, receiver) = oneshot::channel();
            *current = Some(sender);
            cancellation = Some(receiver);
        }
    }
    let Some(mut cancellation) = cancellation else {
        return Vec::new();
    };
    let Some(template) = suggest_template.filter(|template| !template.is_empty()) else {
        return Vec::new();
    };
    let url = suggestion_url(template, trimmed);
    let request = async move {
        let response = reqwest::get(url).await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.json::<serde_json::Value>().await.ok()
    };

    tokio::select! {
        _ = &mut cancellation => Vec::new(),
        result = tokio::time::timeout(TIMEOUT, request) => {
            result
                .ok()
                .flatten()
                .as_ref()
                .map(parse_suggestions)
                .unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_query_and_replaces_only_one_placeholder() {
        let template = format!("https://example.test/?q={PLACEHOLDER}&again={PLACEHOLDER}");
        assert_eq!(
            suggestion_url(&template, "hello world!"),
            "https://example.test/?q=hello%20world!&again=%s"
        );
        assert_eq!(
            suggestion_url(&format!("https://example.test/?q={PLACEHOLDER}"), "東京"),
            "https://example.test/?q=%E6%9D%B1%E4%BA%AC"
        );
    }

    #[test]
    fn parses_only_string_suggestions_and_caps_the_result() {
        let body = serde_json::json!([
            "query",
            [
                "one", 2, "two", null, "three", "four", "five", "six", "seven", "eight", "nine"
            ]
        ]);
        assert_eq!(
            parse_suggestions(&body),
            [
                "one", "two", "three", "four", "five", "six", "seven", "eight"
            ]
        );
        assert!(parse_suggestions(&serde_json::json!({})).is_empty());
        assert!(parse_suggestions(&serde_json::json!(["query", "not-an-array"])).is_empty());
    }

    #[test]
    fn accepts_only_bounded_nonempty_queries() {
        assert!(fetch_query_is_eligible("  search  "));
        assert!(!fetch_query_is_eligible("  "));
        assert!(!fetch_query_is_eligible(&"a".repeat(201)));
        assert!(!fetch_query_is_eligible(&"😀".repeat(101)));
    }

    fn fetch_query_is_eligible(query: &str) -> bool {
        let query = query.trim();
        !query.is_empty() && query.encode_utf16().count() <= MAX_QUERY_UTF16
    }
}
