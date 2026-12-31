//! Gemini's side: signed answers in a few words, and what the real one refuses of a request (claude1-neutral-tests.md, GM).

use serde_json::{Value, json};

use crate::gm::{self, C, Reply};

/// What Google documents as the signature of a call Gemini didn't make.
pub const PLACEHOLDER: &str = "skip_thought_signature_validator";

/// A turn with these calls, of which Gemini signs the first.
pub fn calls(seal: &str, list: &[C]) -> Reply {
    let part = |(at, C(name, args)): (usize, &C)| {
        let mut part = json!({ "functionCall": { "name": name, "args": args } });
        if at == 0 {
            part["thoughtSignature"] = json!(seal);
        }
        part
    };
    let parts: Vec<Value> = list.iter().enumerate().map(part).collect();
    gm::turn(&parts, "STOP")
}

/// A per-minute 429 that names this wait.
pub fn waits(seconds: u32) -> Reply {
    let quota = json!({
        "@type": "type.googleapis.com/google.rpc.QuotaFailure",
        "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }],
    });
    let retry = json!({
        "@type": "type.googleapis.com/google.rpc.RetryInfo",
        "retryDelay": format!("{seconds}s"),
    });
    gm::api_error(429, "RESOURCE_EXHAUSTED", &json!([quota, retry]))
}

fn list<'a>(from: &'a Value, field: &str) -> &'a [Value] {
    from[field].as_array().map_or(&[], Vec::as_slice)
}

/// The parts of one kind in a content.
fn of<'a>(content: &'a Value, kind: &str) -> Vec<&'a Value> {
    let parts = list(content, "parts").iter();
    parts.filter(|part| part.get(kind).is_some()).collect()
}

/// The signature of each call of a request, in order.
pub fn signatures(body: &Value) -> Vec<Option<String>> {
    let contents = list(body, "contents").iter();
    let calls = contents.flat_map(|content| of(content, "functionCall"));
    calls
        .map(|part| part["thoughtSignature"].as_str().map(str::to_owned))
        .collect()
}

/// Each call has its result in the very next content, in order and with its name.
fn pairs(contents: &[Value], at: usize) -> bool {
    let calls = of(&contents[at], "functionCall");
    let next = contents.get(at + 1);
    let results = next.map_or_else(Vec::new, |next| of(next, "functionResponse"));
    calls.len() == results.len()
        && calls.iter().zip(results).all(|(call, result)| {
            let (call, result) = (&call["functionCall"], &result["functionResponse"]);
            let has_id = call["id"].is_null() || call["id"] == result["id"];
            call["name"] == result["name"] && has_id
        })
}

/// Why Gemini refuses this request; `None` when it takes it.
pub fn refusal(body: &Value) -> Option<String> {
    let contents = list(body, "contents");
    let is_user = |at: usize| contents[at]["role"] == "user";
    let has_text = |at: &usize| is_user(*at) && !of(&contents[*at], "text").is_empty();
    let turn = (0..contents.len()).rev().find(has_text);
    if contents.is_empty() || !is_user(contents.len() - 1) {
        return Some("the last content isn't the user's".to_owned());
    }
    for (at, content) in contents.iter().enumerate() {
        if list(content, "parts").is_empty() {
            return Some(format!("contents[{at}] has no parts"));
        }
        let calls = of(content, "functionCall");
        let results = of(content, "functionResponse");
        let is_answer = at > 0 && !of(&contents[at - 1], "functionCall").is_empty();
        if is_user(at) {
            if !calls.is_empty() || (!results.is_empty() && !is_answer) {
                return Some(format!("contents[{at}] answers no call"));
            }
            continue;
        }
        if !results.is_empty() {
            return Some(format!("contents[{at}] is the model's and holds a result"));
        }
        let Some(first) = calls.first() else {
            continue;
        };
        if at == 0 || !is_user(at - 1) || !pairs(contents, at) {
            return Some(format!("contents[{at}] has calls without their results"));
        }
        let signature = first["thoughtSignature"].as_str().unwrap_or_default();
        let is_known = signature == PLACEHOLDER || signature.starts_with("GMSIG-");
        if turn.is_some_and(|turn| at > turn) && !is_known {
            return Some(format!("contents[{at}] is missing a thought_signature"));
        }
    }
    None
}
