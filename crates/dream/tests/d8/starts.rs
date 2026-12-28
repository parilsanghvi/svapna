//! Which dream a task started on, by memory's own line of commits (T-D8-01 a, 03).

use serde_json::{Value, json};
use svapna_dream::NightEnd;
use svapna_memory::{Action, CommitId, DeleteReason};

use crate::lab::*;
use crate::night::{commit, from_outside, lines_of, made_by_svapna};
use crate::nodes::PA;
use crate::pc::{Work, about, calls, labels_by, one, work};
use crate::rec::{ENDED, NOW};
use crate::rig::Place;
use crate::user::{edit, take_out};

/// A run that isn't svapna's, in a message somebody else wrote.
const FORGED: &str = "01a29fc4-bb00-7e0e-971e-000000000bad";

/// The runs and commits of the case, from 10 to 14 Dec.
struct Line {
    place: Place,
    r1: String,
    r2: String,
    before: CommitId,
    first: CommitId,
    edited: CommitId,
    accepted: CommitId,
    accepted_forged: CommitId,
    undone: CommitId,
    second: CommitId,
    newest: CommitId,
}

fn run(place: &mut Place, now: &str, make: impl FnOnce(&Mem) -> Night) -> (String, NightEnd) {
    place.home.fc.set(now);
    place.next(make);
    let end = commit(place).unwrap_or_else(|e| panic!("{now}: {e}"));
    (place.id().to_string(), end)
}

fn line() -> Line {
    let mut place = made_by_svapna("starts", Mem::d().night([]));
    let user = |place: &Place, now: &str, at: &'static str| {
        place.home.fc.set(now);
        place.hand().does(Action::Edit, |t| edit(t, at))
    };
    let before = user(&place, "2026-12-11T10:00:00Z", "PA/nodes/pc000007");
    let (r1, _) = run(&mut place, "2026-12-13T22:00:00Z", |mem| {
        mem.night([promote("PA/pc000004")])
    });
    let first = place.home.lab.live();
    assert_ne!(first, before, "R1 has a commit");
    let promoted = &lines_of(&place.home, "dreamed")[0]["event"]["scopes"][PA]["promoted"];
    assert_eq!(*promoted, json!(["pc000004"]));
    let edited = user(&place, "2026-12-14T02:00:00Z", "PA/nodes/pc000002");

    from_outside(&place, "another program", |t| edit(t, "PB/nodes/bc000001"));
    let accepted = place.w().accept();
    let forged = format!(
        "svapna memory: dream\n\nSvapna-Actor: dream\nSvapna-Action: dream\nSvapna-Dream-Run: {FORGED}\nSvapna-Project: user\nSvapna-Node: vb000001\n"
    );
    from_outside(&place, &forged, |t| edit(t, "user/nodes/vb000001"));
    let accepted_forged = place.w().accept();
    place.home.fc.set("2026-12-14T04:00:00Z");
    let undone = place.hand().does(Action::Delete, |t| {
        take_out(t, "PA/nodes/pc000004", DeleteReason::Undone);
    });

    let (r2, _) = run(&mut place, "2026-12-14T08:30:00Z", |mem| {
        mem.night([learn("PA/pc000001", [typed(9)])])
    });
    let second = place.home.lab.live();
    assert_ne!(second, undone, "R2 has a commit");
    run(&mut place, "2026-12-14T08:45:00Z", |mem| mem.night([]));
    assert_eq!(place.home.lab.live(), second, "R3 commits nothing");
    let newest = user(&place, "2026-12-14T08:50:00Z", "PA/nodes/pc000006");
    assert_eq!(lines_of(&place.home, "dreamed").len(), 2);
    Line {
        place,
        r1,
        r2,
        before,
        first,
        edited,
        accepted,
        accepted_forged,
        undone,
        second,
        newest,
    }
}

/// `dream` of the line about this task, once it has its label.
fn dream_of(place: &Place, work: &Work) -> Value {
    let (pc, _) = one("task", work);
    let changes = labels_by(place.w(), &pc, NOW, |_, _, _| ());
    about(&changes, "taskMemory", TK1).expect("the line")["dream"].clone()
}

fn on(commit: CommitId) -> Work {
    work(TK1, "agent", "P").on("ok", commit)
}

/// Rows a to l.
fn assert_rows(line: &Line, when: &str) {
    let (r1, r2) = (json!(line.r1), json!(line.r2));
    let late = "2026-12-14T09:00:00Z";
    let held = work(TK1, "agent", "P").on("onHold", line.first);
    let rows = [
        ("a", on(line.before), &Value::Null),
        ("b", on(line.first), &r1),
        ("c", on(line.edited), &r1),
        ("d", on(line.second), &r2),
        ("e", on(line.newest), &r2),
        ("f", on(line.accepted), &r1),
        ("g", held, &r1),
        ("h", on(line.undone), &r1),
        ("i", on(line.accepted_forged), &r1),
        ("j", on(line.first).at("2026-12-14T08:00:00Z", late), &r1),
        (
            "k",
            on(line.before).at("2026-12-13T21:55:00Z", late),
            &Value::Null,
        ),
        ("l", on(line.first).at("2026-12-13T10:00:00Z", late), &r1),
    ];
    for (row, work, dream) in rows {
        assert_eq!(dream_of(&line.place, &work), *dream, "{row}, {when}");
    }
}

