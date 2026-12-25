//! The wire fields and words of #304 (T-i304-46), from i304-bring-back-choices-tests.md; the literal JSON is written from the spec.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    BringBackKeep, ChatEvent, InvalidParamsReason, PROTOCOL_VERSION, TaskBringBackParams,
};

const CHAT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

fn binding(name: &str) -> String {
    let file = format!("../../app/src/generated/{name}.ts");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

#[test]
fn t46_press() {
    assert_eq!(PROTOCOL_VERSION, 16);
    let bare: TaskBringBackParams = same(&json!({ "chatId": CHAT }));
    assert!(bare.choices.is_none());
    let chosen: TaskBringBackParams = same(&json!({ "chatId": CHAT, "choices": [
        { "path": "src/a b.txt", "keep": "mine", "mine": "1f", "theirs": "2e" },
        { "path": "gone.txt", "keep": "svapna", "mine": null, "theirs": "2e" },
        { "path": "old.txt", "keep": "svapna", "mine": "1f", "theirs": null },
    ] }));
    assert_eq!(
        chosen.choices.expect("choices")[0].keep,
        BringBackKeep::Mine
    );
    for keep in ["theirs", "Mine", ""] {
        let odd = json!({ "chatId": CHAT, "choices": [
            { "path": "a", "keep": keep, "mine": null, "theirs": null },
        ] });
        assert!(
            serde_json::from_value::<TaskBringBackParams>(odd).is_err(),
            "{keep}"
        );
    }
    same::<InvalidParamsReason>(&json!("badChoice"));
    same::<InvalidParamsReason>(&json!("keepNeedsAll"));
}

#[test]
fn t46_events() {
    let held = json!({ "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "changedSince", "paths": ["a.txt"] });
    let brought = json!({ "type": "taskBroughtBack", "taskIds": ["t1"], "paths": ["a.txt"], "branch": "main" });
    same::<ChatEvent>(&held);
    same::<ChatEvent>(&brought);
    let mut old = held.clone();
    old["reason"] = json!("addedExists");
    same::<ChatEvent>(&old);
    let mut conflict = held.clone();
    conflict["reason"] = json!("pathConflict");
    same::<ChatEvent>(&conflict);
    let mut clash = held;
    clash["reason"] = json!("clash");
    clash["clashes"] = json!([
        { "path": "a.txt", "kind": "changed", "mine": "1f", "theirs": null },
        { "path": "b.txt", "kind": "deleted", "mine": null, "theirs": "2e" },
        { "path": "c.txt", "kind": "exists", "mine": "1f", "theirs": "2e" },
    ]);
    clash["total"] = json!(7);
    clash["others"] = json!(0);
    same::<ChatEvent>(&clash);
    let mut chosen = brought;
    chosen["kept"] = json!(["b.txt"]);
    chosen["replaced"] = json!(["a.txt"]);
    chosen["backupDir"] = json!("C:\\home\\backups\\1");
    chosen["backupUntil"] = json!("2026-12-31T10:00:00.000Z");
    chosen["nothingWritten"] = json!(true);
    let read: ChatEvent = same(&chosen);
    let mut more = chosen;
    more["base"] = json!("0f");
    more["keptHidden"] = json!([".env"]);
    let read_more: ChatEvent = serde_json::from_value(more).expect("a newer record's fields");
    assert_eq!(read_more, read, "base and keptHidden aren't on the wire");
    same::<ChatEvent>(
        &json!({ "type": "harnessNote", "taskId": "t1", "kind": "kept", "text": "t" }),
    );
}

/// The app's generated types say the same.
#[test]
fn t46_bindings() {
    for (name, words) in [
        ("BringBackKeep", &["\"mine\"", "\"svapna\""][..]),
        (
            "BringBackClashKind",
            &["\"changed\"", "\"exists\"", "\"deleted\""],
        ),
        ("BringBackHeldReason", &["\"clash\"", "\"pathConflict\""]),
        (
            "InvalidParamsReason",
            &["\"badChoice\"", "\"keepNeedsAll\""],
        ),
        (
            "BringBackClash",
            &["mine: string | null", "theirs: string | null"],
        ),
        ("TaskBringBackParams", &["choices"]),
    ] {
        let text = binding(name);
        for word in words {
            assert!(text.contains(word), "{name}: {word}: {text}");
        }
    }
}
