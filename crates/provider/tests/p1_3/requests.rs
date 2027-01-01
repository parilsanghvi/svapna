//! Request building (T-P1.3-79 to 83, 99, 109, 110).

use serde_json::{Map, Value, json};
use svapna_provider::{CallRequest, Message, Part, Role, ToolDeclaration, ToolOutcome};

use super::support::{H, MODEL, body_json, respond, user};

fn call(id: &str, name: &str, gemini_id: Option<&str>) -> Part {
    Part::ToolCall {
        call_id: id.to_owned(),
        name: name.to_owned(),
        args: Map::new(),
        provider: gemini_id.map(|g| json!({ "functionCall": { "id": g } })),
    }
}

fn result(id: &str, name: &str, outcome: ToolOutcome) -> Part {
    Part::ToolResult {
        call_id: id.to_owned(),
        name: name.to_owned(),
        outcome,
        provider: None,
    }
}

fn ok(v: Value) -> ToolOutcome {
    ToolOutcome::Ok { output: v }
}

/// The body of the one request a call with these messages sends.
async fn sent(messages: Vec<Message>, system: &str, tools: Vec<ToolDeclaration>) -> Value {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h
        .run(CallRequest {
            model: MODEL.to_owned(),
            system: system.to_owned(),
            messages,
            tools,
            retry: svapna_provider::RetryPolicy::Standard,
            deadline: None,
            thinking_level: None,
            no_tool_calls: false,
            options: svapna_provider::CallOptions::default(),
        })
        .await;
    body_json(&h.requests()[0])
}

fn model(parts: Vec<Part>) -> Message {
    Message {
        role: Role::Model,
        parts,
    }
}

fn tool(parts: Vec<Part>) -> Message {
    Message {
        role: Role::Tool,
        parts,
    }
}

