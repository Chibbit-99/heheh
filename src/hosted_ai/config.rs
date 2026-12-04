use std::fmt;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub trusted_proxy_hops: usize,
    pub requests_per_minute: u64,
    pub requests_per_day: u64,
    pub tokens_per_day: u64,
    pub global_tokens_per_day: u64,
    pub concurrent_per_ip: usize,
    pub max_body_bytes: usize,
    pub max_input_chars: usize,
    pub max_output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub(crate) String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Default for Config {
    fn default() -> Self {
        Self::load(|_| None).expect("built-in defaults are valid")
    }
}

impl Config {
    pub fn load(env: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        // The original uses Deno KV when explicitly enabled. Never silently
        // fall back to per-process counters for a shared-budget deployment.
        if env("USE_KV").as_deref() == Some("true") {
            return Err(ConfigError(
                "USE_KV=true is not supported by the Rust hosted service; shared rate limits are not implemented.".into(),
            ));
        }
        fn number<T: std::str::FromStr>(
            value: Option<String>,
            name: &str,
            default: T,
        ) -> Result<T, ConfigError> {
            match value {
                None => Ok(default),
                Some(value) => value
                    .trim()
                    .parse()
                    .map_err(|_| ConfigError(format!("{name} must be a nonnegative integer."))),
            }
        }
        Ok(Self {
            port: number(env("PORT"), "PORT", 8787)?,
            trusted_proxy_hops: number(env("TRUSTED_PROXY_HOPS"), "TRUSTED_PROXY_HOPS", 0)?,
            requests_per_minute: number(env("REQUESTS_PER_MINUTE"), "REQUESTS_PER_MINUTE", 10)?,
            requests_per_day: number(env("REQUESTS_PER_DAY"), "REQUESTS_PER_DAY", 1200)?,
            tokens_per_day: number(env("TOKENS_PER_DAY"), "TOKENS_PER_DAY", 2_400_000)?,
            global_tokens_per_day: number(
                env("GLOBAL_TOKENS_PER_DAY"),
                "GLOBAL_TOKENS_PER_DAY",
                5_000_000,
            )?,
            concurrent_per_ip: number(env("CONCURRENT_PER_IP"), "CONCURRENT_PER_IP", 2)?,
            max_body_bytes: number(env("MAX_BODY_BYTES"), "MAX_BODY_BYTES", 1_000_000)?,
            max_input_chars: number(env("MAX_INPUT_CHARS"), "MAX_INPUT_CHARS", 300_000)?,
            max_output_tokens: number(env("MAX_OUTPUT_TOKENS"), "MAX_OUTPUT_TOKENS", 16_000)?,
        })
    }
}
