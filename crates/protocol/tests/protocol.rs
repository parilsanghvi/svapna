//! P1.1 protocol type cases (T-P1.1-43, 73, 75, 76).

use serde_json::{Value, json};
use svapna_protocol::{
    BuildVersion, ChatEvent, ChatEventParams, DeclineStop, ErrorCode, ErrorObject, HelloParams,
    HelloResult, JsonRpcVersion, MessageRole, PROTOCOL_VERSION, ProviderId, ProviderSetKeyParams,
    ProviderUsage, Request, RequestId, Response, Secret, ShutdownParams, ShutdownReason,
    SpanOrigin, StopReason, ToolResultOutcome, UserMessageSpan, method,
};

const MKEY: &str = "MKEY-43-secret-key-marker";
const MTOKEN: &str = "MTOKEN-43-token-marker";
const BUILD: &str = "0123456789abcdef0123456789abcdef01234567";

fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).expect("fixture")).expect("fixture JSON")
}

fn build() -> BuildVersion {
    BuildVersion {
        semver: "0.0.0".to_owned(),
        build_id: BUILD.to_owned(),
    }
}

fn hello_result() -> HelloResult {
    HelloResult {
        protocol_version: 1,
        daemon_version: build(),
        running_tasks: 0,
    }
}

fn request(id: i64, method: &str, params: Value) -> Value {
    serde_json::to_value(Request {
        jsonrpc: JsonRpcVersion::V2,
        id: RequestId::Number(id),
        method: method.to_owned(),
        params: Some(params),
    })
    .expect("serialize request")
}

/// T-P1.1-43: secret types redact in Debug and Display (P1, N2, K27).
#[test]
fn t43_secrets_redact() {
    let key = Secret::new(MKEY.to_owned());
    let set_key = ProviderSetKeyParams {
        provider: ProviderId::Gemini,
        key: key.clone(),
    };
    let hello = HelloParams {
        protocol_version: PROTOCOL_VERSION,
        client_version: build(),
        token: Secret::new(MTOKEN.to_owned()),
    };
    let printed = [
        format!("{key:?}"),
        format!("{key:#?}"),
        format!("{key}"),
        format!("{set_key:?}"),
        format!("{set_key:#?}"),
        format!("{hello:?}"),
        format!("{hello:#?}"),
    ];
    for p in &printed {
        assert!(p.contains("[redacted]"), "not redacted: {p}");
        assert!(
            !p.contains(MKEY) && !p.contains(MTOKEN),
            "secret printed: {p}"
        );
    }
    let wire = serde_json::to_value(&set_key).expect("serialize");
    assert_eq!(wire["key"], json!(MKEY), "the key must cross the wire");
    assert_eq!(
        serde_json::from_value::<ProviderSetKeyParams>(wire).expect("parse"),
        set_key
    );
    let wire = serde_json::to_value(&hello).expect("serialize");
    assert_eq!(wire["token"], json!(MTOKEN));
    assert_eq!(
        serde_json::from_value::<HelloParams>(wire).expect("parse"),
        hello
    );
}

/// T-P1.1-73: error code constants (W4, P1), plus -32010 from P1.2 S37 -32011 from M4 ER1 and -32012 from V2.5 D10a SM1.
#[test]
fn t73_error_codes() {
    let want = [
        (ErrorCode::ParseError, -32700),
        (ErrorCode::InvalidRequest, -32600),
        (ErrorCode::MethodNotFound, -32601),
        (ErrorCode::InvalidParams, -32602),
        (ErrorCode::InternalError, -32603),
        (ErrorCode::HandshakeRequired, -32001),
        (ErrorCode::HandshakeRejected, -32002),
        (ErrorCode::ProtocolMismatch, -32003),
        (ErrorCode::CallerRefused, -32004),
        (ErrorCode::ReplaceRefused, -32005),
        (ErrorCode::StoreDamaged, -32010),
        (ErrorCode::MemoryRefused, -32011),
        (ErrorCode::DreamRefused, -32012),
    ];
    for (c, n) in want {
        assert_eq!(c.code(), n, "{c:?}");
        assert_eq!(ErrorCode::from_code(n), Some(c));
    }
    assert_eq!(ErrorCode::ALL.len(), want.len());
    assert_eq!(method::HELLO, "daemon.hello");
    assert_eq!(method::SHUTDOWN, "daemon.shutdown");
    // P1.5 T4 removed `daemon.stopAllTasks`; P1.5 S1, P1, P4, P5 and R3 added these.
    assert_eq!(method::CHAT_CANCEL, "chat.cancel");
    assert_eq!(method::CHAT_SUBSCRIBE, "chat.subscribe");
    assert_eq!(method::CHAT_UNSUBSCRIBE, "chat.unsubscribe");
    assert_eq!(method::CHAT_RESUME, "chat.resume");
    assert_eq!(method::CHAT_SUBSCRIPTION_ENDED, "chat.subscriptionEnded");
    assert_eq!(method::PROVIDER_SET_KEY, "provider.setKey");
    assert_eq!(method::CHAT_EVENT, "chat.event");
}

