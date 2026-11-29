//! The context builder, history and prompt at the unit level (P1.4 C1 to
//! C5, G2, H9 to H12, K2): T-P1.4-78, 80, 81, 122 to 125, 128, 149.

use serde_json::{Map, Value, json};
use svapna_agent::context::{Slots, check_budgets, estimate_history, system_instruction};
use svapna_agent::history::{ChatHistory, HARNESS_NOTE_PREFIX};
use svapna_agent::prompt::{SYSTEM_PROMPT_SOURCE, parse_system_prompt, system_prompt};
use svapna_agent::run::canonical_json;
use svapna_provider::{CallRequest, Message, Part, Role};
use svapna_store::ContextBudgets;

fn rec(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn request(messages: Vec<Message>) -> CallRequest {
    CallRequest {
        model: "gemini-4-hydrogen".to_owned(),
        system: String::new(),
        messages,
        tools: vec![],
    }
}

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: text.to_owned(),
            provider: None,
        }],
    }
}

/// T-P1.4-122, 149 and 134's version: the version line is parsed and never
/// sent; the text is the rest, trailing whitespace trimmed (H12); no slot
/// labels when the slots are empty.
#[test]
fn t122_t149_system_prompt() {
    let first = SYSTEM_PROMPT_SOURCE.lines().next().unwrap_or_default();
    let n: u32 = first
        .strip_prefix("version: ")
        .and_then(|v| v.parse().ok())
        .expect("first line is `version: <n>`");
    assert!(n >= 1);
    assert!(!SYSTEM_PROMPT_SOURCE.contains('\r'), "system.md is LF");
    let p = system_prompt().expect("prompt");
    assert_eq!(p.version, n);
    let rest = SYSTEM_PROMPT_SOURCE
        .split_once('\n')
        .map_or_default(|(_, r)| r);
    let sent = system_instruction(p.text, &Slots::default());
    assert_eq!(sent, rest.trim_end());
    assert!(!sent.contains("version:"));
    assert!(
        !sent.contains("## Root profile")
            && !sent.contains("## Pending list")
            && !sent.contains("## Project config")
    );
    assert!(parse_system_prompt("no version\ntext").is_err());
    assert_eq!(
        parse_system_prompt("version: 7\r\nhi").expect("v").version,
        7
    );
}

/// T-P1.4-123: slots follow the prompt as labelled sections, in C1's order,
/// each left out when empty.
#[test]
fn t123_slot_order() {
    let slots = Slots {
        root_profile: "R".to_owned(),
        pending_list: String::new(),
        project_config: "C".to_owned(),
    };
    let s = system_instruction("P\n", &slots);
    assert_eq!(s, "P\n\n## Root profile\n\nR\n\n## Project config\n\nC");
}

/// T-P1.4-78 (H9): the history estimate is over the serialised `contents`,
/// and the budget boundary is exact.
#[test]
fn t78_budget_boundary() {
    let req = request(vec![user("hello there, this is a message")]);
    let body = svapna_provider::gemini::request::request_body(&req);
    let bytes = serde_json::to_vec(&body["contents"])
        .expect("contents")
        .len();
    let tokens = u64::try_from(bytes.div_ceil(3)).expect("u64");
    assert_eq!(estimate_history(&req), tokens);
    let mut budgets = ContextBudgets {
        history: tokens,
        ..ContextBudgets::default()
    };
    assert!(check_budgets("p", &Slots::default(), &req, &budgets, None).is_ok());
    budgets.history = tokens - 1;
    assert!(check_budgets("p", &Slots::default(), &req, &budgets, None).is_err());
}

/// T-P1.4-80 (C4, G9, H9): a known context size caps the history at size
/// minus the other parts' actual sizes and 8,000; unknown means no cap.
#[test]
fn t80_context_size_cap() {
    let req = request(vec![user(&"x".repeat(3000))]);
    let history = estimate_history(&req);
    let prompt = "p".repeat(300);
    let budgets = ContextBudgets::default();
    let others = 100;
    let exact = history + others + 8_000;
    assert!(check_budgets(&prompt, &Slots::default(), &req, &budgets, Some(exact)).is_ok());
    assert!(check_budgets(&prompt, &Slots::default(), &req, &budgets, Some(exact - 1)).is_err());
    assert!(check_budgets(&prompt, &Slots::default(), &req, &budgets, None).is_ok());
}

