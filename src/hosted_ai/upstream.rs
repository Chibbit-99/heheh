use async_stream::try_stream;
use futures_util::{StreamExt, stream::BoxStream};

use crate::assistant::{
    AiError, ChatEvent, ChatRequest, ErrorKind, Protocol, Provider, ProviderConfig, ProviderSecret,
};

use super::routes::{Route, weighted_order};

pub trait Upstream: Send + Sync {
    fn stream(&self, request: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>>;
}

pub struct RouteUpstream {
    weight: f64,
    model: String,
    reasoning: Option<String>,
    provider: Provider,
}

impl RouteUpstream {
    pub fn new(route: Route) -> Result<Self, AiError> {
        let first_party = route.base_url.is_none();
        let base_url = route.base_url.unwrap_or_else(|| {
            match route.format {
                Protocol::Anthropic => "https://api.anthropic.com",
                Protocol::Openai => "https://api.openai.com/v1",
            }
            .to_owned()
        });
        let provider = Provider::new(
            ProviderConfig {
                name: format!("Route {}", route.id),
                base_url,
                protocol: route.format,
                first_party,
                hosted: false,
            },
            ProviderSecret {
                api_key: route.api_key,
                ..ProviderSecret::default()
            },
        )?;
        Ok(Self {
            weight: route.weight,
            model: route.model,
            reasoning: route.reasoning,
            provider,
        })
    }
}

impl Upstream for RouteUpstream {
    fn stream(&self, mut request: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
        request.model.clone_from(&self.model);
        self.provider
            .chat_with_effort(request, self.reasoning.clone())
    }
}

pub struct UpstreamRouter {
    weights: Vec<f64>,
    upstreams: Vec<Box<dyn Upstream>>,
    random: fn() -> f64,
}

impl UpstreamRouter {
    pub fn from_routes(routes: Vec<Route>) -> Result<Self, AiError> {
        let mut upstreams = Vec::<(f64, Box<dyn Upstream>)>::new();
        for route in routes {
            let provider = RouteUpstream::new(route)?;
            upstreams.push((provider.weight, Box::new(provider)));
        }
        Ok(Self::new(upstreams, rand::random::<f64>))
    }

    pub fn new(upstreams: Vec<(f64, Box<dyn Upstream>)>, random: fn() -> f64) -> Self {
        let (weights, upstreams) = upstreams.into_iter().unzip();
        Self {
            weights,
            upstreams,
            random,
        }
    }
}

impl Upstream for UpstreamRouter {
    fn stream(&self, request: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
        Box::pin(try_stream! {
            let mut error = AiError::new(ErrorKind::Server, "The AI service had a problem.");
            for index in weighted_order(&self.weights, self.random) {
                let mut events = self.upstreams[index].stream(request.clone());
                let mut started = false;
                while let Some(event) = events.next().await {
                    match event {
                        Ok(event @ (ChatEvent::Text(_) | ChatEvent::Tool(_) | ChatEvent::Stop(_) | ChatEvent::Usage { .. })) => {
                            started = true;
                            yield event;
                        }
                        Ok(_) => {},
                        Err(failure) if started => Err(failure)?,
                        Err(failure) => {
                            error = failure;
                            break;
                        }
                    }
                }
                if started { return; }
            }
            Err(error)?;
        })
    }
}
