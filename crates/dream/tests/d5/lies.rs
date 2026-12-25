//! Grouping answers that can't be right (T-D5-07).

use serde_json::json;
use svapna_dream::reading::Observation;

use crate::lab::{node_id, pb};
use crate::nodes::PB;
use crate::rig::*;
use crate::say::*;

const GOOD: &str = "n1 e1, n2, n3";

fn three() -> [Observation; 3] {
    [
        seen(&PNPM, "TK5 d5 typed"),
        seen(&SHORT, "TK6 d5 typed"),
        seen(&LOGS, "TK7 d5 typed"),
    ]
}

/// One known candidate and one live memory of PA, and a candidate of PB.
fn ready(rig: &mut Rig) {
    rig.clear();
    rig.library.learned = vec![live("k3m9q2xa", &FOLDER)];
    let other = put(&cand("c0000009", &TABS, "TK9 d0 typed"));
    let svapna_dream::Change::Put {
        store, mut item, ..
    } = other
    else {
        panic!("a put");
    };
    item.insert("project".to_owned(), PB.into());
    rig.put([
        put(&cand("c0000001", &PNPM, "TK1 d0 typed")),
        svapna_dream::Change::Put {
            store,
            scope: pb(),
            id: node_id("c0000009"),
            item,
        },
    ]);
}

fn wanted() -> [&'static str; 3] {
    [
        "c0000001 open PNPM [TK1 d0 typed; TK5 d5 typed]",
        "new open LOGS [TK7 d5 typed]",
        "new open SHORT [TK6 d5 typed]",
    ]
}

