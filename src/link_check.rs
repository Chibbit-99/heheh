//! Cookie-free bookmark link checking, with conservative offline handling.

use std::{collections::HashSet, time::Duration};

use futures_util::{StreamExt, stream};
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};

pub const MAX_LINKS_CHECKED: usize = 500;
const AT_ONCE: usize = 6;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkState {
    Ok,
    Dead,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkCheck {
    pub url: String,
    pub state: LinkState,
    pub status: Option<u16>,
}

/// Classify a response without treating transient failures as broken bookmarks.
pub fn classify(url: String, status: Option<u16>, name_not_resolved: bool) -> LinkCheck {
    let state = match status {
        Some(404 | 410) => LinkState::Dead,
        Some(status) if status < 500 => LinkState::Ok,
        None if name_not_resolved => LinkState::Dead,
        _ => LinkState::Unknown,
    };
    LinkCheck { url, state, status }
}

/// Multiple failures without any response may mean the device is offline.
pub fn apply_offline_safeguard(results: &mut [LinkCheck]) {
    if results.len() >= 2 && results.iter().all(|result| result.status.is_none()) {
        for result in results {
            result.state = LinkState::Unknown;
        }
    }
}

/// Uses a separate client without a cookie jar. Browser-session proxy integration is pending.
pub async fn check_links(urls: &[String]) -> Result<Vec<LinkCheck>, reqwest::Error> {
    let client = Client::builder().build()?;
    let mut seen = HashSet::new();
    let queue: Vec<_> = urls
        .iter()
        .filter(|url| {
            let lower = url.to_ascii_lowercase();
            (lower.starts_with("http://") || lower.starts_with("https://"))
                && seen.insert((*url).clone())
        })
        .take(MAX_LINKS_CHECKED)
        .cloned()
        .collect();
    let mut results: Vec<_> = stream::iter(queue.into_iter().map(|url| {
        let client = &client;
        async move { check_one(client, url).await }
    }))
    .buffer_unordered(AT_ONCE)
    .collect()
    .await;
    apply_offline_safeguard(&mut results);
    Ok(results)
}

async fn check_one(client: &Client, url: String) -> LinkCheck {
    let ask = |method| client.request(method, &url).timeout(TIMEOUT).send();
    let response = match ask(Method::HEAD).await {
        Ok(response) if matches!(response.status().as_u16(), 403 | 405 | 501) => {
            ask(Method::GET).await
        }
        other => other,
    };
    match response {
        Ok(response) => {
            let status = response.status().as_u16();
            classify(url, Some(status), false)
        }
        Err(error) => {
            let mut messages = String::new();
            let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
            while let Some(source) = current {
                messages.push_str(&source.to_string());
                messages.push(' ');
                current = source.source();
            }
            let gone = messages.contains("ERR_NAME_NOT_RESOLVED")
                || messages.contains("ENOTFOUND")
                || messages.contains("Name or service not known")
                || messages.contains("nodename nor servname provided");
            classify(url, None, gone)
        }
    }
}
