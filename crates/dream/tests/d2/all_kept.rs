//! LA8: a bring-back that wrote nothing, because the user kept their own version of every file, earns no reward (T-D2-79).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::Label::{
    Corrected, Failed, NoSignal, PassedAfterRetry, PassedFirst, ReviewedClean,
};
use svapna_dream::{
    CorrectedBy, Days, Evidence, Label, LedgerState, SeenTask, finalize, provisional,
};

use crate::lab::*;
use crate::nodes::PA;
use crate::rec::*;

const AT: &str = "2026-12-14T09:10:05Z";

/// TK1 and TK2 were seen, the window of both closes on the 17th, and TK1 has these corrections.
fn state(corrections: &[CorrectedBy]) -> LedgerState {
    let worked = days(&["2026-12-15", "2026-12-16", "2026-12-17"]);
    let seen = |corrections: &[CorrectedBy]| SeenTask {
        project: prj(PA),
        started: STARTED.to_owned(),
        ended: day("2026-12-14"),
        corrections: corrections.iter().copied().collect::<BTreeSet<_>>(),
    };
    LedgerState {
        tasks: BTreeMap::from([
            (TK1.to_owned(), seen(corrections)),
            (TK2.to_owned(), seen(&[])),
        ]),
        days: BTreeMap::from([(prj(PA), Days(worked))]),
        ..LedgerState::default()
    }
}

/// What the night and `provisional` say of these tasks; the two must agree, and nobody is corrected by it.
fn labels(pc: &Pc, state: &LedgerState, tasks: &[&str], what: &str) -> Vec<(Label, u32)> {
    pc.clock.set(NOW);
    let facts = svapna_dream::Facts::read(&pc.reopened(), state, &*pc.clock).expect("facts");
    let evidence = Evidence {
        looked: tasks
            .iter()
            .map(|id| ((*id).to_owned(), time(NOW)))
            .collect(),
        ..Evidence::default()
    };
    let events = finalize(state, &facts, &evidence, &all_read(&facts), &*pc.clock);
    assert_eq!(only_kind(&events, "correction"), [""; 0], "{what}");
    let of = |id: &&str| {
        let (label, failed_runs, ..) = label_event(&events, id).expect("a label");
        let so_far = provisional(state, &facts, &*pc.clock, id).expect("a task");
        assert_eq!((so_far.label, so_far.is_final), (label, false), "{what}");
        (label, failed_runs)
    };
    tasks.iter().map(of).collect()
}

fn brought(tasks: &[&str], at: &str, fields: &Value) -> Value {
    let mut record = after_record("B", tasks, at);
    for (name, value) in fields.as_object().expect("fields") {
        record[name] = value.clone();
    }
    record
}

fn all_kept() -> Value {
    json!({ "paths": [], "kept": ["src/a.ts", "src/b.ts"], "nothingWritten": true })
}

/// T-D2-79 a to i: the three rewards become no signal, the others stay, and only for a bring-back inside the window.
#[test]
fn t79_nothing_written_is_no_reward() {
    let some = json!({ "paths": ["src/b.ts"], "kept": ["src/a.ts"] });
    let said_no = json!({ "nothingWritten": false });
    let none_kept = json!({ "kept": [] });
    let later = "2026-12-17T19:00:00Z";
    let words = &[CorrectedBy::Words][..];
    let rows = [
        ("a", "agent", "P", all_kept(), AT, PassedFirst, NoSignal),
        (
            "b",
            "agent",
            "F P",
            all_kept(),
            AT,
            PassedAfterRetry,
            NoSignal,
        ),
        ("c", "agent", "", all_kept(), AT, ReviewedClean, NoSignal),
        ("d", "user", "F", all_kept(), AT, Failed, Failed),
        ("e", "agent", "P", all_kept(), AT, Corrected, Corrected),
        ("f", "agent", "P", some, AT, PassedFirst, PassedFirst),
        (
            "g, false",
            "agent",
            "P",
            said_no,
            AT,
            PassedFirst,
            PassedFirst,
        ),
        (
            "g, missing",
            "agent",
            "P",
            none_kept,
            AT,
            PassedFirst,
            PassedFirst,
        ),
        (
            "h",
            "agent",
            "P",
            all_kept(),
            BEFORE_WC,
            PassedFirst,
            NoSignal,
        ),
        ("i", "agent", "P", all_kept(), WC, PassedFirst, PassedFirst),
        (
            "i, later",
            "agent",
            "P",
            all_kept(),
            later,
            PassedFirst,
            PassedFirst,
        ),
    ];
    for (row, how, runs, fields, at, plain, want) in rows {
        let state = state(if row == "e" { words } else { &[] });
        let label = |fields: &Value| {
            let pc = Pc::new("d79");
            let ch1 = pc.chat(PA);
            pc.task(&ch1, TK1, STARTED, ENDED, how, runs);
            if runs.is_empty() {
                pc.record(&ch1, after_record("R", &[TK1], "2026-12-14T09:10:00Z"));
            }
            pc.record(&ch1, brought(&[TK1], at, fields));
            labels(&pc, &state, &[TK1], row)[0]
        };
        let failed_runs = u32::from(runs.starts_with('F'));
        assert_eq!(
            label(&json!({})),
            (plain, failed_runs),
            "{row}: the control"
        );
        assert_eq!(label(&fields), (want, failed_runs), "{row}");
    }
}

/// T-D2-79 j, k: it holds for every task the record names, and for no other.
#[test]
fn t79_only_the_tasks_it_names() {
    for (row, records, want) in [
        (
            "j",
            vec![(vec![TK1], all_kept()), (vec![TK2], json!({}))],
            [NoSignal, PassedFirst],
        ),
        (
            "k",
            vec![(vec![TK1, TK2], all_kept())],
            [NoSignal, NoSignal],
        ),
    ] {
        let pc = Pc::new("d79two");
        let ch1 = pc.chat(PA);
        for id in [TK1, TK2] {
            pc.task(&ch1, id, STARTED, ENDED, "agent", "P");
        }
        for (tasks, fields) in records {
            pc.record(&ch1, brought(&tasks, AT, &fields));
        }
        let got = labels(&pc, &state(&[]), &[TK1, TK2], row);
        assert_eq!(got, want.map(|label| (label, 0)), "{row}");
    }
}

/// T-D2-79: `provisional` says so on the same day too, long before the window closes.
#[test]
fn t79_while_the_window_is_open() {
    let (pc, ch1, _) = Pc::tl("d79open", "agent", "P");
    pc.record(&ch1, brought(&[TK1], AT, &all_kept()));
    let night = pc.night(FIRST_NIGHT);
    assert_eq!(only_kind(&night, "label"), [""; 0]);
    let facts = pc.facts("2026-12-15T05:00:00Z");
    let found = provisional(&pc.nights.state(), &facts, &*pc.clock, TK1).expect("a task");
    assert_eq!((found.label, found.is_final), (NoSignal, false));
}
