//! The task's runs, and what a close says of them (E1 to E3, E9, P1, P2, D5, Z13, Z18): T-O3-27, 58, 87 and 88.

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
                knob = u32::try_from(retries).ok();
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

fn card(task: &str, id: &str) -> Map<String, Value> {
    object(&json!({
        "type": "gateCard", "taskId": task, "cardId": id, "failedRuns": 1, "allowance": 0,
    }))
}

fn answered(id: &str, answer: &str) -> Map<String, Value> {
    object(&json!({
        "type": "gateCardAnswered", "cardId": id, "answer": answer, "at": "2026-12-19T00:01:00Z",
    }))
}

/// T-O3-27 (E1 to E3, O3-Q1): the failed run that shows the card, for each `gateRetries` with and without tries, other ends between.
#[test]
fn t27_which_failure_escalates() {
    for retries in 0..=10_i64 {
        for tries in 0..=3_u32 {
            let mut book = GateBook::default();
            let allowed = u32::try_from(retries).expect("small") + tries;
            let (mut run, mut failed) = (0, 0);
            for n in 0..tries {
                run += 1;
                failed += 1;
                book.apply(&started("t", run, retries));
                book.apply(&finished("t", run, "failed"));
                let id = format!("c{n}");
                book.apply(&card("t", &id));
                assert_eq!(book.pending_card(), Some(("t", id.as_str())));
                book.apply(&answered(&id, "tryAgain"));
                book.apply(&answered(&id, "tryAgain"));
                assert_eq!(book.pending_card(), None);
            }
            while failed <= allowed {
                for other in ["stopped", "cutOff", "cancelled", "passed"] {
                    run += 1;
                    book.apply(&started("t", run, retries));
                    book.apply(&finished("t", run, other));
                    assert!(!book.card_due("t"), "{retries}+{tries}: {other}");
                }
                run += 1;
                failed += 1;
                book.apply(&started("t", run, retries));
                assert!(!book.card_due("t"), "an open run");
                book.apply(&finished("t", run, "failed"));
                let row = format!("{retries}+{tries}: failure {failed}");
                assert_eq!(book.failed_runs("t"), failed, "{row}");
                assert_eq!(book.allowance("t"), Some(allowed), "{row}");
                assert_eq!(book.card_due("t"), failed > allowed, "{row}");
            }
            assert!(!book.card_due("other"));
        }
    }
}

/// T-O3-27, 58 (E1 to E3, E6, E8, E9, R5): over 2,000 random tasks with cards, answers, messages and changed knobs, the allowance, the pending card and the due card match a plain model, live and rebuilt.
#[test]
fn t27_random_cards() {
    const RESULTS: [&str; 6] = [
        "failed",
        "failed",
        "failed",
        "stopped",
        "cutOff",
        "cancelled",
    ];
    const ANSWERS: [&str; 3] = ["tryAgain", "keepWorking", "markDone"];
    let mut seed: u64 = 0x0301_2026_1219_0027;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from((seed >> 20) % n as u64).expect("small")
    };
    let mut cards_seen = 0;
    for case in 0..2_000 {
        let mut live = GateBook::default();
        let mut records = Vec::new();
        let (mut run, mut failed, mut tries, mut knob) = (0, 0, 0, 0);
        let (mut due, mut pending) = (false, None::<String>);
        for step in 0..next(40) {
            let mut stored = Vec::new();
            if due && next(4) > 0 {
                let id = format!("c{step}");
                stored.push(card("t", &id));
                (due, pending) = (false, Some(id));
                cards_seen += 1;
            } else if let Some(id) = pending.take_if(|_| next(3) > 0) {
                let answer = ANSWERS[next(3)];
                stored.push(answered(&id, answer));
                tries += u32::from(answer == "tryAgain");
            } else if next(4) == 0 {
                stored.push(object(&json!({ "type": "userMessage" })));
                due = false;
            } else {
                run += 1;
                knob = u32::try_from(next(4)).expect("small");
                let result = RESULTS[next(6)];
                stored.push(started("t", run, i64::from(knob)));
                stored.push(finished("t", run, result));
                failed += u32::from(result == "failed");
                due = result == "failed" && failed > knob + tries;
                pending = None;
            }
            for record in stored {
                live.apply(&record);
                records.push(record);
            }
            let mut rebuilt = GateBook::default();
            for record in &records {
                rebuilt.apply(record);
            }
            for book in [&live, &rebuilt] {
                assert_eq!(book.failed_runs("t"), failed, "case {case}");
                let allowance = (run > 0).then_some(knob + tries);
                assert_eq!(book.allowance("t"), allowance, "case {case}");
                assert_eq!(book.card_due("t"), due, "case {case}: {records:#?}");
                let want = pending.as_deref().map(|id| ("t", id));
                assert_eq!(book.pending_card(), want, "case {case}");
            }
            assert_eq!(rebuilt, live, "case {case}");
        }
    }
    assert!(cards_seen > 1_000, "{cards_seen}");
}
