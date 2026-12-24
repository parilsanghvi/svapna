//! The label table from stored records, and beside it the flag and the failed commands (T-D2-01 to 06).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::Label::{
    Abandoned, Corrected, Discarded, Failed, NoSignal, PassedAfterRetry, PassedFirst, ReviewedClean,
};
use svapna_dream::{
    CorrectedBy, End, Evidence, Gate, GateRun, Label, Outcome, Review, TaskFacts, label,
};

use crate::lab::*;
use crate::nodes::PA;
use crate::rec::*;

type After = &'static [(&'static str, &'static str)];

const NOTHING: After = &[];
/// Brought back at `auto`.
const A: After = &[("B", "2026-12-14T09:00:05Z")];
/// Brought back from a review card.
const RB: After = &[("R", "2026-12-14T09:10:00Z"), ("B", "2026-12-14T09:10:05Z")];
const K: After = &[("K", "2026-12-14T09:10:00Z")];

/// How the task ended, its runs, what followed, and the label with `weakened` and `failedRuns`.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    After,
    Label,
    bool,
    u32,
);

/// Each row's task as it is read back from its records.
fn read_back(name: &str, records: &[(Value, Vec<Value>)]) -> BTreeMap<String, TaskFacts> {
    let pc = Pc::new(name);
    let chat = pc.chat(PA);
    for (n, (end, after)) in records.iter().enumerate() {
        pc.open(&chat, &tk(n + 1), STARTED, 1);
        pc.record(&chat, end.clone());
        for record in after {
            pc.record(&chat, record.clone());
        }
    }
    let facts = pc.facts(NOW);
    let tasks = facts.chats[0].tasks.clone().expect("whole records");
    tasks.into_iter().map(|t| (t.task.clone(), t)).collect()
}

fn records(n: usize, how: &str, runs: &str, after: After) -> (Value, Vec<Value>) {
    let id = tk(n + 1);
    let after = after
        .iter()
        .map(|(what, at)| after_record(what, &[&id], at));
    let after = after.collect();
    (end_record(&id, ENDED, how, runs, 20), after)
}

fn no_corrections() -> BTreeSet<CorrectedBy> {
    BTreeSet::new()
}

fn check(name: &str, rows: &[Row]) {
    let stored: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| records(n, row.1, row.2, row.3))
        .collect();
    let tasks = read_back(name, &stored);
    assert_eq!(tasks.len(), rows.len(), "{name}");
    for (n, (row, .., want, weakened, failed_runs)) in rows.iter().enumerate() {
        let got = label(&tasks[&tk(n + 1)], &no_corrections(), time(WC));
        let want = Outcome {
            label: *want,
            failed_runs: *failed_runs,
            weakened: *weakened,
        };
        assert_eq!(got, want, "{name}: row {row}");
    }
}

#[test]
fn t01_each_line_of_the_table() {
    check(
        "t01",
        &[
            ("a", "discarded", "", NOTHING, Discarded, false, 0),
            ("b", "abandoned", "", NOTHING, Abandoned, true, 0),
            ("c", "chatDeleted", "", NOTHING, Abandoned, false, 0),
            ("e", "agent", "P", K, NoSignal, false, 0),
            ("f", "agent", "P", A, PassedFirst, false, 0),
            ("g", "agent", "P", RB, PassedFirst, false, 0),
            ("h", "agent", "F P", A, PassedAfterRetry, false, 1),
            ("i", "agent", "F F P", A, PassedAfterRetry, false, 2),
            ("j", "user", "F", NOTHING, Failed, false, 1),
            ("k", "user", "F F F", NOTHING, Failed, false, 3),
            ("l", "agent", "", RB, ReviewedClean, true, 0),
            ("n", "agent", "", A, NoSignal, true, 0),
            ("o", "agent0", "", NOTHING, NoSignal, false, 0),
            ("p", "agent0", "F", NOTHING, NoSignal, false, 1),
            ("q", "harness", "", NOTHING, NoSignal, false, 0),
            ("r", "somebody", "P", A, NoSignal, false, 0),
        ],
    );
}

