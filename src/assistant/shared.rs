use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::citations::{CitationSource, ContextSource};

use super::{ChatMessage, Protocol, ProviderConfig, image_parts};

pub const HOSTED_AI_URL: &str = "https://scterra-ai.scspace-dev.workers.dev/v1";
pub const HOSTED_PROVIDER_ID: &str = "scterra";
pub const HOSTED_MODEL: &str = "scterra-chat";
pub const HOSTED_NAME: &str = "scTerra AI";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub protocol: Protocol,
    pub base_url: &'static str,
    pub needs_key: bool,
    pub first_party: bool,
}

pub const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "anthropic",
        name: "Anthropic",
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com",
        needs_key: true,
        first_party: true,
    },
    ProviderPreset {
        id: "openai",
        name: "OpenAI",
        protocol: Protocol::Openai,
        base_url: "https://api.openai.com/v1",
        needs_key: true,
        first_party: false,
    },
    ProviderPreset {
        id: "gemini",
        name: "Google Gemini",
        protocol: Protocol::Openai,
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        needs_key: true,
        first_party: false,
    },
    ProviderPreset {
        id: "openrouter",
        name: "OpenRouter",
        protocol: Protocol::Openai,
        base_url: "https://openrouter.ai/api/v1",
        needs_key: true,
        first_party: false,
    },
    ProviderPreset {
        id: "ollama",
        name: "Ollama (local)",
        protocol: Protocol::Openai,
        base_url: "http://localhost:11434/v1",
        needs_key: false,
        first_party: false,
    },
    ProviderPreset {
        id: "lmstudio",
        name: "LM Studio (local)",
        protocol: Protocol::Openai,
        base_url: "http://localhost:1234/v1",
        needs_key: false,
        first_party: false,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillTemplate {
    pub id: Option<&'static str>,
    pub name: &'static str,
    pub description: Option<&'static str>,
    pub prompt: &'static str,
}

pub const SKILL_GALLERY: &[SkillTemplate] = &[
    SkillTemplate {
        id: None,
        name: r#"Key points"#,
        description: Some(r#"The page in short bullets"#),
        prompt: r#"List the key points of this page as short bullets, most important first."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Find the catch"#,
        description: Some(r#"Fees, limits and fine print"#),
        prompt: r#"Read this page as a careful lawyer would. What are the catches someone could miss: fees, limits, renewals, cancellation terms or uses of their data? Quote the lines they come from."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Counterarguments"#,
        description: Some(r#"The best case against it"#),
        prompt: r#"What are the strongest arguments against what this page claims? Say which are well supported and which are weak."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Action items"#,
        description: Some(r#"Tasks, owners and dates"#),
        prompt: r#"List every action item in this page or selection as a checklist, with who owns it and any deadline. Say if none are given."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Explain like I’m new"#,
        description: Some(r#"Plain words and an example"#),
        prompt: r#"Explain this to someone new to the subject: plain words, no jargon, and one everyday example."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Draft a reply"#,
        description: Some(r#"A short reply in my voice"#),
        prompt: r#"Draft a short, friendly reply to this message or email. Match its tone, keep it brief, and put anything you don’t know in [brackets] for me to fill in."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Quiz me"#,
        description: Some(r#"Five questions to check myself"#),
        prompt: r#"Write five quick questions to test what I learned from this page, mixing recall and understanding. Put the answers at the end."#,
    },
    SkillTemplate {
        id: None,
        name: r#"Sum up the reviews"#,
        description: Some(r#"What people say, on balance"#),
        prompt: r#"Summarise what the reviews or comments on this page say: the main opinions, roughly how many share each, and any standout points or warnings."#,
    },
];

pub const DEFAULT_SKILLS: &[SkillTemplate] = &[
    SkillTemplate {
        id: Some(r#"simple"#),
        name: r#"Explain simply"#,
        description: None,
        prompt: r#"Explain this page in plain language, as if to someone new to the topic."#,
    },
    SkillTemplate {
        id: Some(r#"points"#),
        name: r#"Key points"#,
        description: None,
        prompt: r#"List the key points of this page as short bullets."#,
    },
    SkillTemplate {
        id: Some(r#"questions"#),
        name: r#"What should I ask?"#,
        description: None,
        prompt: r#"What are the most useful questions to ask about this page?"#,
    },
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub prompt: String,
}

impl SkillTemplate {
    pub fn instantiate(&self, id: impl Into<String>) -> Skill {
        Skill {
            id: id.into(),
            name: self.name.to_owned(),
            prompt: self.prompt.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Ord, PartialOrd, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModelRole {
    Chat,
    Fast,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelRef {
    pub provider_id: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub estimated_usd: Option<f64>,
}

pub fn estimate_cost(model: &str, input_tokens: u64, output_tokens: u64) -> Option<f64> {
    let (input, output) = match model {
        "claude-fable-5-1" | "claude-fable-5" => (10.0, 50.0),
        "claude-opus-5-5" => (4.0, 20.0),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" => (5.0, 25.0),
        "claude-sonnet-5-5" | "claude-sonnet-5" => (2.0, 10.0),
        "claude-sonnet-4-6" => (3.0, 15.0),
        "claude-haiku-5-5" if input_tokens > 100_000 => (0.5, 2.5),
        "claude-haiku-5-5" => (0.1, 0.5),
        "claude-haiku-4-5" => (1.0, 5.0),
        _ => return None,
    };
    Some((input_tokens as f64 * input + output_tokens as f64 * output) / 1_000_000.0)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfiguredProvider {
    pub id: String,
    #[serde(flatten)]
    pub connection: ProviderConfig,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub has_key: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiState {
    pub providers: Vec<ConfiguredProvider>,
    pub roles: BTreeMap<ModelRole, ModelRef>,
    pub usage: BTreeMap<String, ProviderUsage>,
    pub disabled_hosts: Vec<String>,
    pub keys_protected: bool,
    pub hosted_available: bool,
    pub skills: Vec<Skill>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub ready: bool,
    pub model: Option<String>,
    pub provider_name: Option<String>,
    pub disabled_hosts: Vec<String>,
    pub hosted_available: bool,
    pub skills: Vec<Skill>,
}

pub const MAX_CHAT_IMAGES: usize = 6;
pub const MAX_CHAT_IMAGE_CHARS: usize = 3_000_000;
pub const MAX_MENTIONED_TABS: usize = 8;

pub fn is_chat_image(value: &str) -> bool {
    value.len() <= MAX_CHAT_IMAGE_CHARS
        && image_parts(value).is_some_and(|(kind, _)| kind != "image/gif")
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantRequest {
    pub messages: Vec<ChatMessage>,
    pub tab_id: Option<u64>,
    pub include_page: bool,
    #[serde(default)]
    pub extra_tab_ids: Vec<u64>,
    pub selection: Option<String>,
    #[serde(default)]
    pub web_search: bool,
    pub project_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantEvent {
    pub stream_id: String,
    #[serde(flatten)]
    pub event: AssistantUpdate,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum AssistantUpdate {
    Context {
        title: String,
        truncated: bool,
        source: ContextSource,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sources: Vec<CitationSource>,
    },
    Text {
        text: String,
    },
    Done {
        stop_reason: Option<String>,
    },
    Step {
        text: String,
    },
    Approval {
        approval_id: String,
        text: String,
        reason: String,
    },
    Error {
        message: String,
        #[serde(default)]
        network: bool,
    },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
        cost: Option<f64>,
    },
}

pub const TRANSLATE_LANGUAGES: &[(&str, &str)] = &[
    ("English", "en"),
    ("Spanish", "es"),
    ("French", "fr"),
    ("German", "de"),
    ("Portuguese", "pt"),
    ("Italian", "it"),
    ("Japanese", "ja"),
    ("Korean", "ko"),
    ("Chinese", "zh-CN"),
    ("Arabic", "ar"),
    ("Hindi", "hi"),
    ("Russian", "ru"),
];

pub fn parse_google_translation(value: &Value, expected: usize) -> Option<Vec<String>> {
    let items = value.as_array().filter(|items| items.len() == expected)?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .or_else(|| item.as_array()?.first()?.as_str())
                .map(str::to_owned)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTurn {
    #[serde(flatten)]
    pub message: ChatMessage,
    pub page_title: Option<String>,
    pub source: Option<ContextSource>,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<CitationSource>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSummary {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    pub name: Option<String>,
    pub project: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedChat {
    #[serde(flatten)]
    pub summary: ChatSummary,
    pub turns: Vec<SavedTurn>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssistantPrompt {
    pub text: String,
    pub selection: Option<String>,
    pub include_page: bool,
    pub image: Option<String>,
}

pub const ASSISTANT_NAME: &str = "scAI";
pub const SUMMARISE_PROMPT: &str = "Summarise this page.";
pub const VIDEO_SUMMARY_PROMPT: &str = "Summarise this video in two sentences, then list its key moments in order, each starting with its time from the transcript, like [1:23], so I can jump to them.";

pub fn is_video_page(url: &str) -> bool {
    Url::parse(url).ok().is_some_and(|url| {
        url.path() == "/watch"
            && url
                .host_str()
                .is_some_and(|host| host == "youtube.com" || host.ends_with(".youtube.com"))
    })
}

pub fn summarise_prompt_for(url: &str) -> &'static str {
    if is_video_page(url) {
        VIDEO_SUMMARY_PROMPT
    } else {
        SUMMARISE_PROMPT
    }
}

pub fn is_http_url(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once("://") else {
        return false;
    };
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

pub fn is_insecure_endpoint(url: &str) -> bool {
    Url::parse(url).ok().is_some_and(|url| {
        url.scheme() == "http"
            && !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    })
}
