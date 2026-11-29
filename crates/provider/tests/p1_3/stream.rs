//! Stream assembly: P1.3-A1, A2, A3 and I2 to I5, G5, N4, V10, V11, V19,
//! V20 (T-P1.3-01, 03 to 07, 09 to 14, 101, 113, 114).

use serde_json::{Value, json};
use svapna_provider::{Event, Message, Part, ProviderError, Role, ToolOutcome};

use super::support::{
    H, body_json, chunk, data_values, fixture, last, model_message, request, respond, sse,
    sse_variant, text_of, tool_calls, usage_event, user,
};

/// The texts of a fixture's chunks, joined (read independently).
fn fixture_text(name: &str) -> String {
    data_values(&fixture(name))
        .iter()
        .flat_map(|v| {
            v["candidates"][0]["content"]["parts"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|p| p.get("thought").is_none())
        .filter_map(|p| p["text"].as_str().map(str::to_owned))
        .collect()
}

/// T-P1.3-01: a plain text answer streams in order (A1, I4, I5, I7).
#[tokio::test(start_paused = true)]
async fn t01_text_answer() {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let (events, handle) = h.run_simple().await;
    assert_eq!(text_of(&events), fixture_text("synthetic-text-answer"));
    let deltas: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::TextDelta { .. }))
        .collect();
    assert_eq!(deltas.len(), 3, "{events:?}");
    assert!(
        deltas
            .iter()
            .all(|e| matches!(e, Event::TextDelta { part_index: 0, .. }))
    );
    assert!(events.contains(&Event::PartEnd {
        part_index: 0,
        provider: None
    }));
    let usage = usage_event(&events).expect("usage");
    assert_eq!(usage.input_tokens, Some(12));
    assert_eq!(usage.output_tokens, Some(12)); // candidates 5 + thoughts 7
    assert_eq!(usage.total_tokens, Some(24));
    assert_eq!(usage.attempts, 1);
    assert!(usage.complete);
    assert_eq!(
        usage.model_version.as_deref(),
        Some("gemini-4-hydrogen-001")
    );
    assert_eq!(
        last(&events),
        &Event::Finished {
            reason: "STOP".to_owned()
        }
    );
    assert_eq!(h.requests().len(), 1);
    assert_eq!(handle, usage, "usage handle differs from the usage event");
}

/// T-P1.3-03: one tool call arrives whole (A2, I3, I4, N4).
#[tokio::test(start_paused = true)]
async fn t03_one_tool_call() {
    let h = H::new(vec![respond("synthetic-tool-call-one")]);
    let (events, _) = h.run_simple().await;
    let calls = tool_calls(&events);
    assert_eq!(calls.len(), 1, "{events:?}");
    let (call_id, name, args, provider) = &calls[0];
    let raw = &data_values(&fixture("synthetic-tool-call-one"))[0]["candidates"][0]["content"]["parts"]
        [0]["functionCall"];
    assert_eq!(name, raw["name"].as_str().expect("name"));
    assert_eq!(args, &raw["args"]);
    assert_ne!(call_id.as_str(), "gfc-one");
    assert_eq!(
        provider.as_ref().expect("provider")["functionCall"]["id"],
        json!("gfc-one")
    );
    assert_eq!(text_of(&events), "", "args leaked into text");
    assert_eq!(
        last(&events),
        &Event::Finished {
            reason: "STOP".to_owned()
        }
    );
}

/// T-P1.3-04: two tool calls in one turn, in part order (A2, I2, I3).
#[tokio::test(start_paused = true)]
async fn t04_two_tool_calls() {
    let h = H::new(vec![respond("synthetic-tool-call-two")]);
    let (events, _) = h.run_simple().await;
    let calls = tool_calls(&events);
    assert_eq!(calls.len(), 2, "{events:?}");
    assert_eq!(calls[0].2, json!({ "path": "a.txt" }));
    assert_eq!(calls[1].2, json!({ "path": "b.txt" }));
    assert_ne!(calls[0].0, calls[1].0);
    let indexes: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            Event::ToolCall { part_index, .. } => Some(*part_index),
            _ => None,
        })
        .collect();
    // Part 0 is the text before the calls.
    assert_eq!(indexes, vec![1, 2]);
}

fn is_call_id(id: &str) -> bool {
    id.strip_prefix("call_")
        .and_then(|u| uuid::Uuid::parse_str(u).ok())
        .is_some_and(|u| u.get_version_num() == 7)
}

