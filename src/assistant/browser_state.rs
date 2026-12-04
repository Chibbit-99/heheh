//! State for the browser assistant panel, independent of the desktop view.
use crate::assistant::{
    ChatMessage, Role,
    shared::{
        AiStatus, AssistantEvent, AssistantPrompt, AssistantRequest, AssistantUpdate,
        MAX_CHAT_IMAGES, MAX_MENTIONED_TABS, SavedTurn,
    },
};
use crate::citations::{CitationSource, ContextSource};
use serde::{Deserialize, Serialize};

pub struct Turn {
    pub saved: SavedTurn,
    pub error: Option<String>,
    pub network: bool,
    pub steps: Vec<String>,
}
impl Turn {
    fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            saved: SavedTurn {
                message: ChatMessage::text(role, content),
                page_title: None,
                source: None,
                truncated: false,
                sources: Vec::new(),
            },
            error: None,
            network: false,
            steps: Vec::new(),
        }
    }
}
#[derive(Default)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cost: Option<f64>,
    pub context: u64,
}

pub struct BrowserAssistant {
    pub open: bool,
    pub status: AiStatus,
    pub turns: Vec<Turn>,
    pub chat_id: Option<String>,
    pub stream_id: Option<String>,
    pub include_page: bool,
    pub web_search: bool,
    pub selection: Option<String>,
    pub image: Option<String>,
    pub mentions: Vec<u64>,
    pub approval: Option<(String, String, String)>,
    pub focus_request: u64,
    pub usage: Usage,
}
impl Default for BrowserAssistant {
    fn default() -> Self {
        Self {
            open: false,
            status: AiStatus::default(),
            turns: Vec::new(),
            chat_id: None,
            stream_id: None,
            include_page: true,
            web_search: false,
            selection: None,
            image: None,
            mentions: Vec::new(),
            approval: None,
            focus_request: 0,
            usage: Usage {
                cost: Some(0.0),
                ..Usage::default()
            },
        }
    }
}
impl BrowserAssistant {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.focus_request += 1;
    }
    pub fn close(&mut self) {
        self.open = false;
    }
    pub fn mention(&mut self, id: u64) {
        if self.mentions.len() < MAX_MENTIONED_TABS && !self.mentions.contains(&id) {
            self.mentions.push(id);
        }
    }
    pub fn unmention(&mut self, id: u64) {
        self.mentions.retain(|i| *i != id);
    }
    /// Returns the request for the host to dispatch. IDs are created by the host.
    pub fn send(
        &mut self,
        text: &str,
        stream_id: String,
        new_chat_id: String,
        tab_id: Option<u64>,
        split_ids: &[u64],
    ) -> Option<AssistantRequest> {
        let words = text.trim();
        let words = if words.is_empty() && self.image.is_some() {
            "What does this picture show?"
        } else {
            words
        };
        if self.stream_id.is_some() || !self.status.ready || words.is_empty() {
            return None;
        }
        self.turns
            .retain(|turn| !turn.saved.message.content.is_empty() && turn.error.is_none());
        let mut sent = Turn::new(Role::User, words);
        if let Some(image) = self.image.take() {
            sent.saved.message.images.push(image);
        }
        self.turns.push(sent);
        let mut messages: Vec<_> = self
            .turns
            .iter()
            .map(|turn| turn.saved.message.clone())
            .collect();
        let pictured: Vec<usize> = messages
            .iter()
            .enumerate()
            .filter_map(|(i, m)| (!m.images.is_empty()).then_some(i))
            .collect();
        for index in pictured
            .iter()
            .take(pictured.len().saturating_sub(MAX_CHAT_IMAGES))
        {
            messages[*index].images.clear();
        }
        let mut mentions = std::mem::take(&mut self.mentions);
        if self.include_page
            && split_ids.len() == 2
            && tab_id.is_some_and(|id| split_ids.contains(&id))
            && let Some(partner) = split_ids.iter().copied().find(|id| Some(*id) != tab_id)
            && !mentions.contains(&partner)
        {
            mentions.insert(0, partner);
            mentions.truncate(MAX_MENTIONED_TABS);
        }
        let request = AssistantRequest {
            messages,
            tab_id,
            include_page: self.include_page,
            extra_tab_ids: mentions,
            selection: self.selection.take(),
            web_search: self.web_search,
            project_id: None,
        };
        self.turns.push(Turn::new(Role::Assistant, ""));
        self.stream_id = Some(stream_id);
        self.chat_id.get_or_insert(new_chat_id);
        Some(request)
    }
    pub fn on_event(&mut self, event: AssistantEvent) {
        if self.stream_id.as_deref() != Some(event.stream_id.as_str()) {
            return;
        }
        let Some(last) = self.turns.last_mut() else {
            return;
        };
        match event.event {
            AssistantUpdate::Text { text } => last.saved.message.content.push_str(&text),
            AssistantUpdate::Context {
                title,
                truncated,
                source,
                sources,
            } => {
                last.saved.page_title = Some(title);
                last.saved.truncated = truncated;
                last.saved.source = Some(source);
                last.saved.sources = sources;
            }
            AssistantUpdate::Error { message, network } => {
                last.error = Some(message);
                last.network = network;
                self.stream_id = None;
                self.approval = None;
            }
            AssistantUpdate::Step { text } => last.steps.push(text),
            AssistantUpdate::Approval {
                approval_id,
                text,
                reason,
            } => self.approval = Some((approval_id, text, reason)),
            AssistantUpdate::Usage {
                input_tokens,
                output_tokens,
                cost,
            } => {
                self.usage.input += input_tokens;
                self.usage.output += output_tokens;
                self.usage.cost = self.usage.cost.zip(cost).map(|(a, b)| a + b);
                self.usage.context = input_tokens + output_tokens;
            }
            AssistantUpdate::Done { .. } => {
                self.stream_id = None;
                self.approval = None;
            }
        }
    }
    pub fn reset(&mut self) -> Option<String> {
        let cancel = self.stream_id.take();
        self.turns.clear();
        self.chat_id = None;
        self.selection = None;
        self.image = None;
        self.include_page = true;
        self.usage = Usage {
            cost: Some(0.0),
            ..Usage::default()
        };
        cancel
    }
    /// Remove the last exchange and prepare the last question to be sent again.
    pub fn retry_text(&mut self) -> Option<String> {
        if self.stream_id.is_some() {
            return None;
        }
        let index = self
            .turns
            .iter()
            .rposition(|turn| turn.saved.message.role == Role::User)?;
        let text = self.turns[index].saved.message.content.clone();
        self.image = self.turns[index].saved.message.images.first().cloned();
        self.turns.truncate(index);
        Some(text)
    }
    /// Open the panel and return a nonempty prompt for the caller to send.
    pub fn apply_prompt(&mut self, prompt: AssistantPrompt) -> Option<String> {
        self.open = true;
        self.selection = prompt.selection;
        self.include_page = prompt.include_page;
        if prompt.image.is_some() {
            self.image = prompt.image;
        }
        self.focus_request += 1;
        (!prompt.text.is_empty()).then_some(prompt.text)
    }
    pub fn sources(&self) -> Option<(&[CitationSource], Option<ContextSource>)> {
        self.turns
            .last()
            .map(|turn| (turn.saved.sources.as_slice(), turn.saved.source))
    }
}

