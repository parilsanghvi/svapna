//! Paril's 7 Dec calculator chat as CBFIX (CB-A1): every record kept, every text replaced by same-length filler, run commands shown as `CMD-<seq>`; T-CB-17 [U] and its [S] guard, T-CB-18 [U].

use serde_json::{Value, json};

use crate::support::*;

const MESSAGES: &str = include_str!("../fixtures/calc7/messages.jsonl");

fn records() -> Vec<Value> {
    MESSAGES
        .lines()
        .map(|l| serde_json::from_str(l).expect("record"))
        .collect()
}

fn chat(upto: usize) -> Chat {
    let mut c = Chat::default();
    c.records = records().into_iter().take(upto).collect();
    c
}

/// Task 1's ten stubs as (the value's key, the stub).
fn task_one() -> Vec<(String, Value)> {
    let mut want: Vec<(String, Value)> = [
        "wrote src/rational.js (234 lines)",
        "wrote src/parser.js (223 lines)",
        "wrote src/calculator.js (399 lines)",
        "wrote src/openapi.js (567 lines)",
        "wrote src/docs-html.js (154 lines)",
        "wrote src/server.js (197 lines)",
        "wrote test/calculator.test.js (298 lines)",
        "wrote README.md (136 lines)",
    ]
    .iter()
    .map(|d| ("content".to_owned(), json!(argstub(d))))
    .collect();
    want.push((
        "error".to_owned(),
        json!(resstub("ran CMD-88 (exit 1, 3.8 s)")),
    ));
    want.push((
        "output".to_owned(),
        json!(resstub("ran CMD-116 (exit 0, 2.3 s)")),
    ));
    want
}

/// DIFF holds exactly `want`, each at a value of its key.
fn check(changes: &[Change], mut want: Vec<(String, Value)>) {
    let mut got: Vec<(String, Value)> = changes
        .iter()
        .map(|x| {
            let key = x.path.rsplit('.').next().unwrap_or_default().to_owned();
            (key, x.new.clone())
        })
        .collect();
    let order = |a: &(String, Value), b: &(String, Value)| {
        (&a.0, a.1.to_string()).cmp(&(&b.0, b.1.to_string()))
    };
    got.sort_by(order);
    want.sort_by(order);
    assert_eq!(got, want);
}

fn est(contents: &[Value]) -> usize {
    json_len(&json!(contents)).div_ceil(3)
}

/// T-CB-17 [U] (CB-A1, CB2 to CB5, CB-A3, H6): task 2's first request stubs exactly the 8 long contents and 2 long results of task 1; the history shrinks by exactly the bytes replaced.
#[test]
fn t17_task_two_first_request() {
    let c = chat(128);
    assert_eq!(c.records[127]["type"], "userMessage");
    let sent = c.contents(128);
    let full = c.full();
    let changes = diff(&full, &sent);
    check(&changes, task_one());
    let mut lens: Vec<usize> = changes
        .iter()
        .filter(|x| x.path.ends_with(".functionCall.args.content"))
        .map(|x| x.old.as_str().map_or(0, str::len))
        .collect();
    lens.sort_unstable();
    assert_eq!(
        lens,
        [4303, 5617, 5910, 6136, 6563, 10_582, 11_000, 19_448]
    );
    let dropped: usize = changes
        .iter()
        .map(|x| json_len(&x.old) - json_len(&x.new))
        .sum();
    assert_eq!(json_len(&json!(full)) - json_len(&json!(sent)), dropped);
    println!(
        "T-CB-17: history EST {} as sent, {} as FULL",
        est(&sent),
        est(&full)
    );
}

/// T-CB-18 [U] (CB7, CB1, CB3, CH2): continued, task 2 is sent in full; closed by Mark done, its long content and 4 long results are stubbed at task 3, the `closed` note in full and no handoff note.
#[test]
fn t18_continued_then_closed() {
    let mut c = chat(171);
    assert_eq!(c.records.len(), 171);
    c.user("t2", "USER-3");
    check(&diff(&c.full(), &c.contents(128)), task_one());
    let mut c = chat(171);
    c.state("t2", "finished");
    c.note("t2", Some("closed"), CLOSED_NOTE);
    let s3 = c.user("t3", "USER-3");
    let sent = c.contents(s3);
    let mut want = task_one();
    want.push((
        "content".to_owned(),
        json!(argstub("wrote src/ui-html.js (961 lines)")),
    ));
    for d in [
        "read src/server.js (197 lines)",
        "read test/calculator.test.js (114 lines)",
        "edited test/calculator.test.js (+27 −5 lines)",
        "ran CMD-165 (exit 0, 2.6 s)",
    ] {
        want.push(("output".to_owned(), json!(resstub(d))));
    }
    check(&diff(&c.full(), &sent), want);
    let text = serde_json::to_string(&sent).expect("json");
    assert!(text.contains(&serde_json::to_string(CLOSED_NOTE).expect("json")));
    assert!(!text.contains("The previous task is finished"), "CH2");
}

/// T-CB-17 [S] guard: CBFIX holds no text from the original chat, only filler, fake signatures and `CMD-<seq>` displays.
#[test]
fn t17s_fixture_holds_no_text() {
    let filler = |v: &Value| v.as_str().is_none_or(|s| s.chars().all(|ch| ch == 'x'));
    let all = records();
    assert_eq!(all.len(), 171);
    for r in &all {
        let seq = &r["seq"];
        for key in [
            "content",
            "command",
            "oldString",
            "newString",
            "description",
            "summary",
        ] {
            assert!(filler(&r["args"][key]), "{seq} args.{key}");
        }
        for v in [
            &r["modelCopy"]["output"],
            &r["modelCopy"]["message"],
            &r["summary"],
            &r["description"],
            &r["alwaysAllow"],
            &r["message"],
            &r["taskRecord"]["summary"],
        ] {
            assert!(filler(v), "{seq}");
        }
        for v in r["spans"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| &s["text"])
            .chain(r["reasons"].as_array().into_iter().flatten())
        {
            assert!(filler(v), "{seq}");
        }
        if let Some(s) = r["provider"]["thoughtSignature"].as_str() {
            assert!(s.chars().all(|ch| ch == 'A' || ch == '='), "{seq}");
        }
        if r["type"] == "toolResult" && r["name"] == "run_shell" {
            let d = r["display"].as_str().unwrap_or_default();
            assert!(d.starts_with("ran CMD-"), "{seq}: {d}");
        }
        if r["type"] == "initGitOffered" {
            assert_eq!(r["folder"], "FOLDER");
        }
    }
}
