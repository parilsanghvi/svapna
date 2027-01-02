//! Building Gemini requests (G2, G3, G5, I3, V19, V27); each part's own `provider` value goes back as received, another provider's never (Claude C1 N7).

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::types::{
    CacheUse, CallRequest, Message, Part, Role, Tier, ToolDeclaration, ToolOutcome,
};

/// The API version path prefix.
const API_PREFIX: &str = "/v1/models/";

/// The streaming path for a (validated) model name (G1).
#[must_use]
pub fn stream_path(model: &str) -> String {
    format!("{API_PREFIX}{model}:streamGenerateContent?alt=sse")
}

/// The `countTokens` path for a (validated) model name (E3).
#[must_use]
pub fn count_tokens_path(model: &str) -> String {
    format!("{API_PREFIX}{model}:countTokens")
}

/// The Decisions API path (A2 G1), pinned to v1beta.
pub const DECISIONS_PATH: &str = "/v1beta/decisions";

/// The `generateContent` body with `store: false` (GS1); `systemInstruction` and `tools` only when not empty (V27), `toolConfig` only for a call with no tool calls (O3 E5), `generationConfig` only with a level, an output limit or an answer's schema (TH1, D6 B3, D4 CA1), `serviceTier` only for flex (D6 C3), `cacheControl` unless the conversation goes on (GV CW1).
#[must_use]
pub fn request_body(request: &CallRequest) -> Value {
    let mut body = Map::new();
    body.insert(
        "contents".to_owned(),
        Value::Array(contents(&request.messages, request.options.signed_from)),
    );
    if !request.system.is_empty() {
        body.insert(
            "systemInstruction".to_owned(),
            json!({ "parts": [{ "text": request.system }] }),
        );
    }
    if !request.tools.is_empty() {
        body.insert("tools".to_owned(), tools(&request.tools));
    }
    if request.no_tool_calls {
        body.insert(
            "toolConfig".to_owned(),
            json!({ "functionCallingConfig": { "mode": "NONE" } }),
        );
    }
    let mut config = Map::new();
    if let Some(level) = &request.thinking_level {
        config.insert(
            "thinkingConfig".to_owned(),
            json!({ "thinkingLevel": level }),
        );
    }
    if let Some(max) = request.options.max_output_tokens {
        config.insert("maxOutputTokens".to_owned(), json!(max));
    }
    let schema = request.options.answer_schema;
    if let Some(schema) = schema.and_then(|schema| serde_json::from_str::<Value>(schema).ok()) {
        config.insert("responseMimeType".to_owned(), json!("application/json"));
        config.insert("responseJsonSchema".to_owned(), schema);
    }
    if !config.is_empty() {
        body.insert("generationConfig".to_owned(), Value::Object(config));
    }
    if request.options.tier == Tier::Flex {
        body.insert("serviceTier".to_owned(), json!(Tier::Flex.as_str()));
    }
    if !matches!(request.options.cache, CacheUse::Conversation { .. }) {
        body.insert("cacheControl".to_owned(), json!({ "mode": "OFF" }));
    }
    body.insert("store".to_owned(), Value::Bool(false));
    Value::Object(body)
}

/// The `countTokens` body, wrapped with its model so instruction and tools count too (E3); never `generationConfig` (TH1), `serviceTier`, `cacheControl` or `store` (GS2).
#[must_use]
pub fn count_tokens_body(model: &str, body: &Value) -> Value {
    let mut inner = body.as_object().cloned().unwrap_or_default();
    inner.remove("generationConfig");
    inner.remove("serviceTier");
    inner.remove("cacheControl");
    inner.remove("store");
    inner.insert("model".to_owned(), Value::String(format!("models/{model}")));
    json!({ "generateContentRequest": Value::Object(inner) })
}

/// A tool result's `functionResponse` as the request sends it, given its call's Gemini id; `None` for any other part.
#[must_use]
pub fn function_response(result: &Part, gemini_id: Option<&Value>) -> Option<Value> {
    let Part::ToolResult { call_id, .. } = result else {
        return None;
    };
    let mut ids = HashMap::new();
    if let Some(id) = gemini_id {
        ids.insert(call_id.as_str(), id.clone());
    }
    match part(result, &ids)? {
        Value::Object(mut obj) => obj.remove("functionResponse"),
        _ => None,
    }
}

fn tools(tools: &[ToolDeclaration]) -> Value {
    let declarations: Vec<Value> = tools
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "parametersJsonSchema": t.parameters,
            })
        })
        .collect();
    json!([{ "functionDeclarations": declarations }])
}

/// What Google documents as the signature of a call Gemini didn't make (Claude C4 H4).
const NO_SIGNATURE: &str = "skip_thought_signature_validator";

