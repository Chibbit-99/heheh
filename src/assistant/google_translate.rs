//! On-demand Google translation using the original dictionary endpoint.

use reqwest::Client;

use super::shared::{TRANSLATE_LANGUAGES, parse_google_translation};

pub const ENDPOINT: &str =
    "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=auto";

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
