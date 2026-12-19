//! The task's runs, and what a close says of them (E1, E2, P1, P2, D5, Z13, Z18): T-O3-58, 87 and 88.

use serde_json::{Map, Value, json};
use svapna_agent::gate::{GateBook, GatePass, mirror, task_gate};

fn object(v: &Value) -> Map<String, Value> {
    v.as_object().expect("a record").clone()
}

fn started(task: &str, run: usize, retries: i64) -> Map<String, Value> {
    object(&json!({
        "type": "gateStarted", "taskId": task, "run": run, "callId": "c",
        "configHash": "h", "gateRetries": retries, "escalation": "ask",
        "startedAt": format!("2026-12-19T00:00:{run:02}Z"),
    }))
}

fn layers(run: usize, result: &str) -> Value {
    match result {
        "cutOff" => json!([]),
        _ => json!([{ "layer": "tests", "state": result, "checks": [
            { "name": format!("r{run}"), "result": result, "durationMs": run },
        ] }]),
    }
}

fn finished(task: &str, run: usize, result: &str) -> Map<String, Value> {
    let mut r = object(&json!({
        "type": "gateFinished", "taskId": task, "run": run, "result": result,
        "layers": layers(run, result),
    }));
    if result == "failed" {
        r.insert(
            "failed".to_owned(),
            json!({ "layer": "tests", "name": format!("r{run}") }),
        );
    }
    r
}

fn book(results: &[&str]) -> GateBook {
    let mut book = GateBook::default();
    for (i, result) in results.iter().enumerate() {
        book.apply(&started("t", i + 1, 2));
        book.apply(&finished("t", i + 1, result));
    }
    book
}

/// T-O3-88 (P1, P2, Z13, Z18): what `taskFinished.gate` says over each run list, closed by its last passed run or by the user.
#[test]
fn t88_task_gate() {
    type Row = (
        &'static [&'static str],
        bool,
        Option<(u32, u32, &'static str, usize)>,
    );
    let rows: [Row; 13] = [
        (&[], false, None),
        (&["passed"], true, Some((1, 0, "passed", 1))),
        (&["failed", "passed"], true, Some((2, 1, "passed", 2))),
        (&["failed"], false, Some((1, 1, "failed", 1))),
        (&["passed"], false, None),
        (&["failed", "passed"], false, Some((1, 1, "failed", 1))),
        (&["stopped", "cutOff"], false, None),
        (&["cancelled"], false, None),
        (&["failed", "stopped"], false, Some((1, 1, "failed", 1))),
        (
            &["failed", "failed", "cutOff"],
            false,
            Some((2, 2, "failed", 2)),
        ),
        (&["passed", "passed"], true, Some((1, 0, "passed", 2))),
        (
            &["failed", "passed", "passed"],
            true,
            Some((2, 1, "passed", 3)),
        ),
        (
            &["stopped", "cutOff", "passed"],
            true,
            Some((1, 0, "passed", 3)),
        ),
    ];
    for (results, closes, want) in rows {
        let book = book(results);
        let pass = closes.then(|| GatePass {
            run: u32::try_from(results.len()).expect("small"),
            ..GatePass::default()
        });
        let got = task_gate(&book, "t", pass.as_ref()).map(|g| json!(g));
        let want = want.map(|(runs, failed, last, of)| {
            json!({
                "runs": runs, "failedRuns": failed, "last": last,
                "layers": layers(of, last), "changedByChecks": [], "surface": null,
            })
        });
        assert_eq!(got, want, "{results:?}, closed by a pass: {closes}");
    }
    assert_eq!(task_gate(&book(&["failed"]), "other", None), None);
}

/// T-O3-87 (D5, D6): the mirror lists every ended run, `ran` needs a passed or failed one, and it holds these keys only.
#[test]
fn t87_the_mirror() {
    assert_eq!(mirror(&book(&[]), "t", None), json!({ "ran": false }));
    let m = mirror(&book(&["failed", "stopped", "cutOff"]), "t", None);
    let keys: Vec<&str> = m
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut want = [
        "ran",
        "runs",
        "failedRuns",
        "allowance",
        "changedByChecks",
        "surface",
        "testFilesAtStart",
        "cardAnswers",
    ];
    want.sort_unstable();
    let mut got = keys.clone();
    got.sort_unstable();
    assert_eq!(got, want);
    assert_eq!(
        m["runs"],
        json!([
            {
                "run": 1, "result": "failed", "startedAt": "2026-12-19T00:00:01Z",
                "layers": layers(1, "failed"), "failed": { "layer": "tests", "name": "r1" },
            },
            {
                "run": 2, "result": "stopped", "startedAt": "2026-12-19T00:00:02Z",
                "layers": layers(2, "stopped"),
            },
            { "run": 3, "result": "cutOff", "startedAt": "2026-12-19T00:00:03Z", "layers": [] },
        ])
    );
    for (results, ran) in [
        (&["stopped"][..], false),
        (&["cutOff", "cancelled"], false),
        (&["stopped", "passed"], true),
        (&["failed"], true),
    ] {
        assert_eq!(mirror(&book(results), "t", None)["ran"], ran, "{results:?}");
    }
}

/// T-O3-58 (R5, E1, E2, D2): over 2,000 random record orders with other records and tasks between, the book's counts match a plain count of the records after every one.
#[test]
fn t58_random_records() {
    const RESULTS: [&str; 5] = ["passed", "failed", "stopped", "cutOff", "cancelled"];
    let mut seed: u64 = 0x0301_2026_1219_0058;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) % n
    };
    for case in 0..2_000 {
        let mut live = GateBook::default();
        let mut records = Vec::new();
        let (mut task, mut runs, mut failed, mut knob) = (0_u64, 0_usize, 0_u32, None);
        for _ in 0..next(30) {
            if next(6) == 0 {
                task += 1;
                (runs, failed, knob) = (0, 0, None);
            }
            let name = format!("t{task}");
            let mut step = vec![object(&json!({ "type": "messageEnded", "run": 99 }))];
            if next(3) > 0 {
                runs += 1;
                let retries = i64::try_from(next(6)).expect("small");
                knob = Some(retries);
                step.push(started(&name, runs, retries));
                let result = RESULTS[usize::try_from(next(5)).expect("small")];
                step.push(finished(&name, runs, result));
                failed += u32::from(result == "failed");
            }
            for record in step {
                live.apply(&record);
                records.push(record);
            }
            assert_eq!(live.failed_runs(&name), failed, "case {case}");
            assert_eq!(live.allowance(&name), knob, "case {case}");
            assert_eq!(live.next_run(&name) as usize, runs + 1, "case {case}");
            let mut rebuilt = GateBook::default();
            for record in &records {
                rebuilt.apply(record);
            }
            assert_eq!(rebuilt, live, "case {case}");
        }
    }
}
