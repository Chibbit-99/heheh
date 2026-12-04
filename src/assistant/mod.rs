pub mod anthropic;
pub mod browser_service;
pub mod browser_state;
pub mod browser_store;
pub mod context;
pub mod google_translate;
pub mod openai;
pub mod shared;
pub mod sse;
pub mod tasks;
pub mod types;
pub mod web_search;

use async_stream::try_stream;
use futures_util::{StreamExt, stream::BoxStream};
use reqwest::{
    Client, Method, Response,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde_json::Value;
use url::Url;

pub use types::*;

pub struct Provider {
    client: Client,
    config: ProviderConfig,
    base_url: String,
    headers: HeaderMap,
}

impl Provider {
    pub fn new(config: ProviderConfig, secret: ProviderSecret) -> Result<Self, AiError> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|_| {
                AiError::new(
                    ErrorKind::Network,
                    "Could not initialize the AI connection.",
                )
            })?;
        let base = Url::parse(&config.base_url).map_err(|_| {
            AiError::new(ErrorKind::BadRequest, "The AI provider address is invalid.")
        })?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || base.query().is_some()
            || base.fragment().is_some()
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err(AiError::new(
                ErrorKind::BadRequest,
                "The AI provider address is invalid.",
            ));
        }
        let base = base.as_str().trim_end_matches('/');
        let base_url = if config.protocol == Protocol::Anthropic && !base.ends_with("/v1") {
            format!("{base}/v1")
        } else {
            base.to_owned()
        };
        let mut headers = HeaderMap::new();
        let mut insert = |name: &str, value: &str| -> Result<(), AiError> {
            let bad = || {
                AiError::new(
                    ErrorKind::BadRequest,
                    "The AI provider has an invalid request header.",
                )
            };
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| bad())?;
            let mut value = HeaderValue::from_str(value).map_err(|_| bad())?;
            value.set_sensitive(true);
            headers.insert(name, value);
            Ok(())
        };
        if config.protocol == Protocol::Anthropic {
            insert("anthropic-version", "2023-06-01")?;
        }
        if !secret.api_key.is_empty() {
            insert("authorization", &format!("Bearer {}", secret.api_key))?;
        }
        for (name, value) in &secret.headers {
            insert(name, value)?;
        }
        Ok(Self {
            client,
            config,
            base_url,
            headers,
        })
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        fallback: bool,
    ) -> Result<Response, AiError> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base_url))
            .headers(self.headers.clone());
        if fallback {
            request = request.header("anthropic-beta", anthropic::FALLBACK_BETA);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|_| {
            AiError::new(
                ErrorKind::Network,
                format!(
                    "Couldn't reach {}. Check the address and your connection.",
                    self.config.name
                ),
            )
        })?;
        let status = response.status().as_u16();
        if self.config.hosted
            && (matches!(status, 403 | 451)
                || response
                    .headers()
                    .get("content-type")
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value.contains("text/html")))
        {
            return Err(AiError::new(
                ErrorKind::Network,
                format!("Your network seems to be blocking {}.", self.config.name),
            ));
        }
        if !response.status().is_success() {
            return Err(error_for_status(
                status,
                &self.config.name,
                self.config.hosted,
            ));
        }
        Ok(response)
    }

    pub async fn list_models(&self) -> Result<Vec<String>, AiError> {
        match self.config.protocol {
            Protocol::Anthropic => anthropic::list_models(self).await,
            Protocol::Openai => openai::list_models(self).await,
        }
    }

    pub fn chat(&self, request: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
        self.chat_with_effort(request, None)
    }

    pub(crate) fn chat_with_effort(
        &self,
        request: ChatRequest,
        override_effort: Option<String>,
    ) -> BoxStream<'_, Result<ChatEvent, AiError>> {
        match self.config.protocol {
            Protocol::Anthropic => anthropic::chat(self, request, override_effort),
            Protocol::Openai => openai::chat(self, request, override_effort),
        }
    }
}

pub(crate) fn server_events(response: Response) -> BoxStream<'static, Result<String, AiError>> {
    Box::pin(try_stream! {
        let mut body = response.bytes_stream();
        let mut events = sse::Decoder::new();
        let oversized = |_| AiError::new(ErrorKind::Server, "The AI provider sent an event that was too large.");
        while let Some(bytes) = body.next().await {
            let bytes = bytes.map_err(|_| AiError::new(ErrorKind::Network, "The AI provider disconnected."))?;
            for payload in events.push(&bytes).map_err(oversized)? { yield payload; }
        }
        for payload in events.finish().map_err(oversized)? { yield payload; }
    })
}

pub(crate) fn provider_error() -> AiError {
    AiError::new(
        ErrorKind::Server,
        "The AI provider returned an invalid response.",
    )
}