/// JSON payload emitted by the assistant panel's `assistant-action` event.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "action",
    content = "value",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum PanelAction {
    Web(bool),
    Page(bool),
    Send(String),
    Stop,
    New,
    Close,
}

/// Work that the native host performs after applying a panel action.
pub enum PanelEffect {
    None,
    Close,
    Start {
        stream_id: String,
        request: AssistantRequest,
    },
    Cancel {
        stream_id: String,
    },
}

/// Browser-derived values are supplied by the host, never by the panel.
/// Stream IDs must be unique per request so late events cannot target a new one.
pub struct PanelSendContext<'a> {
    pub stream_id: String,
    pub chat_id: String,
    pub tab_id: Option<u64>,
    pub split_ids: &'a [u64],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelSnapshot<'a> {
    pub ready: bool,
    pub hosted_available: bool,
    pub model: Option<&'a str>,
    pub web_search: bool,
    pub include_page: bool,
    pub streaming: bool,
    pub page_readable: bool,
    pub turns: Vec<PanelTurn<'a>>,
}

#[derive(Serialize)]
pub struct PanelTurn<'a> {
    pub role: Role,
    pub content: &'a str,
    pub error: Option<&'a str>,
    pub sources: &'a [CitationSource],
}

/// The panel bridge owns state but leaves request execution and UI dispatch to its host.
/// The host parses action JSON, handles the returned effect, and sends serialized
/// snapshots as data to the panel. After service events it calls `on_event` and
/// publishes a fresh snapshot. The `Start` request can be prepared on CEF's UI
/// thread and streamed on an async executor; `Cancel` drops that stream's future.
#[derive(Default)]
pub struct PanelBridge {
    pub state: BrowserAssistant,
}

impl PanelBridge {
    pub fn snapshot(&self, page_readable: bool) -> PanelSnapshot<'_> {
        PanelSnapshot {
            ready: self.state.status.ready,
            hosted_available: self.state.status.hosted_available,
            model: self.state.status.model.as_deref(),
            web_search: self.state.web_search,
            include_page: self.state.include_page,
            streaming: self.state.stream_id.is_some(),
            page_readable,
            turns: self
                .state
                .turns
                .iter()
                .map(|turn| PanelTurn {
                    role: turn.saved.message.role,
                    content: &turn.saved.message.content,
                    error: turn.error.as_deref(),
                    sources: &turn.saved.sources,
                })
                .collect(),
        }
    }

    pub fn handle(&mut self, action: PanelAction, context: PanelSendContext<'_>) -> PanelEffect {
        match action {
            PanelAction::Web(on) => self.state.web_search = on,
            PanelAction::Page(on) => self.state.include_page = on,
            PanelAction::Close => {
                self.state.close();
                return PanelEffect::Close;
            }
            PanelAction::New => {
                if let Some(stream_id) = self.state.reset() {
                    return PanelEffect::Cancel { stream_id };
                }
            }
            PanelAction::Stop => {
                if let Some(stream_id) = self.state.stream_id.clone() {
                    // Closing the stream here makes late results harmless even if cancellation races.
                    self.state.on_event(AssistantEvent {
                        stream_id: stream_id.clone(),
                        event: AssistantUpdate::Done {
                            stop_reason: Some("cancelled".into()),
                        },
                    });
                    return PanelEffect::Cancel { stream_id };
                }
            }
            PanelAction::Send(text) => {
                let stream_id = context.stream_id;
                if let Some(request) = self.state.send(
                    &text,
                    stream_id.clone(),
                    context.chat_id,
                    context.tab_id,
                    context.split_ids,
                ) {
                    return PanelEffect::Start { stream_id, request };
                }
            }
        }
        PanelEffect::None
    }

    pub fn on_event(&mut self, event: AssistantEvent) {
        self.state.on_event(event);
    }
}