#[test]
fn t02_what_counts_as_a_passed_gate() {
    check(
        "t02",
        &[
            ("a", "agent", "J", A, NoSignal, false, 0),
            ("b", "agent", "J", RB, ReviewedClean, false, 0),
            ("c", "agent", "FJ J", RB, ReviewedClean, false, 1),
            ("d", "agent", "D", A, NoSignal, false, 0),
            ("e", "agent", "D", RB, NoSignal, false, 0),
            ("f", "agent", "PD", A, PassedFirst, false, 0),
            ("g", "agent", "F D", A, NoSignal, false, 1),
            ("h", "agent", "F PD", A, PassedAfterRetry, false, 1),
            ("i", "agent", "PU", A, PassedFirst, false, 0),
            ("j, stopped", "agent", "S P", A, PassedFirst, false, 0),
            ("j, cut off", "agent", "X P", A, PassedFirst, false, 0),
            ("j, cancelled", "agent", "C P", A, PassedFirst, false, 0),
            ("k", "agent", "S F X P", A, PassedAfterRetry, false, 1),
            ("l", "agent", "F", RB, NoSignal, false, 1),
            ("m, n", "user", "", RB, NoSignal, true, 0),
            ("o", "user", "C", NOTHING, NoSignal, false, 0),
            ("p", "user", "F C", NOTHING, Failed, false, 1),
            ("q", "user", "FJ", NOTHING, Failed, false, 1),
            ("r", "user", "P", NOTHING, NoSignal, false, 0),
            ("s", "user", "F P", NOTHING, NoSignal, false, 1),
            ("t", "user", "P F", NOTHING, Failed, false, 1),
            ("u", "agent", "P P", A, PassedFirst, false, 0),
            ("v, cut off", "agent", "X0", RB, NoSignal, false, 0),
            ("v, stopped", "agent", "S0", RB, NoSignal, false, 0),
        ],
    );
}

#[test]
fn t03_the_first_line_that_fits_wins() {
    use CorrectedBy::{OldLines, Undone, Words};
    let rows: [(&str, &str, &str, After, Option<CorrectedBy>, Label, u32); 15] = [
        ("1, 3", "discarded", "", NOTHING, Some(Words), Discarded, 0),
        ("2, 3", "abandoned", "", A, Some(Undone), Abandoned, 0),
        ("2, 4", "abandoned", "", K, None, Abandoned, 0),
        ("2, 7", "abandoned", "F", NOTHING, None, Abandoned, 1),
        ("2, 8", "abandoned", "", RB, None, Abandoned, 0),
        ("3, 4", "agent", "P", K, Some(Words), Corrected, 0),
        ("3, 6", "agent", "F P", A, Some(OldLines), Corrected, 1),
        ("3, 7", "user", "F", NOTHING, Some(Words), Corrected, 1),
        ("3, 8", "agent", "", RB, Some(Undone), Corrected, 0),
        ("3, 9", "agent", "", A, Some(Undone), Corrected, 0),
        (
            "3, 9 by svapna",
            "harness",
            "",
            NOTHING,
            Some(Words),
            Corrected,
            0,
        ),
        (
            "3, 9 by somebody",
            "somebody",
            "P",
            NOTHING,
            Some(Words),
            Corrected,
            0,
        ),
        ("4, 5", "agent", "P", K, None, NoSignal, 0),
        ("4, 6", "agent", "F P", K, None, NoSignal, 1),
        ("4, 7", "user", "F", K, None, NoSignal, 1),
    ];
    let stored: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| records(n, row.1, row.2, row.3))
        .collect();
    let tasks = read_back("t03", &stored);
    for (n, (lines, .., by, want, failed_runs)) in rows.iter().enumerate() {
        let corrections = by.iter().copied().collect();
        let got = label(&tasks[&tk(n + 1)], &corrections, time(WC));
        assert_eq!(
            (got.label, got.failed_runs),
            (*want, *failed_runs),
            "{lines}"
        );
    }
}