/// T-P1.3-05: call ids are `call_` + a version 7 UUID, unique across turns and
/// despite duplicate Gemini ids (I3, V19).
#[tokio::test(start_paused = true)]
async fn t05_call_ids_unique() {
    let dup = sse_variant("synthetic-tool-call-two", |values| {
        for p in values[1]["candidates"][0]["content"]["parts"]
            .as_array_mut()
            .expect("parts")
        {
            p["functionCall"]["id"] = json!("dup");
        }
    });
    let no_ids = sse_variant("synthetic-tool-call-two", |values| {
        for p in values[1]["candidates"][0]["content"]["parts"]
            .as_array_mut()
            .expect("parts")
        {
            p["functionCall"]
                .as_object_mut()
                .expect("call")
                .remove("id");
        }
    });
    let h = H::new(vec![
        respond("synthetic-tool-call-two"),
        respond("synthetic-tool-call-two"),
        dup,
        no_ids,
    ]);
    let mut ids = Vec::new();
    let (first, _) = h.run_simple().await;
    let mut convo = vec![user("go"), model_message(&first)];
    convo.push(results_for(&first));
    let (second, _) = h.run(request(convo)).await;
    let (third, _) = h.run_simple().await;
    let (fourth, _) = h.run_simple().await;
    for events in [&first, &second, &third, &fourth] {
        for (id, ..) in tool_calls(events) {
            assert!(is_call_id(&id), "not call_ + UUIDv7: {id}");
            ids.push(id);
        }
    }
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "duplicate call ids: {ids:?}");
    for (_, _, _, p) in tool_calls(&third) {
        assert_eq!(p.expect("provider")["functionCall"]["id"], json!("dup"));
    }
    for (_, _, _, p) in tool_calls(&fourth) {
        let p = p.unwrap_or(Value::Null);
        assert!(p.get("functionCall").is_none(), "invented a Gemini id: {p}");
    }
}

/// A tool message answering every call in `events` with `ok`.
pub fn results_for(events: &[Event]) -> Message {
    Message {
        role: Role::Tool,
        parts: tool_calls(events)
            .into_iter()
            .map(|(call_id, name, ..)| Part::ToolResult {
                call_id,
                name,
                outcome: ToolOutcome::Ok {
                    output: json!("done"),
                },
                provider: None,
            })
            .collect(),
    }
}

/// T-P1.3-06: text, then a tool call, then text (I5).
#[tokio::test(start_paused = true)]
async fn t06_text_call_text() {
    let h = H::new(vec![sse(&[
        chunk(&json!([{ "text": "a" }]), None, None),
        chunk(&json!([{ "text": "b" }]), None, None),
        chunk(
            &json!([{ "functionCall": { "name": "t", "args": {} } }]),
            None,
            None,
        ),
        chunk(&json!([{ "text": "c" }]), Some("STOP"), None),
    ])]);
    let (events, _) = h.run_simple().await;
    let kinds: Vec<(String, usize)> = events
        .iter()
        .filter_map(|e| match e {
            Event::TextDelta { part_index, .. } => Some(("text".to_owned(), *part_index)),
            Event::PartEnd { part_index, .. } => Some(("end".to_owned(), *part_index)),
            Event::ToolCall { part_index, .. } => Some(("call".to_owned(), *part_index)),
            _ => None,
        })
        .collect();
    let want: Vec<(String, usize)> = [
        ("text", 0),
        ("text", 0),
        ("end", 0),
        ("call", 1),
        ("text", 2),
        ("end", 2),
    ]
    .iter()
    .map(|(k, i)| ((*k).to_owned(), *i))
    .collect();
    assert_eq!(kinds, want);
}

/// T-P1.3-07: odd function-call shapes (V20).
#[tokio::test(start_paused = true)]
async fn t07_odd_function_calls() {
    let call = |fc: Value| sse(&[chunk(&json!([{ "functionCall": fc }]), Some("STOP"), None)]);
    let h = H::new(vec![
        call(json!({ "name": "t" })),
        call(json!({ "name": "t", "args": "x" })),
        call(json!({ "name": "t", "args": [1] })),
        call(json!({ "name": "", "args": {} })),
    ]);
    let (events, _) = h.run_simple().await;
    assert_eq!(tool_calls(&events)[0].2, json!({}), "missing args not {{}}");
    for what in ["string args", "array args", "empty name"] {
        let (events, _) = h.run_simple().await;
        assert!(tool_calls(&events).is_empty(), "{what}: {events:?}");
        assert_eq!(
            last(&events),
            &Event::Error(ProviderError::MalformedToolCall),
            "{what}"
        );
    }
}

