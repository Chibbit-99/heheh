//! State for the browser assistant panel, independent of the desktop view.
use crate::assistant::{
    ChatMessage, Role,
    shared::{
        AiStatus, AssistantEvent, AssistantPrompt, AssistantRequest, AssistantUpdate,
        MAX_CHAT_IMAGES, MAX_MENTIONED_TABS, SavedTurn,
    },
};
use crate::citations::{CitationSource, ContextSource};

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
