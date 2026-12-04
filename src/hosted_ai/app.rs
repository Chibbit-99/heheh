use std::{
    collections::HashMap,
    convert::Infallible,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{ConnectInfo, Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use serde_json::{Value, json};

use crate::assistant::shared::HOSTED_MODEL;
use crate::assistant::{ChatEvent, ChatMessage, ChatRequest, Role, ToolOutput, ToolSpec, ToolUse};

use super::{
    Config,
    limits::{Limiter, Permit, client_address},
    upstream::Upstream,
};

const MAX_REPORT_BYTES: usize = 4096;
const REPORTS_PER_HOUR: u8 = 30;
const REPORT_WINDOW: Duration = Duration::from_secs(3600);

#[derive(Clone)]
struct App {
    config: Config,
    upstream: Arc<dyn Upstream>,
    limiter: Arc<Limiter>,
    report_counts: Arc<Mutex<HashMap<IpAddr, (u8, Instant)>>>,
    record: Arc<dyn Fn(Value) + Send + Sync>,
}

pub fn router(
    config: Config,
    upstream: Arc<dyn Upstream>,
    record: impl Fn(Value) + Send + Sync + 'static,
) -> Router {
    Router::new().fallback(handle).with_state(App {
        limiter: Limiter::new(config.clone()),
        config,
        upstream,
        report_counts: Arc::default(),
        record: Arc::new(record),
    })
}

fn failure(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({"error":{"code":code,"message":message}})),
    )
        .into_response()
}

async fn body(
    request: Request,
    limit: usize,
) -> Result<Value, (StatusCode, &'static str, &'static str)> {
    let too_large = (
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        "This request is too large.",
    );
    if request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|size| size > limit)
    {
        return Err(too_large);
    }
    let bytes = to_bytes(request.into_body(), limit)
        .await
        .map_err(|_| too_large)?;
    serde_json::from_slice(&bytes).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "bad_request",
            "The request is not valid JSON.",
        )
    })
}

async fn handle(State(app): State<App>, request: Request) -> Response {
    let address = {
        let remote = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        let forwarded = request
            .headers()
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok());
        client_address(remote, forwarded, app.config.trusted_proxy_hops)
    };
    match (request.method(), request.uri().path()) {
        (&Method::GET, "/health") => Json(json!({"ok":true})).into_response(),
        (&Method::GET, "/v1/models") => {
            Json(json!({"object":"list","data":[{"id":HOSTED_MODEL,"object":"model"}]}))
                .into_response()
        }
        (&Method::POST, "/v1/chat/completions") => {
            let value = match body(request, app.config.max_body_bytes).await {
                Ok(value) => value,
                Err((status, code, message)) => return failure(status, code, message),
            };
            let chat = match parse_chat(&value, &app.config) {
                Ok(chat) => chat,
                Err(message) => return failure(StatusCode::BAD_REQUEST, "bad_request", message),
            };
            match app.limiter.admit(address) {
                Ok(permit) => stream_reply(app.upstream, chat, permit),
                Err(limit) => {
                    let status = if limit.code == "busy" {
                        StatusCode::SERVICE_UNAVAILABLE
                    } else {
                        StatusCode::TOO_MANY_REQUESTS
                    };
                    (
                        [(header::RETRY_AFTER, limit.retry_after_seconds.to_string())],
                        failure(status, limit.code, "The free AI limit has been reached."),
                    )
                        .into_response()
                }
            }
        }
        (_, "/v1/chat/completions") => failure(
            StatusCode::METHOD_NOT_ALLOWED,
            "method_not_allowed",
            "Use POST.",
        ),
        (&Method::POST, "/v1/reports") => {
            let value = match body(request, MAX_REPORT_BYTES).await {
                Ok(value) => value,
                Err((StatusCode::PAYLOAD_TOO_LARGE, code, message)) => {
                    return failure(StatusCode::PAYLOAD_TOO_LARGE, code, message);
                }
                Err(_) => {
                    return failure(
                        StatusCode::BAD_REQUEST,
                        "bad_request",
                        "Not a valid report.",
                    );
                }
            };
            let Some(report) = parse_report(&value) else {
                return failure(
                    StatusCode::BAD_REQUEST,
                    "bad_request",
                    "Not a valid report.",
                );
            };
            {
                let now = Instant::now();
                let mut counts = app
                    .report_counts
                    .lock()
                    .unwrap_or_else(|err| err.into_inner());
                if counts.len() >= 10_000 {
                    counts.retain(|_, entry| now.duration_since(entry.1) < REPORT_WINDOW);
                }
                let slot = counts.entry(address).or_insert((0, now));
                if now.duration_since(slot.1) >= REPORT_WINDOW {
                    *slot = (0, now);
                }
                if slot.0 >= REPORTS_PER_HOUR {
                    return failure(
                        StatusCode::TOO_MANY_REQUESTS,
                        "rate_limited",
                        "Too many reports.",
                    );
                }
                slot.0 += 1;
            }
            (app.record)(report);
            Json(json!({"ok":true})).into_response()
        }
        _ => failure(StatusCode::NOT_FOUND, "not_found", "Not found."),
    }
}

