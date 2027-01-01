//! The completion judge on the wire (O5 P1 to P4, D5): T-O5-83, 84 and 86, from o5-completion-judge-tests.md; the literal JSON is written from the spec.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, CompletionCause, CompletionResult, CompletionSource, CompletionVerdict, GateLayer,
    TaskGate, TaskUsage,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

/// Every verdict P1 allows, with the state its layer takes.
fn verdicts() -> Vec<(&'static str, Value)> {
    let mut all = vec![
        ("passed", json!({ "result": "done", "model": "m" })),
        ("disputed", json!({ "result": "unsure", "model": "m" })),
    ];
    for state in ["failed", "disputed"] {
        all.push((
            state,
            json!({ "result": "notDone", "reasons": "a", "source": "completionJudge", "model": "m" }),
        ));
    }
    for cause in CAUSES {
        all.push((
            "couldNotRun",
            json!({ "result": "couldNotRun", "cause": cause, "model": "m" }),
        ));
    }
    all
}

const CAUSES: [&str; 11] = [
    "rateLimited",
    "quotaExhausted",
    "timeout",
    "transient",
    "authFailed",
    "modelNotFound",
    "invalidRequest",
    "requestTooLarge",
    "blocked",
    "malformedVerdict",
    "notReady",
];

/// T-O5-84 (P1): each enum's words, and no other.
#[test]
fn t84_words() {
    for word in ["done", "notDone", "unsure", "couldNotRun"] {
        same::<CompletionResult>(&json!(word));
    }
    same::<CompletionSource>(&json!("completionJudge"));
    for word in CAUSES {
        same::<CompletionCause>(&json!(word));
    }
    for word in ["inputTooLarge", "Timeout", "skipped", ""] {
        let word = json!(word);
        assert!(serde_json::from_value::<CompletionResult>(word.clone()).is_err());
        assert!(serde_json::from_value::<CompletionSource>(word.clone()).is_err());
        assert!(serde_json::from_value::<CompletionCause>(word).is_err());
    }
}

/// T-O5-84, 85 (P1, P2): a verdict, its layer, the run's end and the task's gate, field for field, absent fields left out.
#[test]
fn t84_verdicts_and_layers() {
    for (state, verdict) in verdicts() {
        same::<CompletionVerdict>(&verdict);
        let mut versioned = verdict.clone();
        versioned["modelVersion"] = json!("v1");
        same::<CompletionVerdict>(&versioned);
        let layer = json!({
            "layer": "completion", "state": state, "checks": [], "verdict": versioned,
        });
        same::<GateLayer>(&layer);
        let failed = state == "failed";
        let mut end = json!({
            "type": "gateFinished", "taskId": "t1", "run": 1,
            "result": if failed { "failed" } else { "passed" }, "layers": [layer],
        });
        if failed {
            end["failed"] = json!({ "layer": "completion" });
        }
        same::<ChatEvent>(&end);
        same::<TaskGate>(&json!({
            "runs": 1, "failedRuns": u32::from(failed), "last": end["result"],
            "layers": [layer], "changedByChecks": [],
            "surface": { "flag": "none", "causes": [] },
        }));
    }
    let stopped = json!({ "layer": "completion", "state": "stopped", "checks": [] });
    assert_eq!(same::<GateLayer>(&stopped).verdict, None);
}

/// T-O5-71 (H8, P1): layer 5's progress has no name, index or count.
#[test]
fn t71_progress() {
    same::<ChatEvent>(&json!({
        "type": "gateProgress", "taskId": "t1", "run": 1, "layer": "completion",
    }));
}

/// T-O5-83 (D5, P3): the third usage bucket, zero calls where an older record has none.
#[test]
fn t83_usage() {
    let zero = json!({ "calls": 0, "inputTokens": 0, "cachedInputTokens": 0, "outputTokens": 0 });
    let mut judge = zero.clone();
    judge["escalations"] = json!(0);
    let old = json!({ "agent": zero, "judge": judge });
    let read: TaskUsage = serde_json::from_value(old.clone()).expect("an older record");
    let mut now = old;
    now["completionJudge"] = zero;
    assert_eq!(serde_json::to_value(&read).expect("json"), now);
    now["completionJudge"] = json!({
        "calls": 2, "inputTokens": null, "cachedInputTokens": null, "outputTokens": null,
    });
    same::<TaskUsage>(&now);
}
