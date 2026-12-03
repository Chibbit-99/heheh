use std::collections::BTreeMap;

use async_stream::try_stream;
use futures_util::{StreamExt, stream::BoxStream};
use reqwest::Method;
use serde_json::{Value, json};

use super::{
    AiError, ChatEvent, ChatMessage, ChatRequest, Effort, Provider, Role, ToolUse, image_parts,
    provider_error, server_events,
};

pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

fn pictures(urls: &[String]) -> Vec<Value> {
    urls.iter()
        .filter_map(|url| {
            image_parts(url).map(|(media, data)| {
                json!({
                    "type":"image", "source":{"type":"base64","media_type":media,"data":data}
                })
            })
        })
        .collect()
}

pub fn messages(turns: &[ChatMessage]) -> Vec<Value> {
    turns
        .iter()
        .map(|turn| {
            if turn.role == Role::Assistant && !turn.blocks.is_empty() {
                return json!({"role":turn.role,"content":turn.blocks});
            }
            let said =
                (!turn.content.is_empty()).then(|| json!({"type":"text","text":turn.content}));
            if !turn.tool_uses.is_empty() {
                let mut content: Vec<_> = said.into_iter().collect();
                content.extend(turn.tool_uses.iter().map(|tool| {
                    json!({"type":"tool_use","id":tool.id,"name":tool.name,
                "input":if tool.input.is_null() { json!({}) } else { tool.input.clone() }})
                }));
                return json!({"role":turn.role,"content":content});
            }
            if !turn.tool_results.is_empty() {
                let mut content: Vec<_> = turn
                    .tool_results
                    .iter()
                    .map(|tool| {
                        let output = if tool.images.is_empty() {
                            json!(tool.output)
                        } else {
                            let mut blocks = vec![json!({"type":"text","text":tool.output})];
                            blocks.extend(pictures(&tool.images));
                            json!(blocks)
                        };
                        json!({"type":"tool_result","tool_use_id":tool.id,"content":output})
                    })
                    .collect();
                content.extend(said);
                return json!({"role":turn.role,"content":content});
            }
            let mut shown = if turn.role == Role::User {
                pictures(&turn.images)
            } else {
                Vec::new()
            };
            if shown.is_empty() {
                return json!({"role":turn.role,"content":turn.content});
            }
            if let Some(said) = said {
                shown.insert(0, said);
            }
            json!({"role":turn.role,"content":shown})
        })
        .collect()
}

pub fn replay_blocks(content: &[Value]) -> Option<Vec<Value>> {
    if !content.iter().any(|block| {
        matches!(
            block["type"].as_str(),
            Some("thinking" | "redacted_thinking")
        )
    }) {
        return None;
    }
    content.iter().map(|block| Some(match block["type"].as_str()? {
        "thinking" => json!({"type":"thinking","thinking":block["thinking"],"signature":block["signature"]}),
        "redacted_thinking" => json!({"type":"redacted_thinking","data":block["data"]}),
        "text" => json!({"type":"text","text":block["text"]}),
        "tool_use" => json!({"type":"tool_use","id":block["id"],"name":block["name"],"input":if block["input"].is_null() { json!({}) } else { block["input"].clone() }}),
        _ => return None,
    })).collect()
}

