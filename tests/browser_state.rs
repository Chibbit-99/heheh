pub use scterra::{assistant, citations};
#[allow(dead_code)]
#[path = "../src/assistant/browser_state.rs"]
mod browser_state;
use browser_state::BrowserAssistant;
use scterra::assistant::shared::{AssistantEvent, AssistantUpdate};
use scterra::citations::{CitationSource, ContextSource};
fn event(stream: &str, event: AssistantUpdate) -> AssistantEvent {
    AssistantEvent {
        stream_id: stream.into(),
        event,
    }
}
#[test]
fn send_carries_search_and_split_context_then_consumes_selection_and_mentions() {
    let mut state = BrowserAssistant::default();
    state.status.ready = true;
    state.web_search = true;
    state.selection = Some("selected".into());
    state.mention(7);
    state.mention(7);
    let request = state
        .send("  why?  ", "stream".into(), "chat".into(), Some(3), &[3, 4])
        .unwrap();
    assert_eq!(request.messages[0].content, "why?");
    assert!(request.web_search);
    assert_eq!(request.extra_tab_ids, vec![4, 7]);
    assert_eq!(request.selection.as_deref(), Some("selected"));
    assert!(state.mentions.is_empty() && state.selection.is_none());
    assert!(
        state
            .send("again", "two".into(), "other".into(), None, &[])
            .is_none()
    );
}
#[test]
fn events_from_old_streams_are_ignored_and_sources_are_kept() {
    let mut state = BrowserAssistant::default();
    state.status.ready = true;
    state
        .send("question", "live".into(), "chat".into(), None, &[])
        .unwrap();
    state.on_event(event(
        "old",
        AssistantUpdate::Text {
            text: "wrong".into(),
        },
    ));
    state.on_event(event(
        "live",
        AssistantUpdate::Context {
            title: "Source".into(),
            truncated: false,
            source: ContextSource::Page,
            sources: vec![CitationSource {
                n: 1,
                tab_id: None,
                title: "Source".into(),
                url: "https://example.com".into(),
                kind: ContextSource::Page,
            }],
        },
    ));
    state.on_event(event(
        "live",
        AssistantUpdate::Text {
            text: "answer".into(),
        },
    ));
    state.on_event(event(
        "live",
        AssistantUpdate::Usage {
            input_tokens: 10,
            output_tokens: 5,
            cost: Some(0.1),
        },
    ));
    state.on_event(event("live", AssistantUpdate::Done { stop_reason: None }));
    assert_eq!(state.turns.last().unwrap().saved.message.content, "answer");
    assert_eq!(state.sources().unwrap().0[0].url, "https://example.com");
    assert_eq!(state.usage.context, 15);
    assert!(state.stream_id.is_none());
}
#[test]
fn error_and_reset_release_the_active_stream() {
    let mut state = BrowserAssistant::default();
    state.status.ready = true;
    state
        .send("question", "live".into(), "chat".into(), None, &[])
        .unwrap();
    state.on_event(event(
        "live",
        AssistantUpdate::Error {
            message: "offline".into(),
            network: true,
        },
    ));
    assert!(state.stream_id.is_none());
    assert!(state.turns.last().unwrap().network);
    state
        .send("retry", "next".into(), "other".into(), None, &[])
        .unwrap();
    assert_eq!(state.reset().as_deref(), Some("next"));
    assert!(state.turns.is_empty());
}
