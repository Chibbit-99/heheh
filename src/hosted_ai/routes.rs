use crate::assistant::Protocol;

use super::config::ConfigError;

pub struct Route {
    pub id: u8,
    pub(crate) api_key: String,
    pub model: String,
    pub format: Protocol,
    pub base_url: Option<String>,
    pub reasoning: Option<String>,
    pub weight: f64,
}

pub fn load_routes(env: impl Fn(&str) -> Option<String>) -> Result<Vec<Route>, ConfigError> {
    let mut routes = Vec::new();
    for id in 1..=50 {
        let field = |name: &str| env(&format!("{name}_{id}"));
        let Some(api_key) = field("API_KEY").filter(|key| !key.is_empty()) else {
            continue;
        };
        let model = field("MODEL")
            .filter(|model| !model.is_empty())
            .ok_or_else(|| {
                ConfigError(format!("MODEL_{id} is required alongside API_KEY_{id}."))
            })?;
        let base_url = field("BASE_URL").filter(|url| !url.is_empty());
        let format = match field("FORMAT").as_deref() {
            Some("openai") => Protocol::Openai,
            Some("anthropic") => Protocol::Anthropic,
            Some(_) => {
                return Err(ConfigError(format!(
                    "FORMAT_{id} must be anthropic or openai."
                )));
            }
            None if base_url
                .as_ref()
                .is_some_and(|url| !url.contains("anthropic")) =>
            {
                Protocol::Openai
            }
            None => Protocol::Anthropic,
        };
        let weight = field("WEIGHTING").map_or(1.0, |value| {
            if value.trim().is_empty() {
                0.0
            } else {
                value.trim().parse().unwrap_or(f64::NAN)
            }
        });
        if !weight.is_finite() || weight < 0.0 {
            return Err(ConfigError(format!("WEIGHTING_{id} must be zero or more.")));
        }
        if weight > 0.0 {
            routes.push(Route {
                id,
                api_key,
                model,
                format,
                base_url,
                weight,
                reasoning: field("REASONING").filter(|value| !value.is_empty()),
            });
        }
    }
    if routes.is_empty() {
        return Err(ConfigError(
            "Set API_KEY_1 and MODEL_1 before starting the server.".into(),
        ));
    }
    Ok(routes)
}

pub fn weighted_order(weights: &[f64], mut random: impl FnMut() -> f64) -> Vec<usize> {
    let mut remaining = (0..weights.len()).collect::<Vec<_>>();
    let mut order = Vec::with_capacity(weights.len());
    while remaining.len() > 1 {
        let highest = remaining
            .iter()
            .map(|&index| weights[index])
            .fold(0.0_f64, f64::max);
        let mut point = random()
            * remaining
                .iter()
                .map(|&index| weights[index] / highest)
                .sum::<f64>();
        let chosen = remaining
            .iter()
            .position(|&index| {
                point -= weights[index] / highest;
                point < 0.0
            })
            .unwrap_or(remaining.len() - 1);
        order.push(remaining.remove(chosen));
    }
    order.extend(remaining);
    order
}