pub(crate) async fn list_models(provider: &Provider) -> Result<Vec<String>, AiError> {
    let mut models = Vec::new();
    let mut path = "/models".to_owned();
    let mut seen = std::collections::HashSet::new();
    loop {
        let response = provider.send(Method::GET, &path, None, false).await?;
        let body: Value = response.json().await.map_err(|_| provider_error())?;
        models.extend(
            body["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry["id"].as_str().map(str::to_owned)),
        );
        if body["has_more"].as_bool() != Some(true) {
            return Ok(models);
        }
        let cursor = body["last_id"].as_str().ok_or_else(provider_error)?;
        if !seen.insert(cursor.to_owned()) || seen.len() > 100 {
            return Err(provider_error());
        }
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("after_id", cursor)
            .finish();
        path = format!("/models?{query}");
    }
}

pub(crate) fn chat(
    provider: &Provider,
    request: ChatRequest,
    override_effort: Option<String>,
) -> BoxStream<'_, Result<ChatEvent, AiError>> {
    Box::pin(try_stream! {
        let model = request.model.strip_prefix("claude-").unwrap_or("");
        let has_effort = ["opus-5", "sonnet-5", "haiku-5-5", "fable-5"].iter().any(|prefix| model.starts_with(prefix));
        let fallback = provider.config.first_party && ["opus-5", "sonnet-5-5", "fable-5-1"].iter().any(|prefix| model.starts_with(prefix));
        let mut body = json!({"model":request.model,"stream":true,"system":request.system,"messages":messages(&request.messages),"max_tokens":request.max_tokens});
        if let Some(value) = override_effort.as_deref().or_else(|| has_effort.then(|| request.effort.unwrap_or(Effort::Low).as_str())) {
            body["output_config"] = json!({"effort":value});
        }
        if request.reasoning && has_effort { body["thinking"] = json!({"type":"adaptive","display":"summarized"}); }
        if fallback { body["fallbacks"] = json!("default"); }
        if !request.tools.is_empty() {
            body["tools"] = Value::Array(request.tools.iter().map(|tool| json!({"name":tool.name,"description":tool.description,"input_schema":tool.parameters})).collect());
        }
        let response = provider.send(Method::POST, "/messages", Some(&body), fallback).await?;
        let mut events = server_events(response);
        let mut blocks = BTreeMap::<u64, (Value, String)>::new();
        let mut input_tokens = 0;
        let mut output_tokens = 0;
        let mut reason = None;
        let mut finished = false;
        while let Some(payload) = events.next().await {
            let payload = payload?;
            let Ok(event) = serde_json::from_str::<Value>(&payload) else { continue; };
            let index = event["index"].as_u64().unwrap_or(u64::MAX);
            match event["type"].as_str() {
                Some("error") => Err(provider_error())?,
                Some("message_start") => {
                    input_tokens = event["message"]["usage"]["input_tokens"].as_u64().unwrap_or(input_tokens);
                    output_tokens = event["message"]["usage"]["output_tokens"].as_u64().unwrap_or(output_tokens);
                }
                Some("content_block_start") if index != u64::MAX => {
                    blocks.insert(index, (event["content_block"].clone(), String::new()));
                }
                Some("content_block_delta") => {
                    if let Some((block, arguments)) = blocks.get_mut(&index) {
                        let delta = &event["delta"];
                        match delta["type"].as_str() {
                            Some("text_delta") => if let Some(text) = delta["text"].as_str() {
                                append(block, "text", text);
                                yield ChatEvent::Text(text.to_owned());
                            },
                            Some("thinking_delta") => if let Some(text) = delta["thinking"].as_str().filter(|text| !text.is_empty()) {
                                append(block, "thinking", text);
                                yield ChatEvent::Reasoning(text.to_owned());
                            },
                            Some("signature_delta") => if let Some(text) = delta["signature"].as_str() { append(block, "signature", text); },
                            Some("input_json_delta") => if let Some(text) = delta["partial_json"].as_str().filter(|text| !text.is_empty()) {
                                arguments.push_str(text);
                                if let (Some(name), Ok(index)) = (block["name"].as_str(), usize::try_from(index)) {
                                    yield ChatEvent::ToolDelta { index, name: name.to_owned(), text: text.to_owned() };
                                }
                            },
                            _ => {}
                        }
                    }
                }
                Some("message_delta") => {
                    input_tokens = event["usage"]["input_tokens"].as_u64().unwrap_or(input_tokens);
                    output_tokens = event["usage"]["output_tokens"].as_u64().unwrap_or(output_tokens);
                    reason = event["delta"]["stop_reason"].as_str().map(str::to_owned);
                }
                Some("message_stop") => { finished = true; break; }
                _ => {}
            }
        }
        if !finished { Err(provider_error())?; }
        let content: Vec<_> = blocks.into_values().map(|(mut block, arguments)| {
            if !arguments.is_empty() { block["input"] = serde_json::from_str(&arguments).unwrap_or(Value::Null); }
            block
        }).collect();
        if let Some(blocks) = replay_blocks(&content) { yield ChatEvent::Blocks(blocks); }
        for block in content {
            if block["type"] == "tool_use" && let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) {
                yield ChatEvent::Tool(ToolUse { id: id.into(), name: name.into(), input: block["input"].clone() });
            }
        }
        yield ChatEvent::Usage { input_tokens, output_tokens };
        yield ChatEvent::Stop(reason);
    })
}

fn append(block: &mut Value, field: &str, text: &str) {
    let mut combined = block[field].as_str().unwrap_or("").to_owned();
    combined.push_str(text);
    block[field] = json!(combined);
}