/// T-P1.1-75: wire shapes of the shared types (P1, K26, K11).
#[test]
fn t75_wire_shapes() {
    // P1.4 M5 filled the event kinds with fields; K26's tag rules are unchanged.
    let kinds = [
        (
            ChatEvent::MessageStarted {
                message_id: "m1".to_owned(),
                role: MessageRole::Model,
            },
            "messageStarted",
        ),
        (
            ChatEvent::TextDelta {
                message_id: "m1".to_owned(),
                part_index: 0,
                text: "hi".to_owned(),
            },
            "textDelta",
        ),
        (
            ChatEvent::ToolCall {
                message_id: "m1".to_owned(),
                part_index: 1,
                call_id: "call_1".to_owned(),
                name: "list".to_owned(),
                args: serde_json::Map::new(),
                label: None,
            },
            "toolCall",
        ),
        (
            ChatEvent::ToolResult {
                call_id: "call_1".to_owned(),
                name: "list".to_owned(),
                outcome: ToolResultOutcome::Ok,
                display: "list . (0 entries)".to_owned(),
                outside: None,
            },
            "toolResult",
        ),
        (
            ChatEvent::Error {
                kind: StopReason::Transient,
                message: "x".to_owned(),
                auth: None,
                declined: None,
            },
            "error",
        ),
    ];
    for (event, tag) in kinds {
        let params = ChatEventParams {
            chat_id: "c1".to_owned(),
            seq: 1,
            stored_at: None,
            event: event.clone(),
        };
        let v = serde_json::to_value(&params).expect("serialize");
        let mut want = serde_json::to_value(&event).expect("event");
        assert_eq!(want["type"], json!(tag), "{want}");
        want = json!({ "chatId": "c1", "seq": 1, "event": want });
        assert_eq!(v, want);
        assert_eq!(
            serde_json::from_value::<ChatEventParams>(v)
                .expect("parse")
                .event,
            event
        );
    }
    let with_extra = json!({ "chatId": "c1", "seq": 2, "event": { "type": "textDelta", "messageId": "m1", "partIndex": 0, "text": "x", "futureEventField": 1 }, "futureField": 1 });
    assert!(
        serde_json::from_value::<ChatEventParams>(with_extra).is_ok(),
        "unknown field not ignored"
    );

    let span = UserMessageSpan {
        text: "hi".to_owned(),
        origin: SpanOrigin::Pasted,
    };
    assert_eq!(
        serde_json::to_value(&span).expect("span"),
        json!({ "text": "hi", "origin": "pasted" })
    );
    assert_eq!(
        serde_json::to_value(SpanOrigin::Typed).expect("origin"),
        json!("typed")
    );
    assert!(serde_json::from_value::<SpanOrigin>(json!("auto")).is_err());

    assert_eq!(
        serde_json::from_value::<ShutdownReason>(json!("userQuit")).expect("r"),
        ShutdownReason::UserQuit
    );
    assert_eq!(
        serde_json::from_value::<ShutdownReason>(json!("replace")).expect("r"),
        ShutdownReason::Replace
    );
    assert!(serde_json::from_value::<ShutdownReason>(json!("UserQuit")).is_err());
    assert_eq!(
        serde_json::to_value(build()).expect("v"),
        json!({ "semver": "0.0.0", "buildId": BUILD })
    );
}