/// Gives the first call of a step the placeholder, if another provider made it.
fn sign_foreign(message: &Message, parts: &mut [Value]) {
    let first = message.parts.iter().find_map(|part| match part {
        Part::ToolCall { provider, .. } => Some(is_foreign(provider.as_ref())),
        _ => None,
    });
    let call = parts
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .find(|part| part.contains_key("functionCall"));
    if let (Some(true), Some(call)) = (first, call) {
        call.insert("thoughtSignature".to_owned(), json!(NO_SIGNATURE));
    }
}

/// Gemini contents; consecutive `tool` messages merge into one `user` content (G3, V19).
pub(crate) fn contents(messages: &[Message], signed_from: Option<usize>) -> Vec<Value> {
    let gemini_ids = call_ids(messages);
    let mut out: Vec<Value> = Vec::new();
    let mut last_was_tool = false;
    for (at, message) in messages.iter().enumerate() {
        let parts = message.parts.iter().filter_map(|p| part(p, &gemini_ids));
        let mut parts: Vec<Value> = parts.collect();
        if signed_from.is_some_and(|from| at >= from) {
            sign_foreign(message, &mut parts);
        }
        if parts.is_empty() {
            continue;
        }
        let is_tool = message.role == Role::Tool;
        if is_tool
            && last_was_tool
            && let Some(Value::Array(existing)) = out
                .last_mut()
                .and_then(|c| c.as_object_mut())
                .and_then(|c| c.get_mut("parts"))
        {
            existing.extend(parts);
            continue;
        }
        let role = match message.role {
            Role::User | Role::Tool => "user",
            Role::Model => "model",
        };
        out.push(json!({ "role": role, "parts": parts }));
        last_was_tool = is_tool;
    }
    out
}

/// The `provider` value's key for what Claude made (Claude C1 N6).
const CLAUDE: &str = "claude";

fn is_foreign(provider: Option<&Value>) -> bool {
    provider.is_some_and(|value| value.get(CLAUDE).is_some())
}

/// svapna call id to the id Gemini gets: its own, from the tool calls' `provider` values (I3), or svapna's for a call another provider made (Claude C1 N8).
pub(crate) fn call_ids(messages: &[Message]) -> HashMap<&str, Value> {
    let mut ids = HashMap::new();
    for part in messages.iter().flat_map(|m| &m.parts) {
        let Part::ToolCall {
            call_id,
            provider: Some(provider),
            ..
        } = part
        else {
            continue;
        };
        if is_foreign(Some(provider)) {
            ids.insert(call_id.as_str(), Value::String(call_id.clone()));
        } else if let Some(id) = provider.get("functionCall").and_then(|fc| fc.get("id")) {
            ids.insert(call_id.as_str(), id.clone());
        }
    }
    ids
}

fn provider_object(provider: Option<&Value>) -> Map<String, Value> {
    provider
        .filter(|value| !is_foreign(Some(value)))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The part as Gemini gets it; `None` for one that held nothing but another provider's data.
fn part(part: &Part, gemini_ids: &HashMap<&str, Value>) -> Option<Value> {
    Some(match part {
        Part::Text { text, provider } if text.is_empty() && is_foreign(provider.as_ref()) => {
            return None;
        }
        Part::Text { text, provider } => {
            let mut obj = provider_object(provider.as_ref());
            obj.insert("text".to_owned(), Value::String(text.clone()));
            Value::Object(obj)
        }
        Part::ToolCall {
            call_id,
            name,
            args,
            provider,
        } => {
            let mut obj = provider_object(provider.as_ref());
            let mut call = match obj.remove("functionCall") {
                Some(Value::Object(fc)) => fc,
                _ => Map::new(),
            };
            if is_foreign(provider.as_ref()) {
                call.insert("id".to_owned(), Value::String(call_id.clone()));
            }
            call.insert("name".to_owned(), Value::String(name.clone()));
            call.insert("args".to_owned(), Value::Object(args.clone()));
            obj.insert("functionCall".to_owned(), Value::Object(call));
            Value::Object(obj)
        }
        Part::ToolResult {
            call_id,
            name,
            outcome,
            provider,
        } => {
            let mut obj = provider_object(provider.as_ref());
            let mut response = match obj.remove("functionResponse") {
                Some(Value::Object(fr)) => fr,
                _ => Map::new(),
            };
            response.insert("name".to_owned(), Value::String(name.clone()));
            if let Some(id) = gemini_ids.get(call_id.as_str()) {
                response.entry("id").or_insert_with(|| id.clone());
            }
            let result = match outcome {
                ToolOutcome::Ok { output } => json!({ "output": output }),
                ToolOutcome::Error { message } => json!({ "error": message }),
            };
            response.insert("response".to_owned(), result);
            obj.insert("functionResponse".to_owned(), Value::Object(response));
            Value::Object(obj)
        }
        Part::Picture {
            media_type, data, ..
        } => json!({
            "inlineData": { "mimeType": media_type.name(), "data": data.as_str() },
        }),
    })
}
