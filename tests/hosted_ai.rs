use std::{
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use futures_util::{
    StreamExt,
    stream::{self, BoxStream},
};
use scterra::{
    assistant::{AiError, ChatEvent, ChatRequest, ErrorKind, Protocol, ToolUse},
    hosted_ai::{
        self, Config,
        limits::{Limiter, client_address},
        routes::{load_routes, weighted_order},
        upstream::{Upstream, UpstreamRouter},
    },
};
use serde_json::{Value, json};

struct Mock {
    seen: Arc<Mutex<Vec<ChatRequest>>>,
    events: Vec<Result<ChatEvent, AiError>>,
}

impl Upstream for Mock {
    fn stream(&self, request: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
        self.seen.lock().unwrap().push(request);
        stream::iter(self.events.clone()).boxed()
    }
}

fn mocked(events: Vec<Result<ChatEvent, AiError>>) -> Box<dyn Upstream> {
    Box::new(Mock {
        seen: Arc::default(),
        events,
    })
}

fn broken() -> Result<ChatEvent, AiError> {
    Err(AiError {
        kind: ErrorKind::Server,
        message: "private upstream details".into(),
    })
}

#[test]
fn shared_limit_configuration_never_silently_uses_local_counters() {
    let error = Config::load(|name| (name == "USE_KV").then(|| "true".into()))
        .unwrap_err()
        .to_string();
    assert!(error.contains("USE_KV=true"));
    assert!(error.contains("shared rate limits are not implemented"));
    assert!(Config::load(|name| (name == "USE_KV").then(|| "false".into())).is_ok());
    assert!(Config::load(|_| None).is_ok());
}

#[test]
fn numbered_routes_and_weighted_order() {
    let routes = load_routes(|name| {
        match name {
            "API_KEY_2" | "API_KEY_7" | "API_KEY_9" => Some("test secret"),
            "MODEL_2" | "MODEL_7" | "MODEL_9" => Some("model"),
            "BASE_URL_7" => Some("https://compatible.example/v1"),
            "WEIGHTING_7" => Some("9"),
            "WEIGHTING_9" => Some("0"),
            _ => None,
        }
        .map(str::to_owned)
    })
    .unwrap();
    assert_eq!(
        routes
            .iter()
            .map(|route| (route.id, route.format))
            .collect::<Vec<_>>(),
        [(2, Protocol::Anthropic), (7, Protocol::Openai)]
    );
    assert_eq!(weighted_order(&[1.0, 9.0], || 0.5), [1, 0]);
    assert_eq!(weighted_order(&[1.0, 9.0], || 0.05), [0, 1]);
    assert!(load_routes(|_| None).is_err());
    assert!(load_routes(|name| (name == "API_KEY_1").then(|| "key".into())).is_err());
}

#[tokio::test]
async fn weighted_failover_only_before_any_visible_output() {
    let reply = ChatEvent::Text("answer".into());
    let eventual = vec![Ok(reply.clone())];
    let router = UpstreamRouter::new(
        vec![
            (1.0, mocked(vec![broken()])),
            (1.0, mocked(eventual.clone())),
        ],
        || 0.0,
    );
    assert_eq!(
        router
            .stream(ChatRequest::default())
            .collect::<Vec<_>>()
            .await,
        eventual
    );

    let router = UpstreamRouter::new(
        vec![
            (1.0, mocked(vec![Ok(reply.clone()), broken()])),
            (1.0, mocked(eventual)),
        ],
        || 0.0,
    );
    assert_eq!(
        router
            .stream(ChatRequest::default())
            .collect::<Vec<_>>()
            .await,
        [Ok(reply), broken()]
    );
}

#[test]
fn address_and_token_limits_release_and_reset() {
    let zero = "198.51.100.1".parse::<IpAddr>().unwrap();
    let one = "198.51.100.2".parse::<IpAddr>().unwrap();
    assert_eq!(
        client_address(zero, Some("198.51.100.2, 192.0.2.1"), 0),
        zero
    );
    assert_eq!(
        client_address(zero, Some("198.51.100.2, 192.0.2.1"), 2),
        one
    );
    assert_eq!(
        client_address("2001:db8::1234".parse().unwrap(), None, 0),
        "2001:db8::".parse::<IpAddr>().unwrap()
    );

    let now = Arc::new(AtomicU64::new(0));
    let clock = now.clone();
    let limiter = Limiter::with_clock(
        Config {
            concurrent_per_ip: 1,
            global_tokens_per_day: 10,
            ..Config::default()
        },
        move || clock.load(Ordering::Relaxed),
    );
    let mut permit = limiter.admit(zero).unwrap();
    assert_eq!(limiter.admit(zero).err().unwrap().retry_after_seconds, 5);
    now.store(901, Ordering::Relaxed);
    let next = limiter.admit(zero).unwrap();
    permit.charge(10);
    drop(permit);
    assert_eq!(limiter.admit(one).err().unwrap().code, "busy");
    drop(next);
    now.store(86_400, Ordering::Relaxed);
    assert!(limiter.admit(one).is_ok());
}

async fn listen(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    format!("http://{address}")
}

#[tokio::test]
async fn hosted_chat_reports_discovery_limits_and_errors() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let reports = Arc::new(Mutex::new(Vec::new()));
    let sink = reports.clone();
    let upstream = Arc::new(Mock {
        seen: seen.clone(),
        events: vec![
            Ok(ChatEvent::Text("answer".into())),
            Ok(ChatEvent::Tool(ToolUse {
                id: "t1".into(),
                name: "view".into(),
                input: json!({"number":2}),
            })),
            Ok(ChatEvent::Stop(Some("tool_calls".into()))),
            Ok(ChatEvent::Usage {
                input_tokens: 3,
                output_tokens: 4,
            }),
        ],
    });
    let app = hosted_ai::router(
        Config {
            max_output_tokens: 31,
            requests_per_minute: 1,
            ..Config::default()
        },
        upstream,
        move |value| sink.lock().unwrap().push(value),
    );
    let address = listen(app).await;
    let client = reqwest::Client::new();
    let models: Value = client
        .get(format!("{address}/v1/models"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(models["data"][0]["id"], "scterra-chat");

    let chat_address = format!("{address}/v1/chat/completions");
    let invalid = client
        .post(&chat_address)
        .json(&json!({"messages":[{"role":"system","content":"s"}]}))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 400);
    let input = json!({
        "model":"other","max_tokens":1000,
        "messages":[{"role":"system","content":"s"},{"role":"user","content":"question"}],
        "tools":[{"type":"function","function":{"name":"view","description":"Inspect","parameters":{"type":"object"}}}]
    });
    let response = client
        .post(&chat_address)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let text = response.text().await.unwrap();
    for marker in [
        "answer",
        "tool_calls",
        "\"prompt_tokens\":3",
        "\"completion_tokens\":4",
        "data: [DONE]",
    ] {
        assert!(text.contains(marker));
    }
    {
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].model.is_empty());
        assert_eq!(requests[0].max_tokens, 31);
        assert_eq!(requests[0].tools[0].name, "view");
    }
    let response = client
        .post(&chat_address)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 429);
    assert_eq!(response.headers()["retry-after"], "60");
    let report = json!({"type":"usage","version":"1","electron":"cef","platform":"linux","arch":"x64","url":"discard"});
    assert_eq!(
        client
            .post(format!("{address}/v1/reports"))
            .json(&report)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert!(reports.lock().unwrap()[0].get("url").is_none());
    let broken_address = listen(hosted_ai::router(
        Config::default(),
        Arc::from(mocked(vec![broken()])),
        |_| {},
    ))
    .await;
    let response = client
        .post(format!("{broken_address}/v1/chat/completions"))
        .json(&input)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(response.contains("The AI service had a problem."));
    assert!(!response.contains("private upstream details"));
}

