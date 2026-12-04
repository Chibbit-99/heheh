pub use scterra::{assistant, citations, memory, reports, settings};
#[allow(dead_code)]
#[path = "../src/assistant/browser_service.rs"]
mod browser_service;

use axum::{
    Json, Router,
    extract::{Form, State},
    http::{StatusCode, header},
    routing::{get, post},
};
use browser_service::{ActionSettings, run_web_search_action};
use scterra::assistant::{
    ChatMessage, Protocol, Provider, ProviderConfig, ProviderSecret, Role,
    shared::{AssistantRequest, AssistantUpdate},
    web_search::WebSearch,
};
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Fixture {
    base: String,
    blocked: String,
    searches: Arc<Mutex<Vec<String>>>,
    model: Arc<Mutex<Vec<Value>>>,
}
async fn search(
    State(fixture): State<Fixture>,
    Form(form): Form<std::collections::HashMap<String, String>>,
) -> (StatusCode, String) {
    fixture.searches.lock().unwrap().push(form["q"].clone());
    if form["q"] == "search failure" {
        return (StatusCode::SERVICE_UNAVAILABLE, String::new());
    }
    (
        StatusCode::OK,
        format!(
            "<a class=\"result__a\" href=\"{}/article\">Useful page</a><a class=\"result__snippet\">Context</a><a class=\"result__a\" href=\"{}/blocked\">Blocked page</a>",
            fixture.base, fixture.blocked
        ),
    )
}
async fn article() -> ([(axum::http::HeaderName, &'static str); 1], String) {
    (
        [(header::CONTENT_TYPE, "text/html")],
        format!(
            "<title>Readable page</title><main>{}</main>",
            "Synthetic fact. ".repeat(24)
        ),
    )
}
async fn model(
    State(fixture): State<Fixture>,
    Json(body): Json<Value>,
) -> ([(axum::http::HeaderName, &'static str); 1], &'static str) {
    fixture.model.lock().unwrap().push(body);
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"A synthetic answer.\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
            "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":4}}\n\n",
            "data: [DONE]\n\n"
        ),
    )
}
#[tokio::test]
async fn web_action_searches_filters_cites_and_streams_model_reply() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fixture = Fixture {
        base: format!("http://127.0.0.1:{port}"),
        blocked: format!("http://localhost:{port}"),
        searches: Arc::default(),
        model: Arc::default(),
    };
    let app = Router::new()
        .route("/search", post(search))
        .route("/article", get(article))
        .route("/v1/chat/completions", post(model))
        .with_state(fixture.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = WebSearch::new(
        reqwest::Client::new(),
        Some(format!("{}/search", fixture.base)),
    );
    let provider = Provider::new(
        ProviderConfig {
            name: "fixture".into(),
            base_url: format!("{}/v1", fixture.base),
            protocol: Protocol::Openai,
            first_party: false,
            hosted: true,
        },
        ProviderSecret::default(),
    )
    .unwrap();
    let request = AssistantRequest {
        messages: vec![ChatMessage::text(Role::User, "synthetic question")],
        web_search: true,
        ..Default::default()
    };
    let settings = || ActionSettings {
        stream_id: "s1".into(),
        model: "fixture-model".into(),
        hosted: true,
        first_party: false,
        reply_style: "normal".into(),
        memory: vec![],
    };
    let mut events = Vec::new();
    run_web_search_action(
        &client,
        &provider,
        &request,
        vec![],
        &[format!("localhost:{port}")],
        settings(),
        |event| events.push(event),
    )
    .await;
    assert_eq!(
        *fixture.searches.lock().unwrap(),
        vec!["synthetic question"]
    );
    let AssistantUpdate::Context { sources, .. } = &events[0].event else {
        panic!("expected citations first")
    };
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].title, "Readable page");
    assert_eq!(sources[1].title, "Web search: synthetic question");
    assert!(events.iter().any(|event| matches!(&event.event, AssistantUpdate::Text { text } if text == "A synthetic answer.")));
    assert!(
        matches!(&events.last().unwrap().event, AssistantUpdate::Done { stop_reason: Some(reason) } if reason == "stop")
    );
    {
        let requests = fixture.model.lock().unwrap();
        let user = requests[0]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(user.contains("Synthetic fact."));
        assert!(user.contains("Useful page"));
        assert!(!user.contains("Blocked page"));
        assert!(user.contains("synthetic question"));
    }
    let mut disabled = request.clone();
    disabled.web_search = false;
    let mut no_web_events = Vec::new();
    run_web_search_action(
        &client,
        &provider,
        &disabled,
        vec![],
        &[],
        settings(),
        |event| no_web_events.push(event),
    )
    .await;
    assert_eq!(fixture.searches.lock().unwrap().len(), 1);
    assert!(
        !no_web_events
            .iter()
            .any(|event| matches!(event.event, AssistantUpdate::Context { .. }))
    );
    let failing = AssistantRequest {
        messages: vec![ChatMessage::text(Role::User, "search failure")],
        web_search: true,
        ..Default::default()
    };
    let local = scterra::assistant::context::PageContext {
        title: "Local page".into(),
        url: "https://example.test/".into(),
        text: "Available local context".into(),
        id: None,
    };
    let mut failure_events = Vec::new();
    run_web_search_action(
        &client,
        &provider,
        &failing,
        vec![(local, Some(4), scterra::citations::ContextSource::Page)],
        &[],
        settings(),
        |event| failure_events.push(event),
    )
    .await;
    assert!(
        matches!(&failure_events[0].event, AssistantUpdate::Context { sources, .. } if sources.len() == 1 && sources[0].title == "Local page")
    );
    assert!(matches!(
        &failure_events.last().unwrap().event,
        AssistantUpdate::Done { .. }
    ));
    server.abort();
}