/// Runs `name`, then a second call with the model message and ok results,
/// and returns the first events and the second request's model content.
async fn echo(name: &str) -> (Vec<Event>, Value) {
    let h = H::new(vec![respond(name), respond("synthetic-text-answer")]);
    let (events, _) = h.run_simple().await;
    let model = model_message(&events);
    let mut convo = vec![user("go"), model];
    if !tool_calls(&events).is_empty() {
        convo.push(results_for(&events));
    }
    let _ = h.run(request(convo)).await;
    let body = body_json(&h.requests()[1]);
    (events, body["contents"][1].clone())
}

/// The fixture's model parts, in order, as Gemini sent them (thought parts
/// included).
fn gemini_parts(name: &str) -> Vec<Value> {
    data_values(&fixture(name))
        .iter()
        .flat_map(|v| {
            v["candidates"][0]["content"]["parts"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

/// T-P1.3-09: a signature on a function-call part is echoed (A3, G5).
#[tokio::test(start_paused = true)]
async fn t09_function_call_signature_echoed() {
    let (_, content) = echo("synthetic-tool-call-signed").await;
    let sent = &gemini_parts("synthetic-tool-call-signed")[0];
    assert_eq!(content["role"], json!("model"));
    let parts = content["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["thoughtSignature"], sent["thoughtSignature"]);
    assert_eq!(
        parts[0]["functionCall"]["name"],
        sent["functionCall"]["name"]
    );
    assert_eq!(
        parts[0]["functionCall"]["args"],
        sent["functionCall"]["args"]
    );
}

/// T-P1.3-10: a signature on a final empty-text part is its own part and is
/// echoed in Gemini's position (A3, V10).
#[tokio::test(start_paused = true)]
async fn t10_final_empty_part_signature() {
    let (events, content) = echo("synthetic-text-signed-final").await;
    let sig = gemini_parts("synthetic-text-signed-final")[2]["thoughtSignature"].clone();
    assert!(events.contains(&Event::PartEnd {
        part_index: 0,
        provider: None
    }));
    assert!(
        events.contains(&Event::PartEnd {
            part_index: 1,
            provider: Some(json!({ "thoughtSignature": sig.clone() }))
        }),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::TextDelta { part_index: 1, .. }))
    );
    let parts = content["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 2, "{content}");
    assert_eq!(parts[0], json!({ "text": "Done here." }));
    assert_eq!(parts[1], json!({ "text": "", "thoughtSignature": sig }));
}

/// T-P1.3-11: a signature in the middle of text splits the part (I5, N4).
#[tokio::test(start_paused = true)]
async fn t11_mid_text_signature_splits() {
    let h = H::new(vec![
        sse(&[
            chunk(&json!([{ "text": "A" }]), None, None),
            chunk(
                &json!([{ "text": "B", "thoughtSignature": "S" }]),
                None,
                None,
            ),
            chunk(&json!([{ "text": "C" }]), Some("STOP"), None),
        ]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    let model = model_message(&events);
    assert_eq!(
        model.parts,
        vec![
            Part::Text {
                text: "AB".to_owned(),
                provider: Some(json!({ "thoughtSignature": "S" }))
            },
            Part::Text {
                text: "C".to_owned(),
                provider: None
            },
        ]
    );
    let _ = h.run(request(vec![user("go"), model])).await;
    let parts = body_json(&h.requests()[1])["contents"][1]["parts"].clone();
    assert_eq!(
        parts,
        json!([{ "text": "AB", "thoughtSignature": "S" }, { "text": "C" }])
    );
}

/// T-P1.3-12: parallel calls with a signature on the first only (G5, A3).
#[tokio::test(start_paused = true)]
async fn t12_parallel_calls_first_signed() {
    let (_, content) = echo("synthetic-tool-call-two").await;
    let parts = content["parts"].as_array().expect("parts");
    let sent = gemini_parts("synthetic-tool-call-two");
    assert_eq!(parts.len(), 3, "{content}");
    assert_eq!(parts[1]["thoughtSignature"], sent[1]["thoughtSignature"]);
    assert!(
        parts[2].get("thoughtSignature").is_none(),
        "signature copied onto the second call: {content}"
    );
    assert_eq!(parts[1]["functionCall"]["id"], json!("gfc-a"));
    assert_eq!(parts[2]["functionCall"]["id"], json!("gfc-b"));
}

/// T-P1.3-13: a long signature with escapes survives JSON storage (G5).
#[tokio::test(start_paused = true)]
async fn t13_signature_bytes_survive_storage() {
    let sig: String = "ab+/=".repeat(3300);
    let escaped_chunk = format!(
        "data: {{\"candidates\":[{{\"content\":{{\"parts\":[{{\"text\":\"x\",\"thoughtSignature\":\"{}\"}}],\"role\":\"model\"}},\"finishReason\":\"STOP\"}}]}}\r\n\r\n",
        sig.replace('+', "\\u002b")
    );
    let h = H::new(vec![
        super::support::raw(200, &[&escaped_chunk]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    let stored = serde_json::to_string(&model_message(&events)).expect("store");
    let model: Message = serde_json::from_str(&stored).expect("load");
    let _ = h.run(request(vec![user("go"), model])).await;
    let echoed = body_json(&h.requests()[1])["contents"][1]["parts"][0]["thoughtSignature"].clone();
    assert_eq!(echoed, json!(sig));
}

/// T-P1.3-14: unknown provider-only fields end the part and round-trip
/// (I2, I5, V11).
#[tokio::test(start_paused = true)]
async fn t14_unknown_fields_round_trip() {
    let h = H::new(vec![
        sse(&[
            chunk(&json!([{ "text": "A" }]), None, None),
            chunk(
                &json!([{ "text": "B", "futureField": { "a": 1 } }]),
                None,
                None,
            ),
            chunk(&json!([{ "text": "C" }]), None, None),
            chunk(
                &json!([{ "functionCall": { "name": "t", "args": {}, "futureCallField": 2 }, "futureField": { "a": 1 } }]),
                Some("STOP"),
                None,
            ),
        ]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    let model = model_message(&events);
    assert_eq!(model.parts.len(), 3, "{events:?}");
    let _ = h.run(request(vec![user("go"), model.clone()])).await;
    let parts = body_json(&h.requests()[1])["contents"][1]["parts"].clone();
    assert_eq!(
        parts,
        json!([
            { "text": "AB", "futureField": { "a": 1 } },
            { "text": "C" },
            { "functionCall": { "name": "t", "args": {}, "futureCallField": 2 }, "futureField": { "a": 1 } }
        ])
    );
}

/// T-P1.3-101: merging rules (I5, V10, V11).
#[tokio::test(start_paused = true)]
async fn t101_merging_rules() {
    let t = |s: &str| chunk(&json!([{ "text": s }]), None, None);
    let stop = |p: Value| chunk(&p, Some("STOP"), None);
    let h = H::new(vec![
        sse(&[t("a"), t("b"), stop(json!([{ "text": "c" }]))]),
        sse(&[
            t("a"),
            t("b"),
            stop(json!([{ "text": "", "thoughtSignature": "S" }])),
        ]),
    ]);
    let (events, _) = h.run_simple().await;
    assert_eq!(
        model_message(&events).parts,
        vec![Part::Text {
            text: "abc".to_owned(),
            provider: None
        }]
    );
    let (events, _) = h.run_simple().await;
    assert_eq!(
        model_message(&events).parts,
        vec![
            Part::Text {
                text: "ab".to_owned(),
                provider: None
            },
            Part::Text {
                text: String::new(),
                provider: Some(json!({ "thoughtSignature": "S" }))
            },
        ]
    );
}

/// T-P1.3-113: thought parts are never text; a signed thought is an empty
/// part at its position, echoed with `thought: true` (G5, V10, V11).
#[tokio::test(start_paused = true)]
async fn t113_thought_never_text() {
    let (events, content) = echo("synthetic-thought-signed").await;
    let all = serde_json::to_string(&events).expect("events json");
    assert!(
        !all.contains("THOUGHT-CANARY"),
        "thought text emitted: {all}"
    );
    let sig = gemini_parts("synthetic-thought-signed")[1]["thoughtSignature"].clone();
    assert_eq!(
        events[0],
        Event::PartEnd {
            part_index: 0,
            provider: Some(json!({ "thought": true, "thoughtSignature": sig.clone() }))
        }
    );
    assert!(events.contains(&Event::TextDelta {
        part_index: 1,
        text: "Answer.".to_owned()
    }));
    assert!(!content.to_string().contains("THOUGHT-CANARY"));
    assert_eq!(
        content["parts"],
        json!([
            { "text": "", "thought": true, "thoughtSignature": sig },
            { "text": "Answer." }
        ])
    );
}

/// T-P1.3-114: a thought without a signature is dropped (V10).
#[tokio::test(start_paused = true)]
async fn t114_unsigned_thought_dropped() {
    let h = H::new(vec![sse(&[
        chunk(
            &json!([{ "text": "THOUGHT-CANARY-x", "thought": true }]),
            None,
            None,
        ),
        chunk(&json!([{ "text": "Answer." }]), Some("STOP"), None),
    ])]);
    let (events, _) = h.run_simple().await;
    assert!(
        !serde_json::to_string(&events)
            .expect("json")
            .contains("THOUGHT-CANARY")
    );
    assert_eq!(
        model_message(&events).parts,
        vec![Part::Text {
            text: "Answer.".to_owned(),
            provider: None
        }]
    );
}