fn assert_error_matches(got: &Value, want: &Value) {
    assert_eq!(got["jsonrpc"], want["jsonrpc"]);
    assert_eq!(got["id"], want["id"]);
    assert_eq!(got["error"]["code"], want["error"]["code"]);
    assert!(got["error"]["message"].is_string());
    assert_eq!(got["error"].get("data"), want["error"].get("data"));
    let mut keys: Vec<&String> = got["error"].as_object().expect("error").keys().collect();
    keys.sort();
    let mut want_keys: Vec<&String> = want["error"].as_object().expect("error").keys().collect();
    want_keys.sort();
    assert_eq!(keys, want_keys, "error object members");
}

/// T-P1.1-76: golden fixtures freeze the hello and shutdown shapes, so keep `protocolVersion: 1` (H1).
#[test]
fn t76_golden_fixtures() {
    let token = "00ff".repeat(16);
    let hello = HelloParams {
        protocol_version: 1,
        client_version: build(),
        token: Secret::new(token),
    };
    let params = serde_json::to_value(&hello).expect("hello");
    assert_eq!(
        request(1, method::HELLO, params),
        fixture("hello_request.json")
    );
    let parsed: HelloParams =
        serde_json::from_value(fixture("hello_request.json")["params"].clone()).expect("parse");
    assert_eq!(parsed, hello);

    let result = serde_json::to_value(hello_result()).expect("result");
    let ok =
        serde_json::to_value(Response::success(RequestId::Number(1), result)).expect("response");
    assert_eq!(ok, fixture("hello_result.json"));
    let parsed: HelloResult =
        serde_json::from_value(fixture("hello_result.json")["result"].clone()).expect("parse");
    assert_eq!(parsed, hello_result());

    for (c, name) in [
        (
            ErrorCode::HandshakeRequired,
            "error_handshake_required.json",
        ),
        (
            ErrorCode::HandshakeRejected,
            "error_handshake_rejected.json",
        ),
    ] {
        let got = serde_json::to_value(Response::error(
            Some(RequestId::Number(1)),
            ErrorObject::new(c),
        ))
        .expect("error");
        assert_error_matches(&got, &fixture(name));
    }
    let data = serde_json::to_value(hello_result()).expect("data");
    let got = serde_json::to_value(Response::error(
        Some(RequestId::Number(1)),
        ErrorObject::with_data(ErrorCode::ProtocolMismatch, data),
    ))
    .expect("error");
    assert_error_matches(&got, &fixture("error_protocol_mismatch.json"));

    let shutdown = ShutdownParams {
        reason: ShutdownReason::Replace,
        client_version: build(),
    };
    let params = serde_json::to_value(&shutdown).expect("shutdown");
    assert_eq!(
        request(2, method::SHUTDOWN, params),
        fixture("shutdown_request.json")
    );
}

/// T-P1.5-62: `daemon.stopAllTasks` is gone and the protocol version went from 1 to 2 (P1.5 T4, A6).
#[test]
fn t_p15_62_protocol_version_and_methods() {
    // P1.6 I9 raised it to 3, P2.2 PR1 to 4, P2.4 PR1 to 5, P2.5 PR1 to 6.
    assert_eq!(
        PROTOCOL_VERSION, 29,
        "P2.8 raised it to 7, the handoff note to 8, A3 PR3 to 9, O1 P7 to 10, M4 WT5 to 11, UI-2 to 12, issue 302 to 13, the task answer to 14, #304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, V2.5 D10b to 21, V2.6 MCP5 to 22, b2 to 23, #307 to 24, b4 to 25, b7 to 26, b5 to 27 and 28, V2.6 MCP6 to 29"
    );
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures");
    for entry in std::fs::read_dir(&fixtures).expect("fixtures") {
        let name = entry.expect("entry").file_name();
        assert!(
            !name.to_string_lossy().contains("stop_all_tasks"),
            "{name:?} is left"
        );
    }
}