fn chars(text: &str) -> usize {
    text.encode_utf16().count()
}

fn parse_chat(value: &Value, config: &Config) -> Result<ChatRequest, &'static str> {
    let messages = value["messages"]
        .as_array()
        .filter(|messages| (1..=500).contains(&messages.len()))
        .ok_or("messages is required.")?;
    let tools = value
        .get("tools")
        .map(parse_tools)
        .transpose()?
        .unwrap_or_default();
    let mut size = if value.get("tools").is_some() {
        chars(&serde_json::to_string(&tools).unwrap_or_default())
    } else {
        0
    };
    let mut system = Vec::new();
    let mut turns = Vec::<ChatMessage>::new();
    for message in messages {
        let role = message["role"].as_str();
        let content = message["content"].as_str();
        match role {
            Some("tool") => {
                let (Some(content), Some(id)) = (content, message["tool_call_id"].as_str()) else {
                    return Err("Each tool result needs text content and an id.");
                };
                size += chars(content);
                let result = ToolOutput {
                    id: id.into(),
                    tool: String::new(),
                    output: content.into(),
                    images: Vec::new(),
                };
                if let Some(last) = turns
                    .last_mut()
                    .filter(|turn| !turn.tool_results.is_empty())
                {
                    last.tool_results.push(result);
                } else {
                    let mut turn = ChatMessage::text(Role::User, "");
                    turn.tool_results.push(result);
                    turns.push(turn);
                }
            }
            Some("assistant") if message.get("tool_calls").is_some() => {
                let invalid = "tool_calls is not valid.";
                let calls = message["tool_calls"]
                    .as_array()
                    .filter(|calls| !calls.is_empty())
                    .ok_or(invalid)?;
                if content.is_none() && message.get("content") != Some(&Value::Null) {
                    return Err(invalid);
                }
                let content = content.unwrap_or("");
                size += chars(content);
                let mut turn = ChatMessage::text(Role::Assistant, content);
                for call in calls {
                    let id = call["id"].as_str().ok_or(invalid)?;
                    let name = call["function"]["name"].as_str().ok_or(invalid)?;
                    let arguments = call["function"]["arguments"].as_str().ok_or(invalid)?;
                    size += chars(arguments);
                    let input = serde_json::from_str(arguments).unwrap_or_else(|_| json!({}));
                    turn.tool_uses.push(ToolUse {
                        id: id.into(),
                        name: name.into(),
                        input,
                    });
                }
                turns.push(turn);
            }
            _ => {
                let content = content.ok_or("Each message needs text content.")?;
                size += chars(content);
                match role {
                    Some("system") => system.push(content),
                    Some("user") => turns.push(ChatMessage::text(Role::User, content)),
                    Some("assistant") => turns.push(ChatMessage::text(Role::Assistant, content)),
                    _ => return Err("Unknown message role."),
                }
            }
        }
    }
    if size > config.max_input_chars {
        return Err("This request is too long.");
    }
    if turns.first().map(|turn| turn.role) != Some(Role::User)
        || turns.last().map(|turn| turn.role) != Some(Role::User)
    {
        return Err("The conversation must start and end with a user message.");
    }
    let max_tokens = value["max_tokens"]
        .as_f64()
        .filter(|value| *value > 0.0)
        .map_or(config.max_output_tokens, |value| {
            (value as u64).min(config.max_output_tokens)
        });
    Ok(ChatRequest {
        system: system.join("\n\n"),
        messages: turns,
        max_tokens,
        tools,
        ..ChatRequest::default()
    })
}

