use std::collections::BTreeMap;

use async_stream::try_stream;
use futures_util::{StreamExt, stream::BoxStream};
use reqwest::Method;
use serde_json::{Value, json};

use super::{
    AiError, ChatEvent, ChatMessage, ChatRequest, Effort, Provider, Role, ToolUse, image_parts,
    provider_error, server_events,
};

fn pictures(urls: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<Value> {
    urls.into_iter()
        .filter_map(|url| {
            let url = url.as_ref();
            image_parts(url).map(|_| json!({"type":"image_url","image_url":{"url":url}}))
        })
        .collect()
}

pub fn messages(turns: &[ChatMessage]) -> Vec<Value> {
    let mut out = Vec::new();
    for turn in turns {
        if !turn.tool_uses.is_empty() {
            let calls: Vec<_> = turn.tool_uses.iter().map(|tool| json!({
                "id":tool.id,"type":"function","function":{"name":tool.name,"arguments":if tool.input.is_null() { "{}".into() } else { tool.input.to_string() }}
            })).collect();
            out.push(json!({"role":turn.role,"content":(!turn.content.is_empty()).then_some(&turn.content),"tool_calls":calls}));
            continue;
        }
        if !turn.tool_results.is_empty() {
            out.extend(
                turn.tool_results.iter().map(
                    |tool| json!({"role":"tool","tool_call_id":tool.id,"content":tool.output}),
                ),
            );
            let shots = pictures(turn.tool_results.iter().flat_map(|tool| &tool.images));
            if !shots.is_empty() {
                let mut content =
                    vec![json!({"type":"text","text":"(Pictures from the tool results above.)"})];
                content.extend(shots);
                out.push(json!({"role":"user","content":content}));
            }
            if !turn.content.is_empty() {
                out.push(json!({"role":turn.role,"content":turn.content}));
            }
            continue;
        }
        let mut shown = if turn.role == Role::User {
            pictures(&turn.images)
        } else {
            Vec::new()
        };
        if shown.is_empty() {
            out.push(json!({"role":turn.role,"content":turn.content}));
        } else {
            if !turn.content.is_empty() {
                shown.insert(0, json!({"type":"text","text":turn.content}));
            }
            out.push(json!({"role":turn.role,"content":shown}));
        }
    }
    out
}

pub fn effort(value: Effort) -> &'static str {
    match value {
        Effort::Xhigh | Effort::Max => "high",
        other => other.as_str(),
    }
}

pub(crate) async fn list_models(provider: &Provider) -> Result<Vec<String>, AiError> {
    let response = provider.send(Method::GET, "/models", None, false).await?;
    let body: Value = response.json().await.map_err(|_| provider_error())?;
    Ok(body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["id"].as_str().map(str::to_owned))
        .collect())
}

pub(crate) fn chat(
    provider: &Provider,
    request: ChatRequest,
    override_effort: Option<String>,
) -> BoxStream<'_, Result<ChatEvent, AiError>> {
    Box::pin(try_stream! {
        let mut turns = Vec::new();
        if !request.system.is_empty() { turns.push(json!({"role":"system","content":request.system})); }
        turns.extend(messages(&request.messages));
        let mut body = json!({"model":request.model,"stream":true,"stream_options":{"include_usage":true},"max_tokens":request.max_tokens,"messages":turns});
        let model = request.model.to_ascii_lowercase();
        let takes_effort = model.split('/').any(|part| part.starts_with("gpt-5") || (part.starts_with('o') && part.as_bytes().get(1).is_some_and(u8::is_ascii_digit)));
        if let Some(value) = override_effort.as_deref().or_else(|| request.effort.filter(|_| takes_effort).map(effort)) {
            body["reasoning_effort"] = json!(value);
        }
        if !request.tools.is_empty() {
            body["tools"] = Value::Array(request.tools.iter().map(|tool| json!({"type":"function","function":tool})).collect());
        }
        let response = provider.send(Method::POST, "/chat/completions", Some(&body), false).await?;
        let mut events = server_events(response);
        let mut calls = BTreeMap::<usize, PendingCall>::new();
        let mut reason = None;
        while let Some(event) = events.next().await {
            let event = event?;
            if event == "[DONE]" { break; }
            let Ok(chunk) = serde_json::from_str::<Value>(&event) else { continue; };
            if chunk.get("error").is_some_and(|error| !error.is_null()) { Err(provider_error())?; }
            let choice = &chunk["choices"][0];
            let delta = &choice["delta"];
            if let Some(text) = delta["reasoning_content"].as_str().or_else(|| delta["reasoning"].as_str()).filter(|s| !s.is_empty()) {
                yield ChatEvent::Reasoning(text.to_owned());
            }
            if let Some(text) = delta["content"].as_str().filter(|s| !s.is_empty()) { yield ChatEvent::Text(text.to_owned()); }
            for part in delta["tool_calls"].as_array().into_iter().flatten() {
                let index = part["index"].as_u64().and_then(|value| usize::try_from(value).ok()).unwrap_or(calls.len());
                let call = calls.entry(index).or_default();
                if call.id.is_empty() { call.id = part["id"].as_str().unwrap_or("").to_owned(); }
                if call.name.is_empty() { call.name = part["function"]["name"].as_str().unwrap_or("").to_owned(); }
                if let Some(text) = part["function"]["arguments"].as_str().filter(|s| !s.is_empty()) {
                    call.args.push_str(text);
                    if !call.name.is_empty() { yield ChatEvent::ToolDelta { index, name: call.name.clone(), text: text.to_owned() }; }
                }
            }
            if let Some(value) = choice["finish_reason"].as_str() { reason = Some(value.to_owned()); }
            if chunk["usage"].is_object() {
                yield ChatEvent::Usage { input_tokens: chunk["usage"]["prompt_tokens"].as_u64().unwrap_or(0), output_tokens: chunk["usage"]["completion_tokens"].as_u64().unwrap_or(0) };
            }
        }
        for (index, call) in calls {
            if call.name.is_empty() { continue; }
            let id = if call.id.is_empty() { format!("call_{index}") } else { call.id };
            let input = if call.args.is_empty() { json!({}) } else { serde_json::from_str(&call.args).unwrap_or(Value::Null) };
            yield ChatEvent::Tool(ToolUse { id, name: call.name, input });
        }
        yield ChatEvent::Stop(reason);
    })
}

#[derive(Default)]
struct PendingCall {
    id: String,
    name: String,
    args: String,
}
