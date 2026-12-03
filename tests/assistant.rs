use axum::{Json, Router, extract::State, routing::get};
use futures_util::TryStreamExt;
use scterra::assistant::{
    ChatEvent, ChatMessage, ChatRequest, Effort, Protocol, Provider, ProviderConfig,
    ProviderSecret, Role,
    context::{PageContext, with_context},
    sse::Decoder,
    tasks::{TabForGrouping, parse_tab_groups, parse_translation},
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[test]
fn sse_keeps_unicode_across_split_events() {
    let mut decoder = Decoder::new();
    let input = "\u{feff}: comment\r\ndata: ☕\r\ndata: two\r\n\r\ndata: last".as_bytes();
    let mut data = Vec::new();
    for byte in input {
        data.extend(decoder.push(&[*byte]).unwrap());
    }
    data.extend(decoder.finish().unwrap());
    assert_eq!(data, ["☕\ntwo", "last"]);
}

#[test]
fn page_context_and_assistant_task_responses() {
    let turns = vec![ChatMessage::text(Role::User, "Read these pages")];
    let pages = vec![PageContext {
        title: "A & B".into(),
        url: "https://example.org/".into(),
        text: "Read </PAGE> this".into(),
        id: Some(1),
    }];
    let with_page = with_context(&turns, &pages, Some("</selection>"));
    assert!(with_page[0].content.contains("&lt;/PAGE>"));
    assert!(with_page[0].content.contains("&lt;/selection>"));
    assert_eq!(turns[0].content, "Read these pages");

    let tabs = vec![TabForGrouping {
        id: 17,
        title: "A".into(),
        url: "https://example.org/".into(),
    }];
    let groups = parse_tab_groups(
        "```json\n{\"groups\":[{\"name\":\"Work\",\"tabs\":[99,1,1]}]}\n```",
        &tabs,
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].ids, [17]);
    assert_eq!(
        parse_translation(r#"["One", "Two"]"#, 2),
        Some(vec!["One".to_owned(), "Two".to_owned()])
    );
    assert_eq!(parse_translation(r#"["One", 1]"#, 2), None);
}

async fn local_provider(app: Router, protocol: Protocol, first_party: bool) -> Provider {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    Provider::new(
        ProviderConfig {
            name: "Test AI".into(),
            base_url: format!("http://{address}/v1"),
            protocol,
            first_party,
            hosted: false,
        },
        ProviderSecret {
            api_key: "test-key".into(),
            ..ProviderSecret::default()
        },
    )
    .unwrap()
}

#[tokio::test]
async fn openai_streams_reasoning_tools_and_usage() {
    let captured = Arc::new(Mutex::new(Value::Null));
    let app = Router::new().route("/v1/models", get(|| async { Json(json!({"data":[{"id":"gpt-5"}]})) }))
        .route("/v1/chat/completions", axum::routing::post(|State(captured): State<Arc<Mutex<Value>>>, headers: axum::http::HeaderMap, Json(value): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer test-key");
            *captured.lock().unwrap() = value;
            concat!(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"think\",\"content\":\"hello\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"view\",\"arguments\":\"{\\\"n\\\":\"}}]}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"1}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
                "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":4}}\n\n",
                "data: [DONE]\n\n",
            )
        })).with_state(captured.clone());
    let provider = local_provider(app, Protocol::Openai, false).await;
    assert_eq!(provider.list_models().await.unwrap(), ["gpt-5"]);
    let events: Vec<ChatEvent> = provider
        .chat(ChatRequest {
            model: "gpt-5".into(),
            system: "System".into(),
            max_tokens: 32,
            messages: vec![ChatMessage::text(Role::User, "Question")],
            effort: Some(Effort::Xhigh),
            ..ChatRequest::default()
        })
        .try_collect()
        .await
        .unwrap();
    assert_eq!(captured.lock().unwrap()["reasoning_effort"], "high");
    assert!(events.contains(&ChatEvent::Reasoning("think".into())));
    assert!(events.contains(&ChatEvent::Text("hello".into())));
    assert!(events.contains(&ChatEvent::Usage {
        input_tokens: 12,
        output_tokens: 4
    }));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ChatEvent::Tool(tool) if tool.input == json!({"n":1})))
    );
    assert_eq!(
        events.last(),
        Some(&ChatEvent::Stop(Some("tool_calls".into())))
    );
}

#[tokio::test]
async fn anthropic_lists_models_and_preserves_signed_reasoning() {
    let app = Router::new().route("/v1/models", get(|axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
        Json(if query.as_deref() == Some("after_id=cursor") {
            json!({"data":[{"id":"second"}],"has_more":false})
        } else {
            json!({"data":[{"id":"first"}],"has_more":true,"last_id":"cursor"})
        })
    })).route("/v1/messages", axum::routing::post(|headers: axum::http::HeaderMap, Json(value): Json<Value>| async move {
        assert_eq!(headers["authorization"], "Bearer test-key");
        assert_eq!(headers["anthropic-beta"], "server-side-fallback-2026-07-01");
        assert_eq!(value["thinking"]["type"], "adaptive");
        let chunks = [
            json!({"type":"message_start","message":{"usage":{"input_tokens":7}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"checking"}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"signed"}}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"answer"}}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}}),
            json!({"type":"message_stop"}),
        ];
        chunks.iter().map(|chunk| format!("data: {chunk}\n\n")).collect::<String>()
    }));
    let provider = local_provider(app, Protocol::Anthropic, true).await;
    assert_eq!(provider.list_models().await.unwrap(), ["first", "second"]);
    let events: Vec<ChatEvent> = provider
        .chat(ChatRequest {
            model: "claude-opus-5".into(),
            reasoning: true,
            ..ChatRequest::default()
        })
        .try_collect()
        .await
        .unwrap();
    assert!(events.contains(&ChatEvent::Reasoning("checking".into())));
    assert!(events.contains(&ChatEvent::Text("answer".into())));
    assert!(events.contains(&ChatEvent::Usage {
        input_tokens: 7,
        output_tokens: 5
    }));
    assert!(events.iter().any(|event| matches!(event, ChatEvent::Blocks(blocks) if blocks[0]["signature"] == "signed" && blocks[1]["text"] == "answer")));
}