/// T-P1.3-79: two parallel results in one content, in call order, with Gemini's ids (A14, G3).
#[tokio::test(start_paused = true)]
async fn t79_parallel_results() {
    let body = sent(
        vec![
            user("go"),
            model(vec![
                call("call_a", "read", Some("g1")),
                call("call_b", "list", Some("g2")),
            ]),
            tool(vec![
                result("call_a", "read", ok(json!({ "x": 1 }))),
                result(
                    "call_b",
                    "list",
                    ToolOutcome::Error {
                        message: "boom".to_owned(),
                    },
                ),
            ]),
        ],
        "",
        vec![],
    )
    .await;
    let contents = body["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 3);
    assert_eq!(
        contents[2],
        json!({ "role": "user", "parts": [
            { "functionResponse": { "name": "read", "id": "g1", "response": { "output": { "x": 1 } } } },
            { "functionResponse": { "name": "list", "id": "g2", "response": { "error": "boom" } } }
        ] })
    );
}

/// T-O3-29 (O3 E5, N10): a call with no tool calls sends the same bytes but for `toolConfig`, its tools still declared.
#[tokio::test(start_paused = true)]
async fn o3_t29_no_tool_calls() {
    const OFF: &str = r#""toolConfig":{"functionCallingConfig":{"mode":"NONE"}}"#;
    let mut bodies = Vec::new();
    for no_tool_calls in [false, true] {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let _ = h
            .run(CallRequest {
                model: MODEL.to_owned(),
                system: "be brief".to_owned(),
                messages: vec![user("go")],
                tools: vec![ToolDeclaration {
                    name: "read".to_owned(),
                    description: "Reads.".to_owned(),
                    parameters: json!({ "type": "object", "properties": {} }),
                }],
                retry: svapna_provider::RetryPolicy::Standard,
                deadline: None,
                thinking_level: None,
                no_tool_calls,
                options: svapna_provider::CallOptions::default(),
            })
            .await;
        bodies.push(body_json(&h.requests()[0]).to_string());
    }
    assert!(!bodies[0].contains("toolConfig"), "{}", bodies[0]);
    assert_eq!(bodies[1].matches(OFF).count(), 1, "{}", bodies[1]);
    let without = bodies[1]
        .replace(&format!("{OFF},"), "")
        .replace(&format!(",{OFF}"), "");
    assert_eq!(without, bodies[0]);
    assert!(bodies[1].contains(r#""functionDeclarations""#));
}

/// T-P1.3-80: results as given, and consecutive tool messages merged (V19).
#[tokio::test(start_paused = true)]
async fn t80_order_and_merge() {
    let calls = model(vec![call("call_a", "a", None), call("call_b", "b", None)]);
    let body = sent(
        vec![
            user("go"),
            calls.clone(),
            tool(vec![
                result("call_b", "b", ok(json!(2))),
                result("call_a", "a", ok(json!(1))),
            ]),
        ],
        "",
        vec![],
    )
    .await;
    let names: Vec<&str> = body["contents"][2]["parts"]
        .as_array()
        .expect("parts")
        .iter()
        .map(|p| p["functionResponse"]["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, vec!["b", "a"], "the provider reordered results");
    let body = sent(
        vec![
            user("go"),
            calls,
            tool(vec![result("call_a", "a", ok(json!(1)))]),
            tool(vec![result("call_b", "b", ok(json!(2)))]),
        ],
        "",
        vec![],
    )
    .await;
    let contents = body["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 3, "tool messages not merged: {body}");
    assert_eq!(contents[2]["role"], json!("user"));
    assert_eq!(contents[2]["parts"].as_array().expect("parts").len(), 2);
}

/// T-P1.3-81 and 82: no Gemini id means no `id` field; outputs of every JSON kind (G3, I2).
#[tokio::test(start_paused = true)]
async fn t81_t82_outputs() {
    let big = "z".repeat(1 << 20);
    let outputs = [
        json!(null),
        json!(0),
        json!("text"),
        json!([1, 2]),
        json!({ "a": { "b": [true, null] } }),
        json!(big),
    ];
    let mut parts = Vec::new();
    let mut calls = Vec::new();
    for (i, o) in outputs.iter().enumerate() {
        calls.push(call(&format!("call_{i}"), "t", None));
        parts.push(result(&format!("call_{i}"), "t", ok(o.clone())));
    }
    let weird = "quote \" backslash \\ ünïcødé";
    calls.push(call("call_e", "t", None));
    parts.push(result(
        "call_e",
        "t",
        ToolOutcome::Error {
            message: weird.to_owned(),
        },
    ));
    let body = sent(vec![user("go"), model(calls), tool(parts)], "", vec![]).await;
    let sent_parts = body["contents"][2]["parts"].as_array().expect("parts");
    for (i, o) in outputs.iter().enumerate() {
        let fr = &sent_parts[i]["functionResponse"];
        assert!(fr.get("id").is_none(), "an id was invented: {fr}");
        assert_eq!(fr["response"], json!({ "output": o }));
    }
    assert_eq!(
        sent_parts[outputs.len()]["functionResponse"]["response"],
        json!({ "error": weird })
    );
}

/// T-P1.3-83 and 99: roles, part order, system instruction; empty system and tools left out, `store: false` kept (V19, V27, GS1).
#[tokio::test(start_paused = true)]
async fn t83_t99_request_contents() {
    let tools = vec![ToolDeclaration {
        name: "t".to_owned(),
        description: "d".to_owned(),
        parameters: json!({ "type": "object" }),
    }];
    let text = |t: &str| Part::Text {
        text: t.to_owned(),
        provider: None,
    };
    let body = sent(
        vec![
            Message {
                role: Role::User,
                parts: vec![text("u1"), text("u2")],
            },
            model(vec![text("m1"), call("call_x", "t", None), text("m2")]),
            tool(vec![result("call_x", "t", ok(json!(1)))]),
        ],
        "SYSTEM-TEXT",
        tools,
    )
    .await;
    assert_eq!(
        body["systemInstruction"],
        json!({ "parts": [{ "text": "SYSTEM-TEXT" }] })
    );
    let roles: Vec<&str> = body["contents"]
        .as_array()
        .expect("contents")
        .iter()
        .map(|c| c["role"].as_str().expect("role"))
        .collect();
    assert_eq!(roles, vec!["user", "model", "user"]);
    assert_eq!(
        body["contents"][0]["parts"],
        json!([{ "text": "u1" }, { "text": "u2" }])
    );
    let m = &body["contents"][1]["parts"];
    assert_eq!(m[0], json!({ "text": "m1" }));
    assert_eq!(m[1]["functionCall"]["name"], json!("t"));
    assert_eq!(m[2], json!({ "text": "m2" }));
    assert_eq!(body["store"], json!(false), "GS1: {body}");
    let body = sent(vec![user("go")], "", vec![]).await;
    assert!(body.get("systemInstruction").is_none(), "{body}");
    assert!(body.get("tools").is_none(), "{body}");
    assert_eq!(body["store"], json!(false), "GS1: {body}");
}

/// T-P1.3-109 and T-GV-01: method, path on the v1 prefix, and key (G1, GV1).
#[tokio::test(start_paused = true)]
async fn t109_url_and_key() {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run_simple().await;
    let r = &h.requests()[0];
    assert_eq!(r.method, "POST");
    assert_eq!(
        r.path,
        "/v1/models/gemini-helium:streamGenerateContent?alt=sse"
    );
    assert!(r.path.starts_with(super::support::PFX));
    assert_eq!(r.api_key.expose(), h.key);
    assert!(super::support::leak(&r.path, &h.key).is_none());
    assert!(!r.path.contains("key="));
    assert!(super::support::leak(&String::from_utf8_lossy(&r.body), &h.key).is_none());
    let debug = format!("{r:?}");
    assert!(super::support::leak(&debug, &h.key).is_none(), "{debug}");
    assert_eq!(
        svapna_provider::gemini::ENDPOINT.origin,
        "https://generativelanguage.googleapis.com"
    );
    assert_eq!(
        svapna_provider::gemini::ENDPOINT.key_header,
        "x-goog-api-key"
    );
}

/// T-P1.3-110: tool declarations with the schema as given (G2).
#[tokio::test(start_paused = true)]
async fn t110_tool_declarations() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Args", "type": "object",
        "properties": { "path": { "type": "string" }, "mode": { "$ref": "#/$defs/Mode" },
            "limit": { "type": ["integer", "null"], "format": "uint32", "minimum": 0 },
            "either": { "anyOf": [{ "type": "string" }, { "type": "boolean" }] } },
        "required": ["path"],
        "$defs": { "Mode": { "type": "string", "enum": ["read", "write"] } }
    });
    let tools = vec![
        ToolDeclaration {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: schema.clone(),
        },
        ToolDeclaration {
            name: "noop".to_owned(),
            description: String::new(),
            parameters: json!({ "type": "object", "properties": {} }),
        },
    ];
    let body = sent(vec![user("go")], "", tools).await;
    let decls = &body["tools"][0]["functionDeclarations"];
    assert_eq!(body["tools"].as_array().expect("tools").len(), 1);
    assert_eq!(decls[0]["name"], json!("read_file"));
    assert_eq!(decls[0]["description"], json!("Reads a file."));
    assert_eq!(decls[0]["parametersJsonSchema"], schema);
    assert!(decls[0].get("parameters").is_none());
    assert_eq!(decls[1]["name"], json!("noop"));
}