fn parse_tools(value: &Value) -> Result<Vec<ToolSpec>, &'static str> {
    let invalid = "tools is not valid.";
    value
        .as_array()
        .filter(|items| items.len() <= 32)
        .ok_or(invalid)?
        .iter()
        .map(|item| {
            let func = &item["function"];
            let name = func["name"]
                .as_str()
                .filter(|name| chars(name) <= 64)
                .ok_or(invalid)?;
            let description = func["description"].as_str().ok_or(invalid)?;
            let parameters = &func["parameters"];
            if item["type"] != "function" || !(parameters.is_object() || parameters.is_array()) {
                return Err(invalid);
            }
            Ok(ToolSpec {
                name: name.into(),
                description: description.into(),
                parameters: parameters.clone(),
            })
        })
        .collect()
}

fn parse_report(value: &Value) -> Option<Value> {
    let kind = value["type"].as_str()?;
    let valid = |field: &str, max| value[field].as_str().filter(|text| chars(text) <= max);
    let mut report = serde_json::Map::new();
    report.insert("type".into(), json!(kind));
    for field in ["version", "electron", "platform", "arch"] {
        report.insert(field.into(), json!(valid(field, 32)?));
    }
    match kind {
        "usage" => {}
        "crash" => {
            for (field, limit) in [("kind", 16), ("reason", 64)] {
                report.insert(field.into(), json!(valid(field, limit)?));
            }
            if value.get("stack").is_some() {
                report.insert("stack".into(), json!(valid("stack", 2000)?));
            }
        }
        _ => return None,
    }
    Some(Value::Object(report))
}

fn stream_reply(upstream: Arc<dyn Upstream>, chat: ChatRequest, mut permit: Permit) -> Response {
    // Count tool definitions and prior tool calls as well as visible text.
    // Otherwise a client could send a large tool schema and cancel before an
    // upstream usage report arrives, avoiding almost all of its daily charge.
    let tool_chars = if chat.tools.is_empty() {
        0
    } else {
        chars(&serde_json::to_string(&chat.tools).unwrap_or_default())
    };
    let input = chars(&chat.system)
        + tool_chars
        + chat
            .messages
            .iter()
            .map(|message| {
                chars(&message.content)
                    + message
                        .tool_results
                        .iter()
                        .map(|result| chars(&result.output))
                        .sum::<usize>()
                    + message
                        .tool_uses
                        .iter()
                        .map(|call| chars(&call.input.to_string()))
                        .sum::<usize>()
            })
            .sum::<usize>();
    permit.charge(input.div_ceil(4) as u64);
    let stream = async_stream::stream! {
        let id = rand::random::<u128>();
        let id = format!("{id:032x}");
        let chunk = |object: Value| {
            let mut value = json!({"id":id,"object":"chat.completion.chunk","model":HOSTED_MODEL});
            if let (Some(base), Some(fields)) = (value.as_object_mut(), object.as_object()) {
                base.extend(fields.clone());
            }
            Ok::<_, Infallible>(format!("data: {value}\n\n"))
        };
        let mut events = upstream.stream(chat);
        let mut tool_index = 0;
        let mut output = 0;
        let mut usage = None;
        let mut stop = None;
        while let Some(event) = events.next().await {
            match event {
                Ok(ChatEvent::Text(text)) => {
                    output += chars(&text);
                    if usage.is_none() { permit.charge((input + output).div_ceil(4) as u64); }
                    yield chunk(json!({"choices":[{"index":0,"delta":{"content":text}}]}));
                }
                Ok(ChatEvent::Tool(tool)) => {
                    let arguments = tool.input.to_string();
                    output += chars(&arguments);
                    if usage.is_none() { permit.charge((input + output).div_ceil(4) as u64); }
                    yield chunk(json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":tool_index,"id":tool.id,"type":"function","function":{"name":tool.name,"arguments":arguments}}]}}]}));
                    tool_index += 1;
                }
                Ok(ChatEvent::Usage { input_tokens, output_tokens }) => {
                    usage = Some((input_tokens, output_tokens));
                    permit.charge(input_tokens.saturating_add(output_tokens));
                }
                Ok(ChatEvent::Stop(reason)) => stop = reason,
                Ok(_) => {}
                Err(_) => {
                    yield chunk(json!({"error":{"message":"The AI service had a problem."}}));
                    return;
                }
            }
        }
        let (input_tokens, output_tokens) = usage.unwrap_or_default();
        yield chunk(json!({"choices":[{"index":0,"delta":{},"finish_reason":stop}]}));
        yield chunk(json!({"choices":[],"usage":{"prompt_tokens":input_tokens,"completion_tokens":output_tokens}}));
        yield Ok("data: [DONE]\n\n".to_owned());
    };
    (
        [
            (header::CONTENT_TYPE, "text/event-stream"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}
