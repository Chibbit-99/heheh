use scterra::assistant::{
    browser_state::{PanelAction, PanelBridge, PanelEffect, PanelSendContext},
    shared::{AssistantEvent, AssistantUpdate},
};

fn context(id: &str) -> PanelSendContext<'_> {
    PanelSendContext {
        stream_id: id.into(),
        chat_id: "chat".into(),
        tab_id: Some(8),
        split_ids: &[],
    }
}

#[test]
fn panel_actions_are_typed_and_stale_events_are_ignored_after_stop() {
    let mut bridge = PanelBridge::default();
    bridge.state.status.ready = true;
    assert!(serde_json::from_str::<PanelAction>(r#"{"action":"web","value":"true"}"#).is_err());
    assert!(
        serde_json::from_str::<PanelAction>(r#"{"action":"send","value":"x","extra":1}"#).is_err()
    );
    let action =
        serde_json::from_str::<PanelAction>(r#"{"action":"send","value":"hello"}"#).unwrap();
    let PanelEffect::Start { stream_id, request } = bridge.handle(action, context("first")) else {
        panic!("expected request")
    };
    assert_eq!(stream_id, "first");
    assert!(!request.web_search);
    assert!(matches!(
        bridge.handle(PanelAction::Send("duplicate".into()), context("second")),
        PanelEffect::None
    ));
    assert!(
        matches!(bridge.handle(PanelAction::Stop, context("unused")), PanelEffect::Cancel { stream_id } if stream_id == "first")
    );
    bridge.on_event(AssistantEvent {
        stream_id: "first".into(),
        event: AssistantUpdate::Text {
            text: "late".into(),
        },
    });
    assert!(!bridge.snapshot(true).streaming);
    assert_eq!(bridge.snapshot(true).turns.last().unwrap().content, "");
}

#[test]
fn new_chat_cancels_the_old_request_and_preserves_search_preference() {
    let mut bridge = PanelBridge::default();
    bridge.state.status.ready = true;
    bridge.handle(PanelAction::Web(true), context("unused"));
    bridge.handle(PanelAction::Page(false), context("unused"));
    let PanelEffect::Start { request, .. } =
        bridge.handle(PanelAction::Send("question".into()), context("live"))
    else {
        panic!("expected request")
    };
    assert!(request.web_search);
    assert!(!request.include_page);
    assert!(
        matches!(bridge.handle(PanelAction::New, context("unused")), PanelEffect::Cancel { stream_id } if stream_id == "live")
    );
    let snapshot = bridge.snapshot(true);
    assert!(snapshot.web_search);
    assert!(snapshot.include_page);
    assert!(snapshot.turns.is_empty());
}

#[test]
fn closing_panel_is_an_explicit_host_effect() {
    let mut bridge = PanelBridge::default();
    bridge.state.open = true;
    assert!(matches!(
        bridge.handle(PanelAction::Close, context("unused")),
        PanelEffect::Close
    ));
    assert!(!bridge.state.open);
}