/// T-P1.4-81 (H10): a system prompt or slot over its own budget stops.
#[test]
fn t81_part_over_budget() {
    let req = request(vec![user("hi")]);
    let budgets = ContextBudgets {
        system: 10,
        ..ContextBudgets::default()
    };
    assert!(check_budgets(&"p".repeat(31), &Slots::default(), &req, &budgets, None).is_err());
    assert!(check_budgets(&"p".repeat(30), &Slots::default(), &req, &budgets, None).is_ok());
    let budgets = ContextBudgets {
        root_profile: 1,
        ..ContextBudgets::default()
    };
    let slots = Slots {
        root_profile: "abcd".to_owned(),
        ..Slots::default()
    };
    assert!(check_budgets("p", &slots, &req, &budgets, None).is_err());
}

/// T-P1.4-124 (C3, H11), 125 (G2) and 33 (H1): spans joined with no
/// separator; model parts with their provider values; an empty model
/// message left out; a re-ask as a prefixed user note.
#[test]
fn t124_t125_history() {
    let records = [
        json!({ "type": "userMessage", "messageId": "u1", "spans": [{ "text": "a", "origin": "typed" }, { "text": "b", "origin": "pasted" }], "author": "user" }),
        json!({ "type": "taskState", "taskId": "t1", "state": "running" }),
        json!({ "type": "messageStarted", "messageId": "m1", "role": "model" }),
        json!({ "type": "textDelta", "messageId": "m1", "partIndex": 0, "text": "Lo" }),
        json!({ "type": "partEnd", "messageId": "m1", "partIndex": 0, "text": "Look", "provider": { "thoughtSignature": "S0" } }),
        json!({ "type": "toolCall", "messageId": "m1", "partIndex": 1, "callId": "call_1", "name": "list", "args": {}, "provider": { "functionCall": { "id": "G1" } } }),
        json!({ "type": "messageEnded", "messageId": "m1", "finishReason": "STOP" }),
        json!({ "type": "toolResult", "callId": "call_1", "name": "list", "outcome": "ok", "display": "d", "modelCopy": { "type": "ok", "output": "x" } }),
        json!({ "type": "messageStarted", "messageId": "m2", "role": "model" }),
        json!({ "type": "messageEnded", "messageId": "m2", "finishReason": "STOP" }),
        json!({ "type": "layer1Reask", "attempt": 1, "error": "bad call" }),
        json!({ "type": "taskState", "taskId": "t1", "state": "waiting" }),
    ];
    let records: Vec<Map<String, Value>> = records.iter().map(rec).collect();
    let h = ChatHistory::from_records(&records);
    let m = h.messages();
    assert_eq!(m.len(), 4, "{m:?}");
    assert_eq!(m[0], user("ab"));
    assert_eq!(m[1].role, Role::Model);
    assert_eq!(m[1].parts.len(), 2);
    assert!(
        matches!(&m[1].parts[0], Part::Text { text, provider: Some(p) } if text == "Look" && p["thoughtSignature"] == "S0")
    );
    assert!(
        matches!(&m[1].parts[1], Part::ToolCall { call_id, provider: Some(_), .. } if call_id == "call_1")
    );
    assert_eq!(m[2].role, Role::Tool);
    let Part::Text { text, .. } = &m[3].parts[0] else {
        panic!("{:?}", m[3]);
    };
    assert_eq!(m[3].role, Role::User);
    assert_eq!(text, &format!("{HARNESS_NOTE_PREFIX} bad call"));
    assert_eq!(
        HARNESS_NOTE_PREFIX,
        "[svapna harness note, not from the user]"
    );
    assert_eq!(h.last_task().map(|t| t.task_id.as_str()), Some("t1"));
}

/// T-P1.4-128 (K2): arguments compare as canonical JSON.
#[test]
fn t128_canonical_json() {
    let a = json!({ "path": "m.txt", "limit": 5, "x": { "b": 1, "a": [2, { "d": 1, "c": 0 }] } });
    let b: Value = serde_json::from_str(
        r#"{ "x" : { "a":[2,{"c":0,"d":1}], "b":1 }, "limit":5 , "path":"m.txt" }"#,
    )
    .expect("json");
    assert_eq!(canonical_json(&a), canonical_json(&b));
    assert_ne!(
        canonical_json(&json!({ "path": "a" })),
        canonical_json(&json!({ "path": "b" }))
    );
}