/// The nine lines once more, each on its own: every one that fits, in order.
fn lines_that_fit(task: &TaskFacts, corrected: bool) -> Vec<(u8, Label)> {
    let closes = time(WC);
    let (agent, user) = (task.end == End::Agent, task.end == End::User);
    let runs = &task.gate.runs;
    let failures = runs.iter().filter(|run| run.passed == Some(false)).count();
    let passed = runs.last().is_some_and(|run| run.checked);
    let last_failure = runs.iter().rposition(|run| run.passed == Some(false));
    let last_pass = runs.iter().rposition(|run| run.passed == Some(true));
    let answers: Vec<&Review> = task.reviews.iter().filter(|r| r.at < closes).collect();
    let kept = answers.last().is_some_and(|review| review.kept);
    let pressed = answers.last().is_some_and(|review| !review.kept);
    let back = task.brought.iter().any(|at| *at < closes);
    let no_gate = runs.iter().all(|run| !run.configured);
    let ended = matches!(task.end, End::Abandoned | End::ChatDeleted);
    let all = [
        (1, Discarded, task.end == End::Discarded),
        (2, Abandoned, ended),
        (3, Corrected, corrected),
        (4, NoSignal, kept),
        (5, PassedFirst, agent && passed && failures == 0),
        (6, PassedAfterRetry, agent && passed && failures > 0),
        (
            7,
            Failed,
            user && last_failure.is_some() && last_failure > last_pass,
        ),
        (8, ReviewedClean, agent && no_gate && pressed && back),
        (9, NoSignal, true),
    ];
    let fitting = all.into_iter().filter(|(.., fits)| *fits);
    fitting.map(|(line, label, _)| (line, label)).collect()
}

#[test]
fn t03_random_records_against_a_plain_table() {
    let run = |passed, checked, configured| GateRun {
        passed,
        checked,
        configured,
    };
    let runs = [
        run(Some(true), true, true),
        run(Some(false), false, true),
        run(Some(true), false, false),
        run(Some(false), false, false),
        run(Some(true), false, true),
        run(None, false, true),
    ];
    let ends = [
        End::Agent,
        End::Agent,
        End::User,
        End::Abandoned,
        End::Discarded,
        End::ChatDeleted,
        End::Other,
    ];
    let times = [ENDED, BEFORE_WC, WC, NOW];
    let mut draw = Draw::new(0x5eed_0203);
    let mut met = BTreeMap::<u8, u32>::new();
    for n in 0..5_000 {
        let mut made = task(TK1, ENDED);
        made.end = ends[draw.below(ends.len())];
        let count = draw.below(4);
        made.gate = Gate {
            runs: (0..count).map(|_| runs[draw.below(runs.len())]).collect(),
            failed_runs: 0,
            weakening: Some(false),
        };
        let failed = made.gate.runs.iter().filter(|r| r.passed == Some(false));
        made.gate.failed_runs = u32::try_from(failed.count()).expect("small");
        let mut at: Vec<_> = (0..draw.below(3))
            .map(|_| draw.below(times.len()))
            .collect();
        at.sort_unstable();
        let review = |at: usize, kept| Review {
            at: time(times[at]),
            kept,
        };
        made.reviews = at
            .iter()
            .map(|at| review(*at, draw.below(2) == 0))
            .collect();
        let brought = (0..draw.below(2)).map(|_| time(times[draw.below(times.len())]));
        made.brought = brought.collect();
        let corrected = draw.below(5) == 0;
        let corrections = corrected.then_some(CorrectedBy::Words);
        let got = label(&made, &corrections.into_iter().collect(), time(WC));
        let fits = lines_that_fit(&made, corrected);
        assert_eq!(got.label, fits[0].1, "case {n}: {made:?}");
        let lines: Vec<u8> = fits.iter().map(|(line, _)| *line).collect();
        for (one, other) in [(5, 8), (6, 7), (7, 8)] {
            let both = lines.contains(&one) && lines.contains(&other);
            assert!(!both, "case {n}: {one} and {other}: {made:?}");
        }
        *met.entry(lines[0]).or_default() += 1;
    }
    assert_eq!(met.len(), 9, "each line was met: {met:?}");
}