/// T-AO-27 (P2.5 AO3, C3): who closed a task is the agent, the user or svapna, in both languages.
#[test]
fn ao27_closed_by() {
    use svapna_protocol::TaskClosedBy;
    let all = [
        (TaskClosedBy::Agent, "agent"),
        (TaskClosedBy::User, "user"),
        (TaskClosedBy::Harness, "harness"),
    ];
    let mut shown = Vec::new();
    for (by, word) in all {
        assert_eq!(serde_json::to_value(by).expect("json"), word);
        let read: TaskClosedBy = serde_json::from_value(word.into()).expect("it");
        assert_eq!(read, by);
        shown.push(format!("\"{word}\""));
    }
    let ts = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../app/src/generated/TaskClosedBy.ts"
    );
    let ts = std::fs::read_to_string(ts).expect("the generated type");
    let line = format!("export type TaskClosedBy = {};", shown.join(" | "));
    assert!(ts.contains(&line), "{ts}");
}

/// Claude C5 C1, C3, U2: what the window gained is absent when there is nothing to say, and an older record without it is read.
#[test]
fn t_c5_the_fields_the_window_gained() {
    let declined = |explanation: Option<&str>| ChatEvent::Error {
        kind: StopReason::Declined,
        message: "x".to_owned(),
        auth: None,
        declined: Some(DeclineStop {
            explanation: explanation.map(str::to_owned),
            model: "claude-opus-5-6".to_owned(),
            needs_gemini: true,
        }),
    };
    let changed = |before: Option<&str>| ChatEvent::ModelChanged {
        model: "claude-opus-5-6".to_owned(),
        before: before.map(str::to_owned),
    };
    let transient = ChatEvent::Error {
        kind: StopReason::Transient,
        message: "x".to_owned(),
        auth: None,
        declined: None,
    };
    let rows = [
        (
            declined(Some("why")),
            json!({ "type": "error", "kind": "declined", "message": "x",
                "declined": { "explanation": "why", "model": "claude-opus-5-6", "needsGemini": true } }),
        ),
        (
            declined(None),
            json!({ "type": "error", "kind": "declined", "message": "x",
                "declined": { "model": "claude-opus-5-6", "needsGemini": true } }),
        ),
        (
            transient,
            json!({ "type": "error", "kind": "transient", "message": "x" }),
        ),
        (
            changed(Some("gemini-helium")),
            json!({ "type": "modelChanged", "model": "claude-opus-5-6", "before": "gemini-helium" }),
        ),
        (
            changed(None),
            json!({ "type": "modelChanged", "model": "claude-opus-5-6" }),
        ),
        (
            ChatEvent::ThinkingLevelChanged { level: None },
            json!({ "type": "thinkingLevelChanged", "level": null }),
        ),
        (
            ChatEvent::HistorySummarised {
                task_id: "t1".to_owned(),
                up_to_seq: 7,
                text: "x".to_owned(),
                model: "gemini-helium".to_owned(),
            },
            json!({ "type": "historySummarised", "taskId": "t1", "upToSeq": 7, "text": "x", "model": "gemini-helium" }),
        ),
    ];
    for (event, wire) in rows {
        assert_eq!(serde_json::to_value(&event).expect("serialize"), wire);
        let read: ChatEvent = serde_json::from_value(wire).expect("parse");
        assert_eq!(read, event);
    }

    let usage = |written: Option<u64>| ProviderUsage {
        provider: "claude".to_owned(),
        calls: 1,
        input_tokens: 7,
        cached_input_tokens: 0,
        cache_write_tokens: written,
        output_tokens: 1,
    };
    let said = |written| serde_json::to_value(usage(written)).expect("serialize");
    assert_eq!(said(Some(0))["cacheWriteTokens"], json!(0));
    assert!(said(None).get("cacheWriteTokens").is_none());
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// What follows a written number, with or without `json!` or `Some` around it.
fn after_number(text: &str) -> Option<&str> {
    let text = text.trim_start_matches('&');
    let text = text
        .trim_start_matches("json!(")
        .trim_start_matches("Some(");
    let is_number = text.starts_with(|c: char| c.is_ascii_digit());
    is_number.then(|| text.trim_start_matches(|c| is_word(c) || c == ')'))
}

/// The lines that compare the protocol number with a written one.
fn written_numbers(source: &str) -> Vec<usize> {
    const NAMES: [&str; 4] = [
        "PROTOCOL_VERSION",
        "PROTO",
        "[\"protocolVersion\"]",
        ".protocol_version",
    ];
    if !NAMES.iter().any(|name| source.contains(name)) {
        return Vec::new();
    }
    let mut text = String::new();
    let mut lines = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if !line.trim_start().starts_with("//") {
            text.extend(line.split_whitespace());
            lines.resize(text.len(), n + 1);
        }
    }
    let is_compared = |at: usize, name: &str| {
        let (before, after) = (&text[..at], &text[at + name.len()..]);
        if after.starts_with(is_word) || (name.starts_with(is_word) && before.ends_with(is_word)) {
            return false;
        }
        let after = after.strip_prefix(".as_u64()").unwrap_or(after);
        let mut signs = [",", "==", "!="].iter();
        let value = signs.find_map(|sign| after.strip_prefix(sign));
        let mut asserts = ["assert_eq!(", "assert_ne!("].iter();
        value.and_then(after_number).is_some()
            || asserts.any(|start| {
                let first = before.rsplit_once(start).map(|(_, first)| first);
                let path = first.and_then(after_number);
                path.and_then(|path| path.strip_prefix(','))
                    .is_some_and(|path| path.chars().all(|c| is_word(c) || ".:&[]\"".contains(c)))
            })
    };
    let names = NAMES.iter().flat_map(|name| text.match_indices(name));
    names
        .filter(|(at, name)| is_compared(*at, name))
        .map(|(at, _)| lines[at])
        .collect()
}