#[tokio::test]
async fn route_sets_model_key_and_custom_effort() {
    let upstream = axum::Router::new().route(
        "/v1/chat/completions",
        axum::routing::post(
            |headers: axum::http::HeaderMap, axum::Json(body): axum::Json<Value>| async move {
                assert_eq!(headers["authorization"], "Bearer route-test-key");
                assert_eq!(body["model"], "gateway-alias");
                assert_eq!(body["reasoning_effort"], "minimal");
                assert_eq!(body["messages"][0]["role"], "user");
                "data: {\"choices\":[{\"delta\":{\"content\":\"yes\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n"
            },
        ),
    );
    let endpoint = format!("{}/v1", listen(upstream).await);
    let routes = load_routes(|name| match name {
        "API_KEY_2" => Some("route-test-key".into()),
        "MODEL_2" => Some("gateway-alias".into()),
        "REASONING_2" => Some("minimal".into()),
        "BASE_URL_2" => Some(endpoint.clone()),
        _ => None,
    })
    .unwrap();
    let router = UpstreamRouter::from_routes(routes).unwrap();
    let response = router
        .stream(ChatRequest {
            messages: vec![scterra::assistant::ChatMessage::text(
                scterra::assistant::Role::User,
                "hello",
            )],
            ..ChatRequest::default()
        })
        .collect::<Vec<_>>()
        .await;
    assert_eq!(
        response,
        [
            Ok(ChatEvent::Text("yes".into())),
            Ok(ChatEvent::Stop(Some("stop".into())))
        ]
    );
}

