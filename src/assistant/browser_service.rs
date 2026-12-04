//! Browser assistant context preparation, including optional web-search sources.
//!
//! The desktop caller supplies page extraction and web search; keeping the
//! preparation independent lets both use the browser's own request context.

use crate::assistant::{
    ChatRequest, Role,
    context::{
        ASK_TOOL_PROMPT, MAX_PAGE_CHARS, PageContext, REPORT_TOOL_PROMPT, SYSTEM_PROMPT, ask_tool,
        report_tool, trim_page, with_context,
    },
    shared::{AssistantRequest, AssistantUpdate, MAX_MENTIONED_TABS},
};
use crate::citations::{CitationSource, ContextSource};
use std::collections::HashSet;

/// Construct the ordinary chat request after collecting page and search context.
pub fn build_chat_request(
    request: &AssistantRequest,
    pages: &[PageContext],
    model: String,
    hosted: bool,
    memory: &[crate::memory::MemoryNote],
    reply_style: &str,
) -> ChatRequest {
    let instructions = if hosted {
        crate::reports::questions::QUESTION_INSTRUCTIONS.to_owned()
    } else {
        format!("{REPORT_TOOL_PROMPT}\n\n{ASK_TOOL_PROMPT}")
    };
    ChatRequest {
        model,
        system: format!(
            "{}{}{}\n\n{}",
            SYSTEM_PROMPT.as_str(),
            crate::memory::memory_prompt(memory),
            crate::settings::reply_style_prompt(reply_style),
            instructions
        ),
        messages: with_context(&request.messages, pages, request.selection.as_deref()),
        max_tokens: 16_000,
        tools: if hosted {
            Vec::new()
        } else {
            vec![report_tool(), ask_tool()]
        },
        ..Default::default()
    }
}

/// The most recent user message is the search query when search is enabled.
pub fn search_question(request: &AssistantRequest) -> Option<&str> {
    request
        .web_search
        .then(|| {
            request
                .messages
                .iter()
                .rev()
                .find(|message| message.role == Role::User)
                .map_or("", |message| message.content.as_str())
        })
        .filter(|question| !question.is_empty())
}

/// Preserve mention order, removing duplicates before applying the upstream limit.
pub fn requested_tabs(request: &AssistantRequest) -> Vec<u64> {
    let mut seen = HashSet::new();
    request
        .tab_id
        .into_iter()
        .filter(|_| request.include_page)
        .chain(request.extra_tab_ids.iter().copied())
        .filter(|id| seen.insert(*id))
        .take(MAX_MENTIONED_TABS + 1)
        .collect()
}

/// Prepare the numbered pages and context event sent before the model request.
pub fn prepare_context(
    local: Vec<(PageContext, Option<i64>, ContextSource)>,
    web: Vec<PageContext>,
) -> Option<(Vec<PageContext>, AssistantUpdate)> {
    let found: Vec<_> = local
        .into_iter()
        .chain(
            web.into_iter()
                .map(|page| (page, None, ContextSource::Page)),
        )
        .collect();
    if found.is_empty() {
        return None;
    }
    let limit = MAX_PAGE_CHARS / found.len();
    let mut sources = Vec::with_capacity(found.len());
    let mut pages = Vec::with_capacity(found.len());
    let mut truncated = false;
    for (index, (mut page, tab_id, kind)) in found.into_iter().enumerate() {
        let (text, was_truncated) = trim_page(&page.text, limit);
        truncated |= was_truncated;
        page.text = text.to_owned();
        page.id = Some((index + 1) as u64);
        sources.push(CitationSource {
            n: (index + 1) as u64,
            tab_id,
            title: page.title.clone(),
            url: page.url.clone(),
            kind,
        });
        pages.push(page);
    }
    let event = AssistantUpdate::Context {
        title: pages
            .iter()
            .map(|page| page.title.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        truncated,
        source: if sources.len() == 1 {
            sources[0].kind
        } else {
            ContextSource::Page
        },
        sources,
    };
    Some((pages, event))
}

/// Gather web context through the browser session; a failed search does not
/// prevent the assistant from answering with its other available sources.
#[cfg(feature = "desktop")]
pub fn prepare_web_context(
    context: cef::RequestContext,
    request: &AssistantRequest,
    disabled_hosts: Vec<String>,
    local: Vec<(PageContext, Option<i64>, ContextSource)>,
    complete: impl FnOnce(Option<(Vec<PageContext>, AssistantUpdate)>) + 'static,
) {
    let Some(question) = search_question(request).map(str::to_owned) else {
        complete(prepare_context(local, Vec::new()));
        return;
    };
    crate::assistant::web_search::cef_web_context::web_context(
        context,
        question,
        Default::default(),
        move |address| {
            url::Url::parse(address).ok().is_some_and(|url| {
                let Some(host) = url.host_str() else {
                    return false;
                };
                let host = url
                    .port()
                    .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
                disabled_hosts.contains(&host)
            })
        },
        move |result| complete(prepare_context(local, result.unwrap_or_default())),
    );
}
