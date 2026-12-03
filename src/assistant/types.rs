use std::{collections::BTreeMap, error::Error, fmt};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_uses: Vec<ToolUse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_results: Vec<ToolOutput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Value>,
}

impl ChatMessage {
    pub fn text(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            images: Vec::new(),
            tool_uses: Vec::new(),
            tool_results: Vec::new(),
            blocks: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ToolUse {
    pub id: String,
    pub name: String,
    pub input: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ToolOutput {
    pub id: String,
    pub tool: String,
    pub output: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

pub const EFFORTS: [Effort; 5] = [
    Effort::Low,
    Effort::Medium,
    Effort::High,
    Effort::Xhigh,
    Effort::Max,
];

#[derive(Clone, Debug, Default)]
pub struct ChatRequest {
    pub model: String,
    pub system: String,
    pub messages: Vec<ChatMessage>,
    pub max_tokens: u64,
    pub tools: Vec<ToolSpec>,
    pub effort: Option<Effort>,
    pub reasoning: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    Text(String),
    Reasoning(String),
    Blocks(Vec<Value>),
    Tool(ToolUse),
    ToolDelta {
        index: usize,
        name: String,
        text: String,
    },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
    },
    Stop(Option<String>),
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Anthropic,
    Openai,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub name: String,
    pub base_url: String,
    pub protocol: Protocol,
    #[serde(default)]
    pub first_party: bool,
    #[serde(default)]
    pub hosted: bool,
}

#[derive(Clone, Default)]
pub struct ProviderSecret {
    pub api_key: String,
    pub headers: BTreeMap<String, String>,
}

pub fn image_parts(url: &str) -> Option<(&str, &str)> {
    let (media, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
    if !matches!(
        media,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    ) || data.is_empty()
        || !data
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
    {
        return None;
    }
    Some((media, data))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Auth,
    RateLimit,
    NotFound,
    BadRequest,
    Server,
    Network,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiError {
    pub kind: ErrorKind,
    pub message: String,
}

impl AiError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for AiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for AiError {}

pub fn error_for_status(status: u16, name: &str, hosted: bool) -> AiError {
    let (kind, message) = match (status, hosted) {
        (429, true) => (
            ErrorKind::RateLimit,
            format!(
                "You've reached the free {name} limit for now. Add your own API key in AI settings to keep going."
            ),
        ),
        (503, true) => (
            ErrorKind::Server,
            format!(
                "{name} has reached its limit for today. Add your own API key in AI settings to keep going."
            ),
        ),
        (401 | 403, _) => (
            ErrorKind::Auth,
            format!("{name} rejected the API key. Check it in AI settings."),
        ),
        (404, _) => (
            ErrorKind::NotFound,
            format!("{name} couldn't find that model or address. Check AI settings."),
        ),
        (429, _) => (
            ErrorKind::RateLimit,
            format!("{name} is rate limiting requests, or the account is out of credit."),
        ),
        (500.., _) => (
            ErrorKind::Server,
            format!("{name} had a problem. Try again in a moment."),
        ),
        _ => (
            ErrorKind::BadRequest,
            format!("{name} rejected the request (error {status})."),
        ),
    };
    AiError::new(kind, message)
}