#[tokio::test]
async fn cancelled_reply_charges_estimated_tokens() {
    struct Pending;
    impl Upstream for Pending {
        fn stream(&self, _: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
            stream::once(async { Ok(ChatEvent::Text("partial".into())) })
                .chain(stream::pending())
                .boxed()
        }
    }
    let address = listen(hosted_ai::router(
        Config {
            global_tokens_per_day: 1,
            concurrent_per_ip: 1,
            ..Config::default()
        },
        Arc::new(Pending),
        |_| {},
    ))
    .await;
    let client = reqwest::Client::new();
    let request = json!({"messages":[{"role":"user","content":"question"}]});
    let url = format!("{address}/v1/chat/completions");
    let mut response = client.post(&url).json(&request).send().await.unwrap();
    assert!(String::from_utf8_lossy(&response.chunk().await.unwrap().unwrap()).contains("partial"));
    drop(response);
    let final_status = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let response = client.post(&url).json(&request).send().await.unwrap();
            if response.status() != 429 {
                break response.status();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(final_status, 503);
}

#[test]
fn original_rate_limit_fixtures_cover_minute_daily_and_distinct_addresses() {
    let now = Arc::new(AtomicU64::new(1_000));
    let clock = now.clone();
    let limiter = Limiter::with_clock(
        Config {
            requests_per_minute: 2,
            requests_per_day: 3,
            concurrent_per_ip: 1,
            ..Config::default()
        },
        move || clock.load(Ordering::Relaxed),
    );
    let first: IpAddr = "1.1.1.1".parse().unwrap();
    let second: IpAddr = "2.2.2.2".parse().unwrap();
    let permit = limiter.admit(first).unwrap();
    let concurrent = limiter.admit(first).err().unwrap();
    assert_eq!(
        (concurrent.code, concurrent.retry_after_seconds),
        ("rate_limited", 5)
    );
    drop(permit);
    drop(limiter.admit(first).unwrap());
    let rate = limiter.admit(first).err().unwrap();
    assert_eq!((rate.code, rate.retry_after_seconds), ("rate_limited", 60));
    drop(limiter.admit(second).unwrap());
    now.store(1_080, Ordering::Relaxed);
    drop(limiter.admit(first).unwrap());
    assert_eq!(limiter.admit(first).err().unwrap().code, "daily_limit");
    now.store(86_400, Ordering::Relaxed);
    drop(limiter.admit(first).unwrap());
}

#[test]
fn original_token_limit_and_proxy_boundary_fixtures() {
    let address: IpAddr = "1.1.1.1".parse().unwrap();
    let other: IpAddr = "9.9.9.9".parse().unwrap();
    let limiter = Limiter::with_clock(
        Config {
            tokens_per_day: 15,
            global_tokens_per_day: 30,
            ..Config::default()
        },
        || 1_000,
    );
    let mut permit = limiter.admit(address).unwrap();
    permit.charge(15);
    drop(permit);
    assert_eq!(limiter.admit(address).err().unwrap().code, "daily_limit");
    let mut permit = limiter.admit(other).unwrap();
    permit.charge(15);
    drop(permit);
    assert_eq!(limiter.admit(other).err().unwrap().code, "busy");
    assert_eq!(client_address(address, Some("6.6.6.6"), 0), address);
    assert_eq!(
        client_address("10.0.0.1".parse().unwrap(), Some("6.6.6.6, 7.7.7.7"), 1),
        "7.7.7.7".parse::<IpAddr>().unwrap()
    );
    assert_eq!(
        client_address("2001:db8:1:2:aaaa::1".parse().unwrap(), None, 0),
        client_address("2001:db8:1:2:bbbb::9".parse().unwrap(), None, 0)
    );
}

#[tokio::test]
async fn invalid_chat_requests_do_not_consume_the_request_budget() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let address = listen(hosted_ai::router(
        Config {
            max_body_bytes: 200,
            max_input_chars: 50,
            requests_per_minute: 1,
            ..Config::default()
        },
        Arc::new(Mock {
            seen: seen.clone(),
            events: vec![Ok(ChatEvent::Text("ok".into()))],
        }),
        |_| {},
    ))
    .await;
    let client = reqwest::Client::new();
    let url = format!("{address}/v1/chat/completions");
    for (input, status) in [
        (
            json!({"messages":[{"role":"user","content":"x".repeat(500)}]}),
            413,
        ),
        (
            json!({"messages":[{"role":"user","content":"x".repeat(60)}]}),
            400,
        ),
        (json!({"messages":[]}), 400),
        (json!({"messages":[{"role":"tool","content":"x"}]}), 400),
        (
            json!({"messages":[{"role":"user","content":"hi"}],"tools":[{"type":"nope"}]}),
            400,
        ),
    ] {
        assert_eq!(
            client
                .post(&url)
                .json(&input)
                .send()
                .await
                .unwrap()
                .status(),
            status,
            "{input}"
        );
    }
    assert_eq!(
        client.post(&url).body("{").send().await.unwrap().status(),
        400
    );
    assert!(seen.lock().unwrap().is_empty());
    let response = client
        .post(&url)
        .json(&json!({"messages":[{"role":"user","content":"hi"}]}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(response.text().await.unwrap().contains("ok"));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn reports_are_validated_redacted_and_limited_before_recording() {
    let reports = Arc::new(Mutex::new(Vec::new()));
    let sink = reports.clone();
    let address = listen(hosted_ai::router(
        Config::default(),
        Arc::from(mocked(vec![])),
        move |report| sink.lock().unwrap().push(report),
    ))
    .await;
    let client = reqwest::Client::new();
    let url = format!("{address}/v1/reports");
    let environment = json!({"type":"crash","version":"0.1.0","electron":"45.1.0","platform":"linux","arch":"x64","kind":"page","reason":"crashed","url":"https://secret","extra":1});
    assert_eq!(
        client
            .post(&url)
            .json(&json!({"type":"other"}))
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    let mut invalid = environment.clone();
    invalid["version"] = json!("x".repeat(99));
    assert_eq!(
        client
            .post(&url)
            .json(&invalid)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        client
            .post(&url)
            .body("x".repeat(4097))
            .send()
            .await
            .unwrap()
            .status(),
        413
    );
    for _ in 0..30 {
        assert_eq!(
            client
                .post(&url)
                .json(&environment)
                .send()
                .await
                .unwrap()
                .status(),
            200
        );
    }
    assert_eq!(
        client
            .post(&url)
            .json(&environment)
            .send()
            .await
            .unwrap()
            .status(),
        429
    );
    let recorded = reports.lock().unwrap();
    assert_eq!(recorded.len(), 30);
    assert_eq!(
        recorded[0],
        json!({"type":"crash","version":"0.1.0","electron":"45.1.0","platform":"linux","arch":"x64","kind":"page","reason":"crashed"})
    );
}

#[tokio::test]
async fn tools_and_consecutive_tool_results_are_passed_to_upstream() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let address = listen(hosted_ai::router(
        Config::default(),
        Arc::new(Mock {
            seen: seen.clone(),
            events: vec![Ok(ChatEvent::Tool(ToolUse {
                id: "c1".into(),
                name: "read".into(),
                input: json!({"path":"a"}),
            }))],
        }),
        |_| {},
    ))
    .await;
    let response = reqwest::Client::new().post(format!("{address}/v1/chat/completions")).json(&json!({
        "tools":[{"type":"function","function":{"name":"read","description":"d","parameters":{"type":"object"}}}],
        "messages":[
            {"role":"user","content":"Hi"},
            {"role":"assistant","content":null,"tool_calls":[{"id":"c0","type":"function","function":{"name":"list","arguments":"{}"}}]},
            {"role":"tool","tool_call_id":"c0","content":"files"},
            {"role":"tool","tool_call_id":"c2","content":"more files"}
        ]
    })).send().await.unwrap();
    assert_eq!(response.status(), 200);
    let text = response.text().await.unwrap();
    assert!(text.contains("\"tool_calls\""));
    assert!(text.contains("\"id\":\"c1\""));
    let requests = seen.lock().unwrap();
    assert_eq!(requests[0].tools[0].name, "read");
    assert_eq!(requests[0].messages[1].tool_uses[0].id, "c0");
    assert_eq!(requests[0].messages[1].tool_uses[0].input, json!({}));
    assert_eq!(requests[0].messages[2].tool_results.len(), 2);
    assert_eq!(requests[0].messages[2].tool_results[0].output, "files");
    assert_eq!(requests[0].messages[2].tool_results[1].id, "c2");
}

#[tokio::test]
async fn completed_usage_enforces_daily_and_global_budgets_over_http() {
    for (config, expected) in [
        (
            Config {
                requests_per_day: 1,
                ..Config::default()
            },
            429,
        ),
        (
            Config {
                tokens_per_day: 15,
                ..Config::default()
            },
            429,
        ),
        (
            Config {
                global_tokens_per_day: 15,
                ..Config::default()
            },
            503,
        ),
    ] {
        let address = listen(hosted_ai::router(
            config,
            Arc::from(mocked(vec![Ok(ChatEvent::Usage {
                input_tokens: 10,
                output_tokens: 5,
            })])),
            |_| {},
        ))
        .await;
        let url = format!("{address}/v1/chat/completions");
        let client = reqwest::Client::new();
        let request = json!({"messages":[{"role":"user","content":"hi"}]});
        let response = client.post(&url).json(&request).send().await.unwrap();
        assert_eq!(response.status(), 200);
        response.text().await.unwrap();
        assert_eq!(
            client
                .post(&url)
                .json(&request)
                .send()
                .await
                .unwrap()
                .status(),
            expected
        );
    }
}

#[tokio::test]
async fn concurrent_slot_is_released_when_the_reply_finishes() {
    struct Slow(Arc<tokio::sync::Semaphore>);
    impl Upstream for Slow {
        fn stream(&self, _: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
            let gate = self.0.clone();
            stream::once(async move {
                let _permit = gate.acquire().await.unwrap();
                Ok(ChatEvent::Usage {
                    input_tokens: 1,
                    output_tokens: 1,
                })
            })
            .boxed()
        }
    }
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let address = listen(hosted_ai::router(
            Config {
                concurrent_per_ip: 1,
                ..Config::default()
            },
            Arc::new(Slow(gate.clone())),
            |_| {},
        ))
        .await;
        let url = format!("{address}/v1/chat/completions");
        let client = reqwest::Client::new();
        let request = json!({"messages":[{"role":"user","content":"hi"}]});
        let first = client.post(&url).json(&request).send().await.unwrap();
        assert_eq!(first.status(), 200);
        assert_eq!(
            client
                .post(&url)
                .json(&request)
                .send()
                .await
                .unwrap()
                .status(),
            429
        );
        gate.add_permits(1);
        first.text().await.unwrap();
        let next = client.post(&url).json(&request).send().await.unwrap();
        assert_eq!(next.status(), 200);
        gate.add_permits(1);
        next.text().await.unwrap();
    })
    .await
    .expect("concurrency test timed out");
}

#[tokio::test]
async fn cancelled_tool_heavy_requests_count_towards_the_daily_budget() {
    struct Pending;
    impl Upstream for Pending {
        fn stream(&self, _: ChatRequest) -> BoxStream<'_, Result<ChatEvent, AiError>> {
            stream::once(async { Ok(ChatEvent::Text("partial".into())) })
                .chain(stream::pending())
                .boxed()
        }
    }
    for tool_heavy_request in [
        json!({"messages":[{"role":"user","content":"hi"}],"tools":[{"type":"function","function":{"name":"read","description":"x".repeat(600),"parameters":{}}}]}),
        json!({"messages":[{"role":"user","content":"hi"},{"role":"assistant","content":null,"tool_calls":[{"id":"call","function":{"name":"read","arguments":json!({"data":"x".repeat(600)}).to_string()}}]},{"role":"tool","tool_call_id":"call","content":"ok"}]}),
        json!({"messages":[{"role":"user","content":"hi"},{"role":"assistant","content":null,"tool_calls":[{"id":"call","function":{"name":"read","arguments":"x".repeat(600)}}]},{"role":"tool","tool_call_id":"call","content":"ok"}]}),
    ] {
        let address = listen(hosted_ai::router(
            Config {
                tokens_per_day: 100,
                concurrent_per_ip: 1,
                ..Config::default()
            },
            Arc::new(Pending),
            |_| {},
        ))
        .await;
        let client = reqwest::Client::new();
        let url = format!("{address}/v1/chat/completions");
        let mut first = client
            .post(&url)
            .json(&tool_heavy_request)
            .send()
            .await
            .unwrap();
        assert!(
            String::from_utf8_lossy(&first.chunk().await.unwrap().unwrap()).contains("partial")
        );
        drop(first);
        let blocked_code = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                let response = client
                    .post(&url)
                    .json(&json!({"messages":[{"role":"user","content":"hi"}]}))
                    .send()
                    .await
                    .unwrap();
                assert_eq!(response.status(), 429, "tool-heavy input must be charged");
                let code = response.json::<Value>().await.unwrap()["error"]["code"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                if code == "daily_limit" {
                    break;
                }
                assert_eq!(code, "rate_limited");
                tokio::task::yield_now().await;
            }
        })
        .await;
        assert!(blocked_code.is_ok());
    }
}