#[test]
fn t04_bring_back_means_pressed_and_done() {
    let rows: [(&str, After, Label); 10] = [
        (
            "a",
            &[
                ("K", "2026-12-14T09:10:00Z"),
                ("R", "2026-12-15T10:00:00Z"),
                ("B", "2026-12-15T10:00:05Z"),
            ],
            ReviewedClean,
        ),
        (
            "b",
            &[("R", "2026-12-14T09:10:00Z"), ("H", "2026-12-14T09:10:05Z")],
            NoSignal,
        ),
        (
            "c",
            &[
                ("R", "2026-12-14T09:10:00Z"),
                ("H", "2026-12-14T09:10:05Z"),
                ("B", "2026-12-16T09:00:00Z"),
            ],
            ReviewedClean,
        ),
        (
            "d",
            &[
                ("R", "2026-12-14T09:10:00Z"),
                ("H", "2026-12-14T09:10:05Z"),
                ("K", "2026-12-16T09:00:00Z"),
            ],
            NoSignal,
        ),
        ("e", A, NoSignal),
        (
            "h",
            &[
                ("K", "2026-12-14T09:10:00Z"),
                ("R", "2026-12-17T19:00:00Z"),
                ("B", "2026-12-17T19:00:05Z"),
            ],
            NoSignal,
        ),
        (
            "i",
            &[
                ("R", "2026-12-17T18:00:00Z"),
                ("H", "2026-12-17T18:00:05Z"),
                ("B", "2026-12-17T19:00:00Z"),
            ],
            NoSignal,
        ),
        (
            "j",
            &[
                ("R", "2026-12-15T10:00:00Z"),
                ("B", "2026-12-15T10:00:05Z"),
                ("K", "2026-12-16T09:00:00Z"),
            ],
            NoSignal,
        ),
        (
            "the last second",
            &[("R", BEFORE_WC), ("B", BEFORE_WC)],
            ReviewedClean,
        ),
        ("the window's end", &[("R", WC), ("B", WC)], NoSignal),
    ];
    let mut stored: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| records(n, "agent", "", row.1))
        .collect();
    let row_k = stored.len();
    stored.push(records(
        row_k,
        "agent",
        "P",
        &[("K", "2026-12-17T19:00:00Z")],
    ));
    let tasks = read_back("t04", &stored);
    for (n, (row, _, want)) in rows.iter().enumerate() {
        let got = label(&tasks[&tk(n + 1)], &no_corrections(), time(WC));
        assert_eq!(got.label, *want, "row {row}");
    }
    let late = label(&tasks[&tk(row_k + 1)], &no_corrections(), time(WC));
    assert_eq!(late.label, PassedFirst, "row k");
}

#[test]
fn t04_a_card_with_two_tasks() {
    let one = "2026-12-14T09:10:00Z";
    for (row, named, want) in [
        ("f", vec![tk(1), tk(2)], [ReviewedClean, ReviewedClean]),
        ("g", vec![tk(2)], [NoSignal, ReviewedClean]),
    ] {
        let named: Vec<&str> = named.iter().map(String::as_str).collect();
        let (first, _) = records(0, "agent", "", NOTHING);
        let (second, _) = records(1, "agent", "", NOTHING);
        let after = ["R", "B"].map(|what| after_record(what, &named, one));
        let tasks = read_back("t04two", &[(first, Vec::new()), (second, after.into())]);
        let got = [1, 2].map(|n| label(&tasks[&tk(n)], &no_corrections(), time(WC)).label);
        assert_eq!(got, want, "row {row}");
    }
}

