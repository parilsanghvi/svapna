//! What a chat waits for, the nested repositories a finished task left out, and `chat.rename`, on the wire (pol3 CE3, CE5, pol6 RN6): T-POL3-84, from pol3-6-endings-keys-rename-tests.md; the literal JSON is written from the spec.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, ChatInfo, ChatRenameParams, ChatRenameResult, ChatStateChangedParams, ChatWaitsFor,
    method,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

fn with(older: &Value, key: &str, value: Value) -> Value {
    let mut all = older.clone();
    all[key] = value;
    all
}

/// T-POL3-84 (CE5): a chat's entry and its changes read without `waitsFor` and with each value, and another value is refused.
#[test]
fn t84_waits_for() {
    let entry = json!({
        "chatId": "c", "projectId": "p", "folder": "f", "kind": "chat", "state": "idle",
        "createdAt": "2026-12-31T10:00:00Z", "lastSeq": 0, "mode": "ask",
        "pendingAsk": false, "openTask": false, "autoNoticeVersion": null,
        "autoDegraded": [], "model": null, "provider": null,
    });
    let change = json!({ "chatId": "c", "state": "idle", "lastSeq": 4, "pendingAsk": false });
    assert_eq!(same::<ChatInfo>(&entry).waits_for, None);
    assert_eq!(same::<ChatStateChangedParams>(&change).waits_for, None);
    for (word, want) in [
        ("bringBack", ChatWaitsFor::BringBack),
        ("failedCheck", ChatWaitsFor::FailedCheck),
    ] {
        let entry = with(&entry, "waitsFor", json!(word));
        assert_eq!(same::<ChatInfo>(&entry).waits_for, Some(want));
        let change = with(&change, "waitsFor", json!(word));
        let read = same::<ChatStateChangedParams>(&change);
        assert_eq!(read.waits_for, Some(want));
    }
    let odd = with(&change, "waitsFor", json!("clash"));
    assert!(serde_json::from_value::<ChatStateChangedParams>(odd).is_err());
}

/// T-POL3-84 (CE3): `taskFinished` reads as an older daemon wrote it, with the paths alone, and with how many more.
#[test]
fn t84_nested_left_out() {
    let older = json!({
        "type": "taskFinished", "taskId": "t1", "by": "agent", "closedAs": "done",
        "filesChanged": 1, "checks": "noneRan", "flags": ["nestedRepoSkipped"],
    });
    let some = with(&older, "nestedLeftOut", json!(["vendor/lib", "b"]));
    let more = with(&some, "nestedLeftOutMore", json!(3));
    let paths = vec!["vendor/lib".to_owned(), "b".to_owned()];
    for (golden, want) in [
        (older, (None, None)),
        (some, (Some(paths.clone()), None)),
        (more, (Some(paths), Some(3))),
    ] {
        let ChatEvent::TaskFinished {
            nested_left_out,
            nested_left_out_more,
            ..
        } = same(&golden)
        else {
            panic!("a taskFinished: {golden}");
        };
        assert_eq!((nested_left_out, nested_left_out_more), want, "{golden}");
    }
}

/// T-POL3-84 (RN6): the request needs both fields, and the answer leaves out a title that isn't there.
#[test]
fn t84_rename() {
    assert_eq!(method::CHAT_RENAME, "chat.rename");
    for name in ["Mine", ""] {
        let read = same::<ChatRenameParams>(&json!({ "chatId": "c", "name": name }));
        assert_eq!((read.chat_id.as_str(), read.name.as_str()), ("c", name));
    }
    for bad in [
        json!({ "chatId": "c" }),
        json!({ "chatId": "c", "name": null }),
        json!({ "name": "Mine" }),
    ] {
        let read = serde_json::from_value::<ChatRenameParams>(bad.clone());
        assert!(read.is_err(), "{bad}");
    }
    assert_eq!(same::<ChatRenameResult>(&json!({})).title, None);
    let named = same::<ChatRenameResult>(&json!({ "title": "Mine" }));
    assert_eq!(named.title.as_deref(), Some("Mine"));
}

/// T-POL3-84: the window's types have each new field as one that can be absent.
#[test]
fn t84_the_bindings() {
    let types: [(&str, &[&str]); 6] = [
        ("ChatInfo", &["waitsFor?: ChatWaitsFor"]),
        ("ChatStateChangedParams", &["waitsFor?: ChatWaitsFor"]),
        ("ChatWaitsFor", &["\"bringBack\"", "\"failedCheck\""]),
        (
            "ChatEvent",
            &[
                "nestedLeftOut?: Array<string>",
                "nestedLeftOutMore?: number",
            ],
        ),
        ("ChatRenameParams", &["chatId: string", "name: string"]),
        ("ChatRenameResult", &["title?: string"]),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/generated");
    for (name, fields) in types {
        let file = dir.join(format!("{name}.ts"));
        let text = std::fs::read_to_string(&file);
        let text = text.unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        for field in fields {
            assert!(text.contains(field), "{name} lacks {field}");
        }
    }
}
