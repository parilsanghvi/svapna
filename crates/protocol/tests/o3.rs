//! The gate on the wire (O3 P1 to P6, D2, D3, D5): T-O3-88, 89 and 91, from o3-gate-runner-tests.md; the literal JSON is written from the spec.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, GateAnswerParams, GateAnswerResult, GateCause, GateChange, GateCheck, GateLayer,
    GateNotRunReason, GateSurface, TaskGate,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

fn layers() -> Value {
    json!([
        { "layer": "tests", "state": "passed", "checks": [
            { "name": "unit", "result": "passed", "exitCode": 0, "durationMs": 1200 },
        ] },
        { "layer": "constraints", "state": "failed", "checks": [
            { "name": "lint", "result": "failed", "exitCode": 3, "durationMs": 40 },
        ] },
    ])
}

/// T-O3-89 (P2): a check and a layer with each result, state and reason; no exit code but for a check that exited.
#[test]
fn t89_checks_and_layers() {
    for (result, code) in [
        ("passed", Some(0)),
        ("failed", Some(-1)),
        ("timedOut", None),
        ("couldNotStart", None),
        ("stopped", None),
    ] {
        let mut golden = json!({ "name": "unit", "result": result, "durationMs": 5 });
        if let Some(code) = code {
            golden["exitCode"] = json!(code);
        }
        assert_eq!(same::<GateCheck>(&golden).exit_code, code);
    }
    for layer in ["tests", "constraints"] {
        for state in ["passed", "failed", "stopped"] {
            let golden = json!({ "layer": layer, "state": state, "checks": [] });
            assert_eq!(same::<GateLayer>(&golden).reason, None);
        }
    }
    let denied = json!({ "layer": "tests", "state": "notRun", "reason": "denied", "checks": [] });
    let read: GateLayer = same(&denied);
    assert_eq!(read.reason, Some(GateNotRunReason::Denied));
}

/// T-O3-89 (P3, D2, D3): the gate's chat events.
#[test]
fn t89_events() {
    same::<ChatEvent>(&json!({
        "type": "gateStarted", "taskId": "t1", "run": 2, "callId": "c9",
    }));
    same::<ChatEvent>(&json!({
        "type": "gateProgress", "taskId": "t1", "run": 2, "layer": "tests",
        "name": "unit", "index": 1, "count": 3,
    }));
    same::<ChatEvent>(&json!({
        "type": "gateFinished", "taskId": "t1", "run": 2, "result": "failed",
        "layers": layers(), "failed": { "layer": "constraints", "name": "lint" },
    }));
    for result in ["passed", "stopped", "cutOff", "cancelled"] {
        same::<ChatEvent>(&json!({
            "type": "gateFinished", "taskId": "t1", "run": 2, "result": result, "layers": [],
        }));
    }
}

/// T-O3-89 (P4 to P6, E5): the card, its answer as an event, `gate.answer` both ways, and the two note kinds.
#[test]
fn t89_cards() {
    let card = json!({
        "type": "gateCard", "taskId": "t1", "cardId": "k1", "failedRuns": 3, "allowance": 2,
    });
    same::<ChatEvent>(&card);
    for plan in ["shown", "unavailable"] {
        let mut golden = card.clone();
        golden["plan"] = json!(plan);
        same::<ChatEvent>(&golden);
    }
    for answer in ["tryAgain", "markDone", "keepWorking"] {
        same::<ChatEvent>(&json!({
            "type": "gateCardAnswered", "cardId": "k1", "answer": answer,
        }));
        same::<GateAnswerParams>(&json!({
            "chatId": "c1", "cardId": "k1", "answer": answer,
        }));
    }
    for golden in [
        json!({ "chatId": "c1", "cardId": "k1", "answer": "allowOnce" }),
        json!({ "chatId": "c1", "answer": "tryAgain" }),
    ] {
        assert!(serde_json::from_value::<GateAnswerParams>(golden).is_err());
    }
    for golden in [
        json!({}),
        json!({ "taskId": "t1" }),
        json!({ "taskId": "t1", "commit": "0123456789012345678901234567890123456789" }),
    ] {
        same::<GateAnswerResult>(&golden);
    }
    for kind in ["gateRetry", "planRequest"] {
        same::<ChatEvent>(&json!({
            "type": "harnessNote", "taskId": "t1", "kind": kind, "text": "x",
        }));
    }
    assert_eq!(svapna_protocol::method::GATE_ANSWER, "gate.answer");
}

/// T-O3-88, 89 (P1, P2, T3; ruled 19 Dec): `taskFinished` with its gate, its changed paths with their status, and with none.
#[test]
fn t88_task_finished() {
    let finished = |extra: Value| {
        let mut golden = json!({
            "type": "taskFinished", "taskId": "t1", "by": "agent", "closedAs": "done",
            "commit": "0123456789012345678901234567890123456789", "filesChanged": 2,
            "flags": [],
        });
        for (key, value) in extra.as_object().expect("fields") {
            golden[key] = value.clone();
        }
        golden
    };
    same::<ChatEvent>(&finished(json!({ "checks": "noneRan" })));
    let gate = json!({
        "runs": 2, "failedRuns": 1, "last": "passed", "layers": layers(),
        "changedByChecks": [
            { "path": "src/a.txt", "status": "modified" },
            { "path": "snap/out.snap", "status": "added" },
            { "path": "old.txt", "status": "deleted" },
            { "path": "link", "status": "typeChanged" },
        ],
        "surface": { "flag": "weakening", "causes": [
            { "path": "tests/a.rs", "status": "deleted", "class": "testFile" },
            { "path": "ci/run.sh", "status": "added", "class": "checkConfig" },
            { "edit": "inApp" }, { "edit": "agentWrite" }, { "edit": "outside" },
        ] },
    });
    same::<ChatEvent>(&finished(json!({ "checks": "ran", "gate": gate })));
    let read: TaskGate = same(&gate);
    assert_eq!(read.changed_by_checks.len(), 4);
    same::<GateChange>(&gate["changedByChecks"][0]);
    same::<GateCause>(&gate["surface"]["causes"][2]);
    for flag in ["adding", "none"] {
        same::<GateSurface>(&json!({ "flag": flag, "causes": [] }));
    }
    let unasked = json!({
        "runs": 1, "failedRuns": 1, "last": "failed", "layers": layers(),
        "changedByChecks": [], "surface": null,
    });
    assert_eq!(same::<TaskGate>(&unasked).surface, None);
}
