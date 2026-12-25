//! The wire of the catch-up (T-CU-57), from catch-up-tests.md; the literal JSON is written from the spec.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    BranchAt, BranchChangedData, CatchUpSkipReason, ChatEvent, ChatMoveBranchParams,
    ChatMoveBranchResult, ChatWorkspaceParams, InvalidParamsReason, LeftOut, PROTOCOL_VERSION,
    method,
};

const CHAT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
const AT: &str = "2026-12-25T10:42:00.000Z";

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

fn main_at() -> Value {
    json!({ "branch": "main", "headCommit": "1f" })
}

fn no_branch() -> Value {
    json!({ "branch": null, "headCommit": "2e" })
}

#[test]
fn t57_events() {
    let mut taken = json!({
        "type": "caughtUp", "branch": "main", "headCommit": "1f", "at": AT,
        "added": ["src/new.txt"], "changed": ["a b.txt"], "deleted": [],
        "totals": { "added": 1, "changed": 700, "deleted": 0, "leftOut": 2 },
        "leftOut": [{ "path": ".env", "reason": "secret" }, { "path": "old", "reason": "copiedItem" }],
    });
    let read: ChatEvent = same(&taken);
    let mut stored = taken.clone();
    stored["base"] = json!("3d");
    let read_stored: ChatEvent = serde_json::from_value(stored).expect("a record's field");
    assert_eq!(read_stored, read, "base isn't on the wire");
    taken["moved"] = json!({ "from": main_at(), "to": no_branch() });
    same::<ChatEvent>(&taken);
    taken["branch"] = Value::Null;
    taken["headCommit"] = Value::Null;
    same::<ChatEvent>(&taken);

    let elsewhere = json!({
        "type": "folderBranch", "branch": null, "headCommit": "2e", "at": AT,
        "chatBranch": main_at(), "chatBranchGone": false,
    });
    same::<ChatEvent>(&elsewhere);
    let moved = json!({ "type": "chatMoved", "branch": "feature-x", "headCommit": "2e", "at": AT });
    same::<ChatEvent>(&moved);
}

#[test]
fn t57_skipped() {
    let bare = json!({ "type": "catchUpSkipped", "reason": "tooMuch", "since": AT, "at": AT });
    for reason in [
        "waiting",
        "checkoutNotReady",
        "unsupportedChange",
        "lineEndings",
        "tooMuch",
        "changing",
        "locked",
        "inTheWay",
        "tooSlow",
        "failed",
        "interrupted",
    ] {
        same::<CatchUpSkipReason>(&json!(reason));
        let mut event = bare.clone();
        event["reason"] = json!(reason);
        same::<ChatEvent>(&event);
        event["detail"] = json!("a merge is going on");
        event["paths"] = json!(["src/b.txt"]);
        same::<ChatEvent>(&event);
    }
    assert!(serde_json::from_value::<CatchUpSkipReason>(json!("other")).is_err());
    same::<LeftOut>(&json!({ "path": "x", "reason": "hardLink" }));
}

#[test]
fn t57_held_on_another_branch() {
    let old = json!({ "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "clash", "paths": ["a.txt"] });
    same::<ChatEvent>(&old);
    let mut held = json!({
        "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "otherBranch",
        "folderBranch": no_branch(), "chatBranch": main_at(),
    });
    held["paths"] = json!([]);
    let read: ChatEvent = serde_json::from_value(held.clone()).expect("held");
    let wire = serde_json::to_value(&read).expect("json");
    assert_eq!(wire["folderBranch"], no_branch());
    assert_eq!(wire["chatBranch"], main_at());
    assert!(wire.get("chatBranchGone").is_none(), "{wire}");
    held["chatBranchGone"] = json!(true);
    let read: ChatEvent = serde_json::from_value(held).expect("held");
    let wire = serde_json::to_value(&read).expect("json");
    assert_eq!(wire["chatBranchGone"], true);
}

#[test]
fn t57_the_move() {
    assert_eq!(PROTOCOL_VERSION, 16);
    assert_eq!(method::CHAT_MOVE_BRANCH, "chat.moveBranch");
    same::<ChatMoveBranchParams>(
        &json!({ "chatId": CHAT, "branch": "feature-x", "headCommit": null }),
    );
    same::<ChatMoveBranchParams>(&json!({ "chatId": CHAT, "branch": null, "headCommit": "2e" }));
    same::<ChatMoveBranchResult>(&json!({ "moved": true }));
    let brought = json!({ "taskIds": ["t1"], "broughtBack": true });
    same::<ChatMoveBranchResult>(&json!({ "moved": false, "bringBack": brought }));
    for reason in [
        "taskOpen",
        "checkoutNotReady",
        "branchChanged",
        "stopped",
        "catchUpFailed",
    ] {
        same::<InvalidParamsReason>(&json!(reason));
    }
    same::<BranchChangedData>(&json!({ "reason": "branchChanged", "folderBranch": no_branch() }));
    same::<BranchAt>(&json!({ "branch": "feature/\u{fc}n\u{ef}", "headCommit": null }));
}

#[test]
fn t57_the_workspace_and_the_notes() {
    let mut ws = json!({ "chatId": CHAT, "state": "ready", "kind": "clone" });
    same::<ChatWorkspaceParams>(&ws);
    ws["chatBranch"] = main_at();
    ws["folderBranch"] = no_branch();
    ws["catchingUp"] = json!(true);
    same::<ChatWorkspaceParams>(&ws);
    for kind in ["caughtUp", "folderBranch"] {
        let note = json!({ "type": "harnessNote", "taskId": "t1", "text": "x", "kind": kind });
        same::<ChatEvent>(&note);
    }
}

#[test]
fn t57_the_apps_types() {
    let krate = Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in [
        "BranchAt",
        "BranchChangedData",
        "CatchUpSkipReason",
        "CatchUpTotals",
        "ChatEvent",
        "ChatMove",
        "ChatMoveBranchParams",
        "ChatMoveBranchResult",
        "ChatWorkspaceParams",
        "InvalidParamsReason",
        "LeftOut",
    ] {
        let read = |folder: &str| {
            let file = krate.join(folder).join(format!("{name}.ts"));
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        };
        assert_eq!(read("bindings"), read("../../app/src/generated"), "{name}");
    }
}
