//! The fields UI-2 adds to the wire (GC1, GC4, US2, FL1, TL1, TM1, UC3): U2-82 and U2-83, from ui2-stage1-daemon-tests.md; the literal JSON is written from the spec.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatDeleteParams, ChatDeleteResult, ChatEvent, ChatEventParams, ChatInfo,
    ChatStateChangedParams, CompletionJudgeUsage, JudgeUsage, PROTOCOL_VERSION, RoleUsage,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

/// Reads and writes `older` as it is, and again with each of `added`.
#[track_caller]
fn optional<T: DeserializeOwned + Serialize>(older: &Value, added: &Value) {
    same::<T>(older);
    let mut all = older.clone();
    for (key, value) in added.as_object().expect("fields") {
        let mut one = older.clone();
        one[key] = value.clone();
        same::<T>(&one);
        all[key] = value.clone();
    }
    same::<T>(&all);
}

fn binding(name: &str) -> String {
    let file = format!("../../app/src/generated/{name}.ts");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// U2-82: one step for the whole package, on main's 11.
#[test]
fn u82_one_step() {
    assert_eq!(PROTOCOL_VERSION, 25);
}

/// U2-83 (GC4, FL1, TL1): the changed events load without the new fields, and hold no key for one that is missing.
#[test]
fn u83_events() {
    optional::<ChatEvent>(
        &json!({
            "type": "toolCall", "messageId": "m1", "partIndex": 0, "callId": "c1",
            "name": "read_file", "args": { "path": "a.ts", "label": "kept" },
        }),
        &json!({ "label": "Reading a.ts…" }),
    );
    let failed = json!({
        "type": "gateFinished", "taskId": "t1", "run": 1, "result": "failed", "layers": [],
        "failed": { "layer": "tests", "name": "lint" },
    });
    for output in [json!({ "text": "x" }), json!({ "text": "x", "cut": true })] {
        optional::<ChatEvent>(&failed, &json!({ "failedOutput": output }));
    }
    optional::<ChatEvent>(
        &json!({
            "type": "taskFinished", "taskId": "t1", "by": "agent", "closedAs": "done",
            "commit": "0123456789012345678901234567890123456789", "filesChanged": 104,
            "flags": [], "checks": "noneRan",
        }),
        &json!({
            "files": [
                { "path": "a b.txt", "status": "added" },
                { "path": "b.txt", "status": "modified" },
                { "path": "c.txt", "status": "deleted" },
                { "path": "d", "status": "typeChanged" },
            ],
            "filesMore": 100,
        }),
    );
}

/// U2-83 (TM1): the time stands beside `seq`, not in the event.
#[test]
fn u83_a_stored_event() {
    optional::<ChatEventParams>(
        &json!({
            "chatId": "c1", "seq": 3,
            "event": { "type": "textDelta", "messageId": "m1", "partIndex": 0, "text": "a" },
        }),
        &json!({ "storedAt": "2026-12-23T14:05:09Z" }),
    );
}

/// U2-83 (GC1): a chat's entry and its changes, without a pending gate card and with one.
#[test]
fn u83_a_chat() {
    let card = json!({ "pendingGateCardId": "k1" });
    optional::<ChatInfo>(
        &json!({
            "chatId": "c", "projectId": "p", "folder": "f", "kind": "chat", "state": "idle",
            "createdAt": "2026-12-19T10:00:00Z", "lastSeq": 0, "mode": "ask",
            "pendingAsk": false, "openTask": false, "autoNoticeVersion": null,
            "autoDegraded": [], "model": null, "provider": null,
        }),
        &card,
    );
    optional::<ChatStateChangedParams>(
        &json!({ "chatId": "c", "state": "idle", "lastSeq": 4, "pendingAsk": false }),
        &card,
    );
}

/// U2-83 (UC3): `ifUnused` may be left out; the answer always says whether the chat went.
#[test]
fn u83_a_delete() {
    optional::<ChatDeleteParams>(&json!({ "chatId": "c" }), &json!({ "ifUnused": true }));
    same::<ChatDeleteParams>(&json!({ "chatId": "c", "ifUnused": false }));
    same::<ChatDeleteResult>(&json!({ "deleted": false, "cloneDeleted": false }));
    optional::<ChatDeleteResult>(
        &json!({ "deleted": true, "cloneDeleted": false }),
        &json!({ "keptPath": "C:\\svwt\\a", "uncommittedChanges": true }),
    );
}

/// U2-83 (US2): each role's usage, where a sum with nothing known is null and never 0.
#[test]
fn u83_usage() {
    let unknown = json!({ "unknownCalls": 2 });
    for sums in [json!(30), Value::Null] {
        let mut role = json!({
            "calls": 2, "inputTokens": sums, "cachedInputTokens": sums, "outputTokens": sums,
        });
        optional::<RoleUsage>(&role, &unknown);
        optional::<CompletionJudgeUsage>(&role, &unknown);
        role["escalations"] = json!(0);
        optional::<JudgeUsage>(&role, &unknown);
    }
}

/// U2-83: the window's types have each new field as optional.
#[test]
fn u83_the_bindings() {
    let types: [(&str, &[&str]); 10] = [
        ("ChatEventParams", &["storedAt?: string"]),
        ("ChatInfo", &["pendingGateCardId?: string"]),
        ("ChatStateChangedParams", &["pendingGateCardId?: string"]),
        (
            "ChatEvent",
            &[
                "label?: string",
                "failedOutput?: GateOutput",
                "files?: Array<GateChange>",
                "filesMore?: number",
            ],
        ),
        ("GateOutput", &["text: string", "cut?: boolean"]),
        ("ChatDeleteParams", &["ifUnused?: boolean"]),
        ("ChatDeleteResult", &["deleted: boolean"]),
        ("RoleUsage", &["unknownCalls?: number"]),
        ("JudgeUsage", &["unknownCalls?: number"]),
        ("CompletionJudgeUsage", &["unknownCalls?: number"]),
    ];
    for (name, fields) in types {
        let file = binding(name);
        for field in fields {
            assert!(file.contains(field), "{name} lacks {field}");
        }
    }
}