/// T-461-02: both known forms are found, and an old number in a hello isn't.
#[test]
fn t461_02_what_counts_as_written() {
    for (source, line) in [
        ("assert_eq!(svapna_protocol::PROTOCOL_VERSION, 99);", 1),
        (
            "assert_eq!(\n    PROTOCOL_VERSION,\n    99,\n    \"why\"\n);",
            2,
        ),
        (
            r#"assert_eq!(r["error"]["data"]["protocolVersion"], json!(99), "{r}");"#,
            1,
        ),
        (r#"assert_eq!(r["protocolVersion"].as_u64(), Some(99));"#, 1),
        ("assert!(hello.protocol_version == 99);", 1),
        ("assert_eq!(PROTO, 99);", 1),
        ("assert_eq!(99, svapna_protocol::PROTOCOL_VERSION);", 1),
        (r#"assert_eq!(json!(99), r["data"]["protocolVersion"]);"#, 1),
    ] {
        assert_eq!(written_numbers(source), [line], "{source}");
    }
    for source in [
        r#"json!({ "protocolVersion": 2, "clientVersion": version })"#,
        "HelloParams { protocol_version: 2, client_version, token }",
        r#"params["protocolVersion"] = json!(2);"#,
        r#"assert_eq!(r["protocolVersion"], json!(PROTO));"#,
        r#"assert_eq!(r["protocolVersion"], svapna_protocol::PROTOCOL_VERSION);"#,
        "for proto in [PROTO + 1, PROTO - 1, 0] {",
        "// PROTOCOL_VERSION, 99",
    ] {
        assert_eq!(written_numbers(source), [0; 0], "{source}");
    }
}

/// T-461-01: only the tests of this crate write the protocol number, because only they all run when it changes.
#[test]
fn t461_01_only_these_tests_write_the_number() {
    let own = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = own.join("../..");
    let mut folders = vec![root.join("app/src-tauri/tests")];
    for entry in std::fs::read_dir(root.join("crates")).expect("the crates") {
        let entry = entry.expect("a crate");
        if Some(entry.file_name().as_os_str()) != own.file_name() {
            let parts = ["tests", "examples"].map(|part| entry.path().join(part));
            folders.extend(parts.into_iter().filter(|part| part.is_dir()));
        }
    }
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder of tests") {
            let entry = entry.expect("an entry");
            let path = entry.path();
            if entry.file_type().expect("its type").is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                files.push(path);
            }
        }
    }
    assert!(files.iter().any(|file| file.ends_with("p1_6/info.rs")));
    let mut found = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).expect("a source");
        let shown = file.strip_prefix(&root).expect("in the repo").display();
        let lines = written_numbers(&source).into_iter();
        found.extend(lines.map(|line| format!("{shown}:{line}")));
    }
    found.sort();
    assert!(
        found.is_empty(),
        "compare with svapna_protocol::PROTOCOL_VERSION instead: {found:#?}"
    );
}
