pub use scterra::{assistant, citations, memory, reports, settings};

#[path = "../src/assistant/browser_service.rs"]
#[allow(dead_code)]
mod browser_service;

use browser_service::{build_chat_request, prepare_context, requested_tabs, search_question};
use scterra::assistant::{
    ChatMessage, Role,
    context::PageContext,
    shared::{AssistantRequest, AssistantUpdate},
};
use scterra::citations::ContextSource;

fn page(title: &str, text: String) -> PageContext {
    PageContext {
        title: title.into(),
        url: format!("https://{title}.example/"),
        text,
        id: None,
    }
}

#[test]
fn chat_includes_numbered_web_sources_and_hosted_tool_policy() {
    let request = AssistantRequest {
        messages: vec![ChatMessage::text(Role::User, "What happened?")],
        selection: Some("excerpt".into()),
        web_search: true,
        ..Default::default()
    };
    let mut source = page("web", "A result".into());
    source.id = Some(1);
    let hosted = build_chat_request(
        &request,
        &[source.clone()],
        "model".into(),
        true,
        &[],
        "normal",
    );
    assert!(hosted.tools.is_empty());
    assert!(hosted.messages[0].content.contains("<page id=\"1\""));
    assert!(hosted.messages[0].content.contains("<selection>\nexcerpt"));
    assert!(hosted.system.contains("scterra-question"));
    let local = build_chat_request(&request, &[source], "model".into(), false, &[], "normal");
    assert_eq!(
        local
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect::<Vec<_>>(),
        vec!["write_report", "ask_user"]
    );
    assert_eq!(local.max_tokens, 16_000);
}

#[test]
fn uses_latest_user_question_only_when_web_search_is_enabled() {
    let mut request = AssistantRequest {
        web_search: true,
        messages: vec![
            ChatMessage::text(Role::User, "first"),
            ChatMessage::text(Role::Assistant, "answer"),
            ChatMessage::text(Role::User, "last"),
            ChatMessage::text(Role::Assistant, "partial"),
        ],
        ..Default::default()
    };
    assert_eq!(search_question(&request), Some("last"));
    request.web_search = false;
    assert_eq!(search_question(&request), None);
}

#[test]
fn tab_mentions_are_deduplicated_before_limit() {
    let request = AssistantRequest {
        tab_id: Some(3),
        include_page: true,
        extra_tab_ids: vec![3, 2, 2, 4, 5, 6, 7, 8, 9, 10, 11],
        ..Default::default()
    };
    assert_eq!(requested_tabs(&request), vec![3, 2, 4, 5, 6, 7, 8, 9, 10]);
}

#[test]
fn local_and_web_sources_share_budget_and_numbering() {
    let local = page("local", "x".repeat(60_001));
    let web = page("web", "result".into());
    let (pages, event) =
        prepare_context(vec![(local, Some(7), ContextSource::Pdf)], vec![web]).unwrap();
    assert_eq!(pages[0].text.len(), 60_000);
    assert_eq!(pages[1].id, Some(2));
    let AssistantUpdate::Context {
        title,
        truncated,
        source,
        sources,
    } = event
    else {
        panic!("expected context event")
    };
    assert_eq!(title, "local, web");
    assert!(truncated);
    assert_eq!(source, ContextSource::Page);
    assert_eq!(
        (sources[0].tab_id, sources[0].kind),
        (Some(7), ContextSource::Pdf)
    );
    assert_eq!(
        (sources[1].n, sources[1].tab_id, sources[1].kind),
        (2, None, ContextSource::Page)
    );
}