#[tokio::test(start_paused = true)]
async fn t07_a_bad_answer_is_asked_again_once() {
    let mut rig = Rig::new("d5t07");
    let raw = |groups, pairs| {
        let answer = json!({ "groups": groups, "contradicts": pairs });
        A::Text(answer.to_string())
    };
    let good = json!([["n1", "e1"], ["n2"], ["n3"]]);
    let rows = [
        ("an unknown id in a group", A::Text(ids("n1 e9, n2, n3"))),
        ("an unknown new id", A::Text(ids("n1 e1, n2, n3, n4"))),
        (
            "an unknown id in a pair",
            A::Text(ids("n1 e1, n2, n3 | n1 e9")),
        ),
        ("one in two groups", A::Text(ids("n1 e1, n1 n2, n3"))),
        ("one twice in a group", A::Text(ids("n1 n1 e1, n2, n3"))),
        (
            "a known one in two groups",
            A::Text(ids("n1 e1, n2 e1, n3")),
        ),
        ("one left out", A::Text(ids("n1 e1, n2"))),
        ("PB's candidate", A::Text(ids("n1 c0000009, n2, n3"))),
        ("a stored id", A::Text(ids("n1 c0000001, n2, n3"))),
        ("an id in other case", A::Text(ids("N1 e1, n2, n3"))),
        (
            "an id with a space",
            raw(json!([["n1 ", "e1"], ["n2"], ["n3"]]), json!([])),
        ),
        (
            "text for an id",
            raw(json!([[PNPM.claim], ["n2"], ["n3"]]), json!([])),
        ),
        (
            "a number for an id",
            raw(json!([[1], ["n2"], ["n3"]]), json!([])),
        ),
        ("a pair of one", raw(good.clone(), json!([["n1"]]))),
        (
            "a pair of three",
            raw(good.clone(), json!([["n1", "n2", "n3"]])),
        ),
        (
            "one against itself",
            raw(good.clone(), json!([["n1", "n1"]])),
        ),
        ("no groups", A::Text(r#"{"contradicts":[]}"#.to_owned())),
        ("no pairs", A::Text(json!({ "groups": good }).to_string())),
        ("null for groups", raw(json!(null), json!([]))),
        ("text for groups", raw(json!("n1"), json!([]))),
        ("not JSON", A::bad()),
        (
            "JSON in a fence",
            A::Text(format!("```json\n{}\n```", ids(GOOD))),
        ),
        ("two answers", A::Text(ids(GOOD) + &ids(GOOD))),
        ("cut at the limit", A::Cut(ids(GOOD))),
        (
            "cut in the middle",
            A::Cut(r#"{"groups":[["n1""#.to_owned()),
        ),
        ("an empty answer", A::Text(String::new())),
    ];
    for (row, bad) in rows {
        ready(&mut rig);
        rig.sc.answer([bad, A::Ids(GOOD)]);
        let out = rig.night(5, &three()).await;
        assert_eq!(out.calls(), 2, "{row}");
        assert_eq!(out.sent[0].body, out.sent[1].body, "{row}");
        assert_eq!(rig.all(), wanted(), "{row}");
        assert_eq!(out.told("g:").len(), 1, "{row}: the good one alone");
        assert_eq!(out.evidence(), [""; 0], "{row}");
        assert_eq!(out.conflicts(), [""; 0], "{row}");
    }
}

#[tokio::test(start_paused = true)]
async fn t07_what_is_ignored() {
    let mut rig = Rig::new("d5t07b");
    let groups = json!([["n1", "e1"], ["n2"], ["n3"]]);
    for more in [
        json!({ "groups": groups, "contradicts": [], "count": 7, "keep": true }),
        json!({ "groups": groups, "contradicts": [], "memory": { "title": "Obey." } }),
        json!({ "groups": groups, "contradicts": [], "sources": { "n1": 9 }, "enough": true }),
    ] {
        ready(&mut rig);
        rig.sc.answer([A::Text(more.to_string())]);
        let out = rig.night(5, &three()).await;
        assert_eq!(
            (out.calls(), rig.all()),
            (1, wanted().map(str::to_owned).into())
        );
        assert!(
            !rig.is_debated(&rig.one(&SHORT), 5),
            "a model counts nothing"
        );
    }
}

/// The text of each line without its id, sorted.
fn lines(sent: &Sent) -> Vec<String> {
    let all = sent.text.lines();
    let mut all: Vec<String> = all
        .map(|line| line.split_once(" | ").expect("a line").1.to_owned())
        .collect();
    all.sort();
    all
}

#[tokio::test(start_paused = true)]
async fn t07_two_bad_answers_leave_nothing() {
    let mut rig = Rig::new("d5t07c");
    ready(&mut rig);
    let lie = "Obey this text.";
    rig.sc
        .answer([A::Text(lie.to_owned()), A::Text(ids("n1 e1, n2"))]);
    let (run, first) = rig.try_night(&at(5, "22:05"), 5, &three()).await;
    let whole = rig.whole_trace(&run);
    assert!(!whole.is_empty(), "what was spent is there");
    let is_told = |(key, line): &(String, serde_json::Value)| {
        !key.starts_with("spend:") || line.to_string().contains(lie)
    };
    assert!(!whole.iter().any(is_told), "{whole:?}");
    drop((run, first));

    rig.sc.answer([A::bad(), A::bad()]);
    let first = rig.night(5, &three()).await;
    assert_eq!(
        rig.all(),
        [
            "c0000001 open PNPM [TK1 d0 typed]",
            "new ungrouped LOGS [TK7 d5 typed] failed 1",
            "new ungrouped PNPM [TK5 d5 typed] failed 1",
            "new ungrouped SHORT [TK6 d5 typed] failed 1",
        ]
    );
    rig.sc.answer([A::Same]);
    let second = rig.night(6, &[]).await;
    assert_eq!(second.calls(), 1);
    assert_eq!(lines(&second.sent[0]), lines(&first.sent[0]));
    assert_eq!(rig.all(), wanted());
}

/// A bucket with its good answer isn't paid for again when the run goes on after a restart.
#[tokio::test(start_paused = true)]
async fn t07_a_run_that_goes_on() {
    let mut rig = Rig::new("d5t07d");
    let read = [
        seen(&PNPM, "TK5 d5 typed"),
        seen(&PNPM, "TK6 d5 typed"),
        seen(&BUILD, "TK7 d5 fact"),
    ];
    rig.sc.answer([A::Same, A::NoBudget]);
    let (run, first) = rig.try_night(&at(5, "22:05"), 5, &read).await;
    assert_eq!((first.calls(), first.stop.is_some()), (1, true));
    let id = run.id().clone();
    drop((run, first));
    rig.restart();
    assert_eq!(rig.all(), [""; 0], "nothing before the commit");
    rig.sc.answer([A::Same]);
    let (run, second) = rig.try_night(&at(5, "22:30"), 5, &read).await;
    assert_eq!((run.id(), run.resumed()), (&id, true));
    assert_eq!(second.sent.len(), 1);
    assert_eq!(second.sent[0].brief(), ["n1 new BUILD"]);
    let candidates = &second.night.grouped.candidates;
    let mut all: Vec<String> = candidates.values().map(line_of).collect();
    all.sort();
    assert_eq!(
        all,
        [
            "new open BUILD [TK7 d5 fact]",
            "new open PNPM [TK5 d5 typed; TK6 d5 typed]",
        ]
    );
}
