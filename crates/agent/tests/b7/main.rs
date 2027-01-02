//! B7 library tests (T-B7-NN), written by the test agent from b7-plan-mode-tests.md: which tools may run in Plan, what a plan is, and when one waits; the rest runs in the daemon's B7 tests.

use serde_json::{Map, Value, json};
use svapna_agent::Tail;
use svapna_agent::plan::may_run;
use svapna_agent::tools::propose_plan::{MAX_PLAN_CHARS, plan_text};
use svapna_agent::tools::{declarations, memory_declarations, outside_tools};

fn map(record: Value) -> Map<String, Value> {
    let Value::Object(map) = record else {
        panic!("no record: {record}");
    };
    map
}

/// T-B7-01 c, d (MD2): of the tools that are really declared only the listed ones may run or ask, and a tool nobody thought of may not.
#[test]
fn t01_the_list() {
    let all = declarations()
        .into_iter()
        .chain(memory_declarations())
        .chain(outside_tools::declarations());
    let (may, refused): (Vec<String>, Vec<String>) =
        all.map(|d| d.name).partition(|name| may_run(name));
    assert_eq!(
        may,
        [
            "read_file",
            "list",
            "search",
            "run_shell",
            "finish_task",
            "propose_plan",
            "memory_open",
            "memory_applied",
            "find_tool",
            "call_tool"
        ]
    );
    assert_eq!(refused, ["edit_file", "write_file"]);
    for made_up in ["delete_file", "edit", "READ_FILE", "read_file ", ""] {
        assert!(!may_run(made_up), "{made_up}");
    }
}

/// T-B7-13 a, b (PL1, PL2): 1 to 20,000 Unicode characters, and white space alone is nothing.
#[test]
fn t13_the_length() {
    let text = |plan: &str| {
        let args = map(json!({ "plan": plan }));
        plan_text(&args).map(str::to_owned)
    };
    assert_eq!(MAX_PLAN_CHARS, 20_000);
    for good in [
        "x",
        "  x\n",
        &"x".repeat(20_000),
        &"\u{1F600}".repeat(20_000),
    ] {
        assert!(text(good).as_deref() == Ok(good), "{} bytes", good.len());
    }
    for bad in ["", " ", " \r\n\t\u{a0}", &"x".repeat(20_001)] {
        assert!(text(bad).is_err(), "{} bytes", bad.len());
    }
    let long = text(&"\u{1F600}".repeat(20_001)).expect_err("too long");
    assert!(long.contains("20001") && long.contains("20000"), "{long}");
}

fn state(state: &str) -> Value {
    json!({ "type": "taskState", "taskId": "t1", "state": state })
}

fn planned(id: &str) -> Value {
    json!({ "type": "planProposed", "taskId": "t1", "planId": id, "text": "x", "callId": "c" })
}

fn mode(mode: &str) -> Value {
    json!({ "type": "modeChanged", "mode": mode })
}

fn message() -> Value {
    json!({ "type": "userMessage", "messageId": "u", "spans": [{ "text": "no", "origin": "typed" }] })
}

/// T-B7-16 (PL4): the newest plan waits while the task waits and nothing of the list came after it.
#[test]
fn t16_when_a_plan_waits() {
    let accepted = json!({ "type": "planAccepted", "planId": "p1", "mode": "ask" });
    let close = |kind: &str| json!({ "type": kind, "taskId": "t1", "by": "user" });
    let other = json!({ "type": "modelChanged", "model": "a-model" });
    let wait = || state("waiting");
    let rows: Vec<(&str, Vec<Value>, Option<&str>)> = vec![
        ("nothing more", vec![wait()], Some("p1")),
        ("still running", vec![], None),
        ("stopped", vec![state("stopped")], None),
        ("finished", vec![state("finished")], None),
        ("a message", vec![wait(), message()], None),
        ("a message, waiting", vec![wait(), message(), wait()], None),
        ("queued, waiting", vec![message(), wait()], None),
        ("accepted", vec![wait(), accepted.clone()], None),
        ("accepted, waiting", vec![wait(), accepted, wait()], None),
        (
            "newer, running",
            vec![wait(), message(), planned("p2")],
            None,
        ),
        ("newer", vec![message(), planned("p2"), wait()], Some("p2")),
        ("Ask", vec![wait(), mode("ask")], None),
        (
            "there and back",
            vec![wait(), mode("ask"), mode("plan")],
            None,
        ),
        ("Plan again", vec![wait(), mode("plan")], Some("p1")),
        ("closed", vec![wait(), close("taskFinished"), wait()], None),
        (
            "discarded",
            vec![wait(), close("taskDiscarded"), wait()],
            None,
        ),
        ("another record", vec![wait(), other], Some("p1")),
    ];
    for (row, after, want) in rows {
        let mut tail = Tail::new();
        let start = [mode("plan"), message(), state("running"), planned("p1")];
        for (at, record) in start.into_iter().chain(after).enumerate() {
            let mut record = map(record);
            record.insert("seq".to_owned(), json!(at + 1));
            tail.apply(&record);
        }
        assert_eq!(tail.waiting_plan(), want, "{row}");
    }
}
