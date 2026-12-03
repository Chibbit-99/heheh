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

fn configured_endpoint() -> String {
    let test_mode = std::env::var("SCB_E2E").is_ok_and(|value| !value.is_empty());
    let test_base = std::env::var("SCB_TRANSLATE_URL").ok();
    endpoint(test_mode, test_base.as_deref())
}

/// Translate on demand, honoring the original's isolated end-to-end endpoint.
pub async fn translate(
    client: &Client,
    texts: &[String],
    language: &str,
) -> Result<Option<Vec<String>>, reqwest::Error> {
    let endpoint = configured_endpoint();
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

/// CEF transport for callers that need the browser's request context and proxy.
#[cfg(feature = "desktop")]
pub mod cef_transport {
    use std::{cell::RefCell, rc::Rc};

    use cef::*;

    use super::{TRANSLATE_LANGUAGES, configured_endpoint, parse_google_translation};

    pub type TranslationResult = Result<Option<Vec<String>>, String>;
    type Completion = Rc<RefCell<Option<Box<dyn FnOnce(TranslationResult)>>>>;

    /// Use the production endpoint, or the configured isolated test endpoint.
    pub fn translate(
        context: &mut RequestContext,
        texts: &[String],
        language: &str,
        completion: impl FnOnce(TranslationResult) + 'static,
    ) -> Result<Urlrequest, String> {
        translate_with_cef(context, &configured_endpoint(), texts, language, completion)
    }

    /// Start the request on a CEF thread. Retain the returned request until completion.
    pub fn translate_with_cef(
        context: &mut RequestContext,
        endpoint: &str,
        texts: &[String],
        language: &str,
        completion: impl FnOnce(TranslationResult) + 'static,
    ) -> Result<Urlrequest, String> {
        let code = TRANSLATE_LANGUAGES
            .iter()
            .find(|(name, _)| *name == language)
            .map(|(_, code)| *code)
            .ok_or_else(|| "Unknown translation language".to_owned())?;
        let mut url = url::Url::parse(endpoint).map_err(|error| error.to_string())?;
        url.query_pairs_mut().append_pair("tl", code);
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        for text in texts {
            form.append_pair("q", text);
        }
        let body = form.finish();
        let mut request = request_create().ok_or("Could not create translation request")?;
        request.set_url(Some(&CefString::from(url.as_str())));
        request.set_method(Some(&CefString::from("POST")));
        request.set_flags(sys::cef_urlrequest_flags_t::UR_FLAG_NO_RETRY_ON_5XX.0 as i32);
        request.set_header_by_name(
            Some(&CefString::from("Content-Type")),
            Some(&CefString::from("application/x-www-form-urlencoded")),
            1,
        );
        let mut data = post_data_create().ok_or("Could not create translation body")?;
        let mut part = post_data_element_create().ok_or("Could not create translation body")?;
        part.set_to_bytes(body.len(), body.as_ptr());
        if data.add_element(Some(&mut part)) == 0 {
            return Err("Could not attach translation body".into());
        }
        request.set_post_data(Some(&mut data));
        let mut client = TranslationClient::new(
            texts.len(),
            Rc::new(RefCell::new(Vec::new())),
            Rc::new(RefCell::new(Some(Box::new(completion)))),
        );
        urlrequest_create(Some(&mut request), Some(&mut client), Some(context))
            .ok_or_else(|| "Could not start translation request".into())
    }

    wrap_urlrequest_client! {
        struct TranslationClient { expected: usize, body: Rc<RefCell<Vec<u8>>>, completion: Completion }
        impl UrlrequestClient {
            fn on_download_data(&self, _request: Option<&mut Urlrequest>, data: *const u8, length: usize) {
                if length == 0 || data.is_null() { return; }
                // CEF guarantees the buffer is valid for this callback; copy it before returning.
                let bytes = unsafe { std::slice::from_raw_parts(data, length) };
                self.body.borrow_mut().extend_from_slice(bytes);
            }
            fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
                let result = match request {
                    None => Err("Translation request was lost".into()),
                    Some(request) if request.request_status() != UrlrequestStatus::SUCCESS => Err(format!("Translation request failed: {:?}", request.request_error())),
                    Some(request) => match request.response() {
                        None => Err("Translation response was lost".into()),
                        Some(response) if !(200..300).contains(&response.status()) => Ok(None),
                        Some(_) => serde_json::from_slice(&self.body.borrow()).map_err(|error| error.to_string()).map(|json| parse_google_translation(&json, self.expected)),
                    },
                };
                if let Some(completion) = self.completion.borrow_mut().take() { completion(result); }
            }
        }
    }
}
