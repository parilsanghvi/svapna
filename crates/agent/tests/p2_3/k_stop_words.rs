//! Which failed results of an earlier version, which have no mark, are the user's Stop: T-431-01 h and 04 of i426-repairs-tests.md.

use serde_json::{Map, Value, json};
use svapna_agent::gate::{GATE_FIELD, MARK_FAILED};
use svapna_agent::shell::{LEFTOVERS_NOTE, LOSSY_NOTE, cut_timeout_note};
use svapna_agent::tail::Tail;

const STOPPED: &str = "[stopped by the user]\ninterrupted by the user";

/// Whether a chat whose last record is this failed result was stopped by the user.
fn is_stop(text: &str, more: Value) -> bool {
    let record = |mut fields: Value, more: Value| -> Map<String, Value> {
        let all = fields.as_object_mut().expect("fields");
        all.extend(more.as_object().cloned().unwrap_or_default());
        std::mem::take(all)
    };
    let mut tail = Tail::new();
    for fields in [
        json!({ "type": "userMessage", "seq": 1, "taskId": "t1", "spans": [] }),
        json!({ "type": "taskState", "seq": 2, "taskId": "t1", "state": "running" }),
    ] {
        tail.apply(&record(fields, Value::Null));
    }
    let result = json!({
        "type": "toolResult", "seq": 3, "callId": "c1", "name": "run_shell",
        "outcome": "error", "modelCopy": { "message": text },
    });
    tail.apply(&record(result, more));
    tail.user_stopped
}

#[test]
fn t431_04_what_svapna_wrote_for_a_stop() {
    let notes = [LOSSY_NOTE, &cut_timeout_note(9000, 3600), LEFTOVERS_NOTE].join("\n");
    for text in [
        "interrupted by the user".to_owned(),
        "not run: interrupted by the user".to_owned(),
        format!("\n{STOPPED}"),
        format!("1\n2\n3\n{STOPPED}"),
        format!("1\n{STOPPED}\n{LEFTOVERS_NOTE}"),
        format!("1\n{STOPPED}\n{notes}"),
        format!("it was interrupted by the user\n{STOPPED}"),
        format!("{STOPPED}\n{STOPPED}"),
    ] {
        assert!(is_stop(&text, Value::Null), "{text:?}");
        assert!(
            !is_stop(&text, json!({ "stoppedByUser": false })),
            "{text:?}"
        );
    }
}

#[test]
fn t431_01_what_only_reads_so() {
    for text in [
        "1\ninterrupted by the user\n2\n[exit code 1, 0.1 s]".to_owned(),
        "interrupted by the user\n[exit code 1, 0.1 s]".to_owned(),
        format!("1\n{STOPPED}\n[exit code 1, 0.1 s]"),
        format!("1\n{STOPPED}\n[exit code 1, 0.1 s]\n{LEFTOVERS_NOTE}"),
        "interrupted by the user\n[timed out after 1 s]\nthe command was stopped".to_owned(),
        "the call may have run".to_owned(),
    ] {
        assert!(!is_stop(&text, Value::Null), "{text:?}");
        assert!(is_stop(&text, json!({ "stoppedByUser": true })), "{text:?}");
    }
    let failed = json!({ "name": "finish_task", GATE_FIELD: MARK_FAILED });
    for text in [
        "interrupted by the user".to_owned(),
        format!("1\n{STOPPED}"),
    ] {
        assert!(!is_stop(&text, failed.clone()), "a failed check: {text:?}");
    }
}