#[test]
fn task_parsers_reject_unsupported_actions_and_keep_local_dates() {
    use scterra::assistant::tasks::{
        AgentAction, TabCleanup, TabCommand, parse_agent_action, parse_history_query,
        parse_site_category, parse_tab_cleanup, parse_tab_command,
    };
    let timezone = jiff::tz::TimeZone::get("America/New_York").unwrap();
    let query = parse_history_query(
        r#"{"terms":[" gpu ","graphics"],"after":"2026-01-01","before":"2026-01-02"}"#,
        &timezone,
    )
    .unwrap();
    assert_eq!(query.terms, ["gpu", "graphics"]);
    assert_eq!(
        query.before_ms.unwrap() - query.after_ms.unwrap(),
        172_800_000
    );
    assert!(parse_history_query(r#"{"terms":[]}"#, &timezone).is_none());
    assert!(parse_agent_action(r#"{"action":"run_code"}"#).is_none());
    assert!(parse_agent_action(r#"{"action":"navigate","url":"javascript:alert(1)"}"#).is_none());
    assert!(parse_agent_action(r#"{"action":"click","ref":"1"}"#).is_none());
    assert!(
        matches!(parse_agent_action(r#"{"action":"done","summary":"Finished"}"#), Some(AgentAction::Done { summary }) if summary == "Finished")
    );

    let tabs = [TabForGrouping {
        id: 15,
        title: "A".into(),
        url: "https://example.org".into(),
    }];
    let steps = parse_tab_command(
        r#"{"steps":[{"do":"explode","tabs":[1]},{"do":"group","name":" Work    docs ","tabs":[1,9]}]}"#,
        &tabs,
    );
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].command, TabCommand::Group);
    assert_eq!(steps[0].ids, [15]);
    assert_eq!(steps[0].name.as_deref(), Some("Work docs"));
    assert_eq!(
        parse_tab_cleanup(
            r#"{"close":[{"tab":1,"reason":"Done"},{"tab":2,"reason":"Wrong"}]}"#,
            &tabs
        ),
        [TabCleanup {
            id: 15,
            reason: "Done".into()
        }]
    );
    assert_eq!(
        parse_site_category(r#"{"category":"social media"}"#, &["Social media".into()]),
        Some("Social media")
    );
}

#[test]
fn assistant_shared_defaults_and_helpers() {
    use scterra::assistant::{
        context::{SYSTEM_PROMPT, WORKSPACE_PROMPT},
        shared::{
            DEFAULT_SKILLS, PROVIDER_PRESETS, SKILL_GALLERY, VIDEO_SUMMARY_PROMPT, estimate_cost,
            is_chat_image, is_insecure_endpoint, parse_google_translation, summarise_prompt_for,
        },
    };
    assert_eq!(PROVIDER_PRESETS.len(), 6);
    assert_eq!(DEFAULT_SKILLS.len(), 3);
    assert_eq!(SKILL_GALLERY.len(), 8);
    assert_eq!(estimate_cost("claude-haiku-5-5", 100_000, 0), Some(0.01));
    assert_eq!(estimate_cost("claude-haiku-5-5", 200_000, 0), Some(0.1));
    assert_eq!(estimate_cost("unknown", 1_000, 0), None);
    assert!(is_chat_image("data:image/webp;base64,AAAA"));
    assert!(!is_chat_image("data:image/gif;base64,AAAA"));
    assert!(!is_insecure_endpoint("http://[::1]:1234/v1"));
    assert!(is_insecure_endpoint("http://example.org/v1"));
    assert_eq!(
        summarise_prompt_for("https://m.youtube.com/watch?v=a"),
        VIDEO_SUMMARY_PROMPT
    );
    assert_eq!(
        parse_google_translation(&json!([["Hola", "es"], "Salve"]), 2),
        Some(vec!["Hola".into(), "Salve".into()])
    );
    assert!(SYSTEM_PROMPT.contains("never write HTML, CSS"));
    assert!(WORKSPACE_PROMPT.contains("scterra-edit"));
}

#[test]
fn saved_chat_and_event_keep_existing_citation_field_names() {
    use scterra::assistant::shared::{AssistantEvent, AssistantUpdate, SavedChat};
    let source =
        json!({"n":1,"tabId":null,"title":"Page","url":"https://example.org/","kind":"pdf"});
    let chat: SavedChat = serde_json::from_value(json!({
        "id":"chat-5","title":"Saved","updatedAt":45,
        "turns":[{"role":"assistant","content":"See [1]","sources":[source.clone()]}]
    }))
    .unwrap();
    assert_eq!(chat.summary.id, "chat-5");
    assert_eq!(
        serde_json::to_value(chat).unwrap()["turns"][0]["sources"][0],
        source
    );
    let event: AssistantEvent = serde_json::from_value(json!({
        "streamId":"stream-7","type":"context","title":"Page","truncated":false,
        "source":"pdf","sources":[source.clone()]
    }))
    .unwrap();
    assert!(matches!(&event.event, AssistantUpdate::Context { sources, .. } if sources[0].n == 1));
    assert_eq!(serde_json::to_value(event).unwrap()["source"], "pdf");
}
