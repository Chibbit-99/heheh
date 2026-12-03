//! On-demand Google translation using the original dictionary endpoint.

use reqwest::Client;

use super::shared::{TRANSLATE_LANGUAGES, parse_google_translation};

pub const ENDPOINT: &str =
    "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=auto";

/// Match the original's isolated end-to-end endpoint without changing production traffic.
pub fn endpoint(test_mode: bool, test_base: Option<&str>) -> String {
    if test_mode {
        format!(
            "{}/translate?x=1",
            test_base.unwrap_or("http://127.0.0.1:9")
        )
    } else {
        ENDPOINT.to_owned()
    }
}

/// Translate on demand, honoring the original's isolated end-to-end endpoint.
pub async fn translate(
    client: &Client,
    texts: &[String],
    language: &str,
) -> Result<Option<Vec<String>>, reqwest::Error> {
    let test_mode = std::env::var("SCB_E2E").is_ok_and(|value| !value.is_empty());
    let test_base = std::env::var("SCB_TRANSLATE_URL").ok();
    let endpoint = endpoint(test_mode, test_base.as_deref());
    translate_with_google(client, &endpoint, texts, language).await
}

/// Returns `None` for non-successful or unusable responses; network and JSON errors propagate.
pub async fn translate_with_google(
    client: &Client,
    endpoint: &str,
    texts: &[String],
    language: &str,
) -> Result<Option<Vec<String>>, reqwest::Error> {
    let Some((_, code)) = TRANSLATE_LANGUAGES
        .iter()
        .find(|(name, _)| *name == language)
    else {
        return Ok(None);
    };
    let form: Vec<_> = texts.iter().map(|text| ("q", text.as_str())).collect();
    let response = client
        .post(endpoint)
        .query(&[("tl", *code)])
        .form(&form)
        .send()
        .await?;
    if !response.status().is_success() {
        return Ok(None);
    }
    let json = response.json().await?;
    Ok(parse_google_translation(&json, texts.len()))
}