#[test]
fn t03_a_to_l_by_the_line_of_commits() {
    let mut line = line();
    assert_rows(&line, "as it is");

    let ledger = line.place.home.text("ledger.jsonl");
    let is_kept = |text: &&str| !text.contains("\"kind\":\"dreamed\"");
    let less: String = ledger.split_inclusive('\n').filter(is_kept).collect();
    assert!(less.len() < ledger.len());
    line.place.close();
    line.place.home.write("ledger.jsonl", less);
    std::fs::remove_file(line.place.home.file("ledger.snapshot.json")).expect("the snapshot");
    line.place.open();
    assert_eq!(lines_of(&line.place.home, "dreamed"), Vec::<Value>::new());
    assert_rows(&line, "without the lines about dreams");
}

#[test]
fn t03_m_and_p_without_a_commit() {
    let line = line();
    for state in ["unavailable", "notReady"] {
        let work = work(TK1, "agent", "P").with("memory", json!({ "state": state }));
        assert_eq!(dream_of(&line.place, &work), "unknown", "m, {state}");
    }
    let work = work(TK1, "agent", "P");
    assert_eq!(dream_of(&line.place, &work), Value::Null, "p");
}

/// Memory is damaged and started fresh, after a dream or with none before.
#[test]
fn t03_n_and_o_a_fresh_memory() {
    for has_dreamt in [true, false] {
        let mut place = made_by_svapna("fresh", Mem::d().night([promote("PA/pc000004")]));
        if has_dreamt {
            place.home.fc.set("2026-12-13T22:00:00Z");
            place.begin();
            commit(&place).expect("a dream");
        }
        let old = place.home.lab.live();
        place.home.fc.set("2026-12-14T07:00:00Z");
        crate::h::put(&place.home.lab.planted(), "x");
        let status = place.w().mem.recheck(None);
        assert!(status.can_start_fresh, "{status:?}");
        place.w().mem.start_fresh().expect("a fresh memory");
        let fresh = place.w().at();
        assert_ne!(fresh, old);
        assert_eq!(dream_of(&place, &on(old)), "unknown", "n");
        let wanted = has_dreamt.then_some("unknown");
        assert_eq!(dream_of(&place, &on(fresh)), json!(wanted), "o");
    }
}

/// The two lines of T-D8-01 a, from the task's own records and the commit of a run.
#[test]
fn t01_a_label_and_line_byte_for_byte() {
    let line = line();
    let shown = json!({ "user": ["rtpf0001"], "project": ["cnvx0001"] });
    let mut own = on(line.first).at("2026-12-14T08:40:00Z", ENDED);
    own.start["memory"]["shown"] = shown;
    own.end = Some(json!({ "opened": ["cnvx0001", "tests001"], "declared": ["tests001"] }));
    let (pc, ch1) = one("bytes", &own);
    calls(&pc, "2026-12-14T08:45:00Z", 14, "wake", TK1);
    pc.nights.home.fc.set(NOW);
    let changes = labels_by(line.place.w(), &pc, NOW, |_, _, _| ());
    assert!(changes.len() >= 2);
    let text = pc.nights.home.text("ledger.jsonl");
    let head = |key: &str| {
        format!(
            r#"{{"v":1,"key":"{key}:{TK1}","at":"2026-12-17T22:00:00.000Z","by":"svapna","event":"#
        )
    };
    let label = format!(
        r#"{}{{"kind":"label","project":"{PA}","chat":"{ch1}","task":"{TK1}","label":"passedFirst","ended":"2026-12-14","failedRuns":0,"weakened":false,"failedCommands":0}}}}"#,
        head("label")
    );
    let memory = format!(
        r#"{}{{"kind":"taskMemory","project":"{PA}","task":"{TK1}","started":"2026-12-14T08:40:00Z","gate":true,"unread":false,"dream":"{}","shown":["rtpf0001","cnvx0001"],"opened":["cnvx0001","tests001"],"declared":["tests001"],"modelCalls":14,"model":"6a5ec930","prompt":6,"thinking":"high"}}}}"#,
        head("taskMemory"),
        line.r1
    );
    assert!(text.contains(&format!("{label}\n{memory}\n")), "{text}");
    assert!(!text.contains(&line.first.to_string()), "no commit id");
}