#[test]
fn t05_the_flag_stands_beside_the_label() {
    let shapes: [(&str, &str, &str, After, Label); 4] = [
        ("agent P", "agent", "P", A, PassedFirst),
        ("agent F P", "agent", "F P", A, PassedAfterRetry),
        ("user F", "user", "F", NOTHING, Failed),
        ("agent, no run", "agent", "", RB, ReviewedClean),
    ];
    let flag = |flag: &str| Some(json!({ "flag": flag, "raisesFloor": false, "causes": [] }));
    let flags: [(&str, Option<Value>, bool, bool); 8] = [
        ("weakening", flag("weakening"), true, true),
        ("adding", flag("adding"), true, false),
        ("none", flag("none"), true, false),
        ("null", Some(Value::Null), true, true),
        ("no field", None, true, true),
        ("null, no commit", Some(Value::Null), false, false),
        ("no field, no commit", None, false, false),
        ("weakening, no commit", flag("weakening"), false, true),
    ];
    let mut stored = Vec::new();
    let mut wanted = Vec::new();
    for (shape, how, runs, after, want) in shapes {
        for (name, surface, commit, weakened) in &flags {
            let (mut end, after) = records(stored.len(), how, runs, after);
            let gate = end["gate"].as_object_mut().expect("a gate");
            match surface {
                Some(surface) => gate.insert("surface".to_owned(), surface.clone()),
                None => gate.remove("surface"),
            };
            if !commit {
                end["commit"] = Value::Null;
            }
            stored.push((end, after));
            wanted.push((format!("{shape}, {name}"), want, *weakened));
        }
    }
    let tasks = read_back("t05", &stored);
    for (n, (what, want, weakened)) in wanted.iter().enumerate() {
        let got = label(&tasks[&tk(n + 1)], &no_corrections(), time(WC));
        assert_eq!((got.label, got.weakened), (*want, *weakened), "{what}");
    }
}

#[test]
fn t06_failed_commands_are_counted_and_change_nothing() {
    let (pc, ch1, _) = Pc::tl("t06", "agent", "P");
    let (second, third, fourth) = (tk(2), tk(3), tk(4));
    for id in [&second, &third, &fourth] {
        pc.task(
            &ch1,
            id,
            "2026-12-14T09:30:00Z",
            "2026-12-14T09:40:00Z",
            "agent",
            "P",
        );
    }
    for code in [Some(0), Some(1), Some(0), Some(3), Some(128), None, None] {
        pc.shell(&ch1, TK1, code, "a line");
    }
    pc.shell(&ch1, TK1, Some(-1_073_741_510), "ended by Windows");
    let check = json!({ "type": "gateCheck", "taskId": TK1, "run": 1, "layer": "tests", "name": "unit", "outcome": "failed", "exitCode": 1 });
    pc.log(&ch1, check);
    let started =
        json!({ "type": "started", "callId": tk(8_005), "tempName": "x", "folder": "C:\\work" });
    pc.log(&ch1, started);
    for _ in 0..2 {
        pc.shell(&ch1, &second, Some(1), "a line");
    }
    pc.shell(&ch1, &third, Some(0), "[exit code 9, 1.0 s]");
    for _ in 0..50 {
        pc.shell(&ch1, &fourth, Some(2), "a line");
    }
    let facts = pc.facts(NOW);
    let live = night_of(&facts, &all_read(&facts), &Evidence::default());
    for (id, want) in [
        (TK1, 4),
        (second.as_str(), 2),
        (third.as_str(), 0),
        (fourth.as_str(), 50),
    ] {
        let want = (PassedFirst, 0, false, Some(want));
        assert_eq!(label_event(&live, id), Some(want), "{id}");
    }
    pc.delete(&ch1, "2026-12-17T21:00:00Z");
    let gone = pc.night(NOW);
    assert_eq!(label_event(&gone, TK1), Some((NoSignal, 0, false, None)));
}
