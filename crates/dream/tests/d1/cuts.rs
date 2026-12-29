//! A process ended at each step, then a restart (T-D1-12, 14, 15, 44, 46 to 49, 73 c).

use std::sync::Arc;

use svapna_dream::{By, Committed, EndReason, Recovery, Run, Status, Trace, Trigger};
use svapna_memory::StateName;

use crate::cut::*;
use crate::h::*;
use crate::lab::*;
use crate::own::*;

const NEXT_DAY: &str = "2026-12-23T22:00:00.000Z";

/// How many bytes of the night's write end inside its third line.
fn in_the_third_line() -> usize {
    let night = night_lines(&"x".repeat(36), T0);
    let two: usize = night.split_inclusive('\n').take(2).map(str::len).sum();
    two + 20
}

/// Does the acts until the cut; `part ledger.jsonl` stores two and a half lines first.
fn cut(home: &Home, acts: &[&str], at: &str) {
    let part = [("append ledger.jsonl", in_the_third_line())];
    let keep: &[(&str, usize)] = if at == "part ledger.jsonl" {
        &part
    } else {
        &[]
    };
    home.cut_as(&Told {
        acts,
        at,
        nth: 1,
        keep,
        report: &[],
    });
}

#[test]
fn t12_cuts_inside_begin() {
    let rows = [
        ("made .", false),
        ("made runs", false),
        ("made runs/R", false),
        ("temp runs/R/meta.json", false),
        ("placed runs/R/meta.json", true),
    ];
    for (at, resumed) in rows {
        for linked in [false, true] {
            if linked && !at.starts_with("temp") {
                continue;
            }
            let what = format!("{at}, linked: {linked}");
            let home = Home::new("cut-begin");
            home.cut(&["begin"], at);
            let victim = home.lab.victim().join("twin");
            if linked {
                let left = home.snap().into_keys().find(|name| name.contains(".tmp."));
                let left = home.d().join(left.expect("the temporary file"));
                move_to(&left, &victim);
                std::fs::hard_link(&victim, &left).expect("a hard link");
            }
            let bytes = std::fs::read(&victim).ok();
            let w = home.open();
            assert_eq!(
                w.recover().unwrap_or_else(|e| panic!("{what}: {e}")),
                Recovery::Nothing
            );
            let run = w
                .begin(Trigger::Now)
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(run.resumed(), resumed, "{what}");
            let folders = std::fs::read_dir(home.d().join("runs"))
                .expect("runs")
                .count();
            assert_eq!(folders, 1, "{what}: no leftover folder");
            assert_eq!(std::fs::read(&victim).ok(), bytes, "{what}: V");
        }
    }
}

#[test]
fn t12_a_leftover_goes_at_begin_too() {
    let home = Home::new("cut-begin-only");
    home.cut(&["begin"], "temp runs/R/meta.json");
    let w = home.open();
    assert!(!w.begin(Trigger::Now).expect("begin").resumed());
    assert_eq!(
        std::fs::read_dir(home.d().join("runs"))
            .expect("runs")
            .count(),
        1
    );
}

#[test]
fn t14_a_torn_answer() {
    let mut home = Home::seeded("cut-answers");
    let acts = ["begin", "o1", "o2", "d2", "again", "half"];
    home.cut(&acts, "part runs/R/observations.jsonl");
    home.adopt();
    let name = "runs/R/observations.jsonl";
    let good =
        answer_line("o1", "o1") + &answer_line("o2", "o2") + &answer_line("o1", "other words");
    let half = answer_line("o3", "o3")[..30].to_owned();
    assert_eq!(home.text(name), format!("{good}{half}"), "the fixture");

    home.fc.set(NEXT_DAY);
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    assert!(run.resumed());
    let assert_stored = |what: &str, trace, key: &str, want: Option<&str>| {
        let stored = run.stored(trace, key).expect("stored");
        assert_eq!(stored, want.map(answer), "{what}: {key}");
    };
    let assert_others = |what: &str| {
        assert_stored(what, Trace::Observations, "o1", Some("o1"));
        assert_stored(what, Trace::Observations, "o2", Some("o2"));
        assert_stored(what, Trace::Debates, "o1", Some("of the debate"));
        assert_stored(what, Trace::Debates, "o2", None);
    };
    assert_others("after the cut");
    assert_stored("after the cut", Trace::Observations, "o3", None);
    run.append(Trace::Observations, "o3", &[chat(CH1)], answer("o3 again"))
        .expect("append");
    assert_others("after the next answer");
    assert_stored(
        "after the next answer",
        Trace::Observations,
        "o3",
        Some("o3 again"),
    );
    assert_eq!(home.text(name), good + &answer_line("o3", "o3 again"));
    let torn = format!("torn at {NEXT_DAY}\n{half}\n");
    assert_eq!(home.text("runs/R/observations.jsonl.torn"), torn);
}

#[test]
fn t15_a_night_that_is_cut_five_times_pays_once() {
    let mut home = Home::seeded("cut-five-times");
    let answered = "appended runs/R/observations.jsonl";
    let cut = |acts: &[&str], at: &str, nth: usize| {
        home.cut_as(&Told {
            acts,
            at,
            nth,
            ..Told::default()
        });
    };
    cut(&["pay"], answered, 3);
    cut(&["pay"], answered, 4);
    // The 7 answers are read, and the 8th isn't asked for yet.
    cut(&["pay"], "read runs/R/observations.jsonl", 2);
    cut(&["pay12"], "part runs/R/observations.jsonl", 1);
    cut(&["pay", "night-m"], "placed runs/R/result.json", 1);
    home.adopt();
    let w = home.open();
    let id = home.run().clone();
    assert_eq!(
        w.recover().expect("recover"),
        Recovery::Reopened { run: id.clone() }
    );
    let mut run: Option<Run> = Some(w.begin(Trigger::Now).expect("begin"));
    let paid = home.lab.dir.join(PAID);
    pay(&w, &paid, &mut run, 0);
    let run = run.expect("the run");
    assert_eq!(run.id(), &id);
    let paid = std::fs::read_to_string(paid).expect("paid");
    let mut want: Vec<String> = (1..=20).map(|n| format!("call{n}")).collect();
    want.insert(12, "call12".to_owned());
    assert_eq!(paid.lines().collect::<Vec<_>>(), want, "20 and one repeat");
    assert_eq!(
        run.commit(w.at(), |_| Ok(night(true))).expect("commit"),
        Committed::Applied
    );
    assert_eq!(home.files(), after_files(&id, T0));
    home.assert_dreamt("the end");
}

/// What the restart finds.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// `nothing`, and BEFORE.
    Nothing,
    /// `reopened`, and BEFORE.
    Reopened,
    /// `applied`, and AFTER.
    Applied,
    /// `nothing`, and AFTER.
    Done,
}

use End::*;

const APPLYING: [(&str, End); 13] = [
    ("part ledger.jsonl", Applied),
    ("appended ledger.jsonl", Applied),
    ("placed candidates/PA.json", Applied),
    ("deleted candidates/PB.json", Applied),
    ("placed candidates/user.json", Applied),
    ("deleted pending/PA.json", Applied),
    ("placed pending/user.json", Applied),
    ("temp runs/R/applied", Applied),
    ("placed runs/R/applied", Done),
    ("published", Done),
    ("deleted runs/R/result.json", Done),
    ("temp ledger.snapshot.json", Done),
    ("placed ledger.snapshot.json", Done),
];

/// Restarts svapna on a cut home and checks what it finds and where that ends.
fn assert_restart(what: &str, home: &Home, w: &World, end: End, memory: bool) {
    let run = home.run().clone();
    let want = match end {
        Nothing | Done => Recovery::Nothing,
        Reopened => Recovery::Reopened { run: run.clone() },
        Applied => Recovery::Applied { run: run.clone() },
    };
    let live = home.lab.live();
    let found = w.recover().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(found, want, "{what}");
    assert_eq!(home.lab.live(), live, "{what}: recovery never moves memory");
    if matches!(end, Nothing | Reopened) {
        if end == Reopened {
            assert!(!home.has("runs/R/note.json"), "{what}: note.json");
        }
        home.assert_open_again(what, w);
        let base = w.at();
        let (_run, done) = w.commit_night(memory);
        assert_eq!(
            done.unwrap_or_else(|e| panic!("{what}: {e}")),
            Committed::Applied
        );
        if memory {
            home.assert_dreamt_on(what, home.lab.live(), base);
        }
        assert_eq!(
            home.files(),
            after_files(&run, NEXT_DAY),
            "{what}: the second time"
        );
        return;
    }
    let mut files = home.files();
    if what.contains("part ledger.jsonl") {
        let night = night_lines(run.as_str(), T0);
        let two: usize = night.split_inclusive('\n').take(2).map(str::len).sum();
        let torn = format!("torn at {NEXT_DAY}\n{}\n", &night[two..in_the_third_line()]);
        assert_eq!(files.remove("ledger.jsonl.torn"), Some(torn), "{what}");
    }
    assert_eq!(files, after_files(&run, T0), "{what}");
    let names: Vec<String> = home.run_files(&run).into_keys().collect();
    assert_eq!(names, DONE, "{what}");
    assert_eq!(w.note(&run).expect("note"), Some(note()), "{what}");
    assert_eq!(w.runs().expect("runs").len(), 1, "{what}");
    assert_eq!(w.recover().expect("again"), Recovery::Nothing, "{what}");
    assert!(!w.begin(Trigger::Now).expect("begin").resumed(), "{what}");
}

fn assert_cut_with_memory(rows: &[(&str, End)]) {
    for (at, end) in rows {
        let home = Home::begun("cut-memory");
        cut(&home, &["night-m"], at);
        home.fc.set(NEXT_DAY);
        let w = home.open();
        if matches!(end, Applied | Done) {
            home.assert_dreamt(at);
        } else {
            home.assert_untouched(at);
        }
        assert_restart(at, &home, &w, *end, true);
        drop(w);
        home.assert_snapshot(at);
        home.assert_quiet(at);
    }
}

#[test]
fn t46_cuts_among_the_answers() {
    for (at, there) in [
        ("appended runs/R/observations.jsonl", [true, false]),
        ("appended runs/R/debates.jsonl", [true, true]),
    ] {
        let mut home = Home::seeded("cut-traces");
        home.cut(&["begin", "o1", "d1"], at);
        home.adopt();
        let w = home.open();
        assert_eq!(w.recover().expect(at), Recovery::Nothing);
        assert_eq!(home.files(), before_files(), "{at}");
        let run = w.begin(Trigger::Now).expect(at);
        assert!(run.resumed(), "{at}");
        let stored = [(Trace::Observations, "o1"), (Trace::Debates, "d1")];
        let stored = stored.map(|(trace, key)| run.stored(trace, key).expect(at).is_some());
        assert_eq!(stored, there, "{at}");
    }
}

#[test]
fn t46_cuts_before_memory_moves() {
    assert_cut_with_memory(&[
        ("temp runs/R/note.json", Nothing),
        ("placed runs/R/note.json", Nothing),
        ("temp runs/R/result.json", Nothing),
        ("placed runs/R/result.json", Reopened),
        ("memory BlobsStored", Reopened),
        ("memory CommitBuilt", Reopened),
        ("memory ReadBack", Reopened),
    ]);
}

#[test]
fn t46_cuts_once_memory_recorded_its_move() {
    assert_cut_with_memory(&[
        ("memory PendingRecorded", Applied),
        ("memory RefMoved", Applied),
        ("memory LastRecorded", Applied),
    ]);
    let what = "memory PendingRecorded, and the repair's check fails";
    let home = Home::begun("cut-repair");
    cut(&home, &["night-m"], "memory PendingRecorded");
    home.fc.set(NEXT_DAY);
    let hook = Arc::<Hook>::default();
    let to = Arc::downgrade(&hook);
    hook.during(move |candidate, _| {
        let night = candidate
            .files()
            .keys()
            .any(|path| path.as_str().contains(NEW));
        let found = night.then(|| problem("NODE", "user/root.md"));
        to.upgrade()
            .expect("the hook")
            .find(found.into_iter().collect());
    });
    let w = home.open_as(|opening| opening.hook(&hook));
    hook.during(|_, _| {});
    hook.find(Vec::new());
    home.assert_untouched(what);
    assert_restart(what, &home, &w, Reopened, true);
}

#[test]
fn t46_cuts_through_the_apply() {
    assert_cut_with_memory(&APPLYING[..7]);
}

#[test]
fn t46_cuts_at_the_end_of_the_apply() {
    assert_cut_with_memory(&APPLYING[7..]);
}

/// Each cut twice: once as it is, and once with an edit of the user's between the restart and `recover()`.
fn assert_cut_alone(rows: &[(&str, End)]) {
    for (at, end) in rows {
        let home = Home::begun("cut-alone");
        cut(&home, &["night-0"], at);
        home.fc.set(NEXT_DAY);
        let twin = home.twin("cut-alone-edit");
        for (home, edited) in [(&home, false), (&twin, true)] {
            let what = format!("{at}, edited: {edited}");
            let w = home.open();
            let live = if edited {
                w.user_edit("meanwhile")
            } else {
                home.lab.mem.commit
            };
            assert_restart(&what, home, &w, *end, false);
            assert_eq!(home.lab.live(), live, "{what}: memory");
            drop(w);
            home.assert_snapshot(&what);
        }
    }
}

#[test]
fn t47_cuts_without_memory_changes() {
    assert_cut_alone(&[
        ("placed runs/R/note.json", Nothing),
        ("temp runs/R/result.json", Nothing),
        ("placed runs/R/result.json", Applied),
    ]);
}

#[test]
fn t47_cuts_through_the_apply_without_memory_changes() {
    assert_cut_alone(&APPLYING[..7]);
}

#[test]
fn t47_cuts_at_the_end_of_the_apply_without_memory_changes() {
    assert_cut_alone(&APPLYING[7..]);
}

#[test]
fn t47_the_result_counts_whatever_memory_is() {
    let home = Home::begun("cut-memory-away");
    cut(&home, &["night-0"], "placed runs/R/result.json");
    let twin = home.twin("cut-memory-held");
    let run = home.run().clone();
    let w = home.open_no_git();
    assert_eq!(w.mem.status().state, StateName::Unavailable);
    assert_eq!(
        w.recover().expect("unavailable"),
        Recovery::Applied { run: run.clone() }
    );
    home.assert_after("unavailable");
    twin.lab.moved();
    let w = twin.open();
    assert_eq!(w.mem.status().state, StateName::Held);
    assert_eq!(w.recover().expect("held"), Recovery::Applied { run });
    twin.assert_after("held");
}

#[test]
fn t48_cuts_while_a_refused_commit_is_put_back() {
    let (before, result, note) = (
        "delete runs/R/result.json",
        "deleted runs/R/result.json",
        "deleted runs/R/note.json",
    );
    let rows = [
        ("stale-m", before, Reopened),
        ("stale-m", result, Nothing),
        ("stale-m", note, Nothing),
        ("stale-0", "delete runs/R/note.json", Nothing),
        ("stale-0", note, Nothing),
        ("checked-m", before, Reopened),
        ("checked-m", result, Nothing),
        ("checked-m", note, Nothing),
        ("recover", before, Reopened),
        ("recover", result, Nothing),
        ("recover", note, Nothing),
    ];
    for (act, at, end) in rows {
        let what = format!("{act}, {at}");
        let home = Home::begun("cut-put-back");
        if act == "recover" {
            home.decide(true);
        }
        home.cut(&[act], at);
        if at == result {
            assert!(
                home.has("runs/R/note.json"),
                "{what}: `result.json` goes first"
            );
        }
        let live = home.lab.live();
        assert_eq!(
            live != home.lab.mem.commit,
            act.starts_with("stale"),
            "{what}: the user's"
        );
        home.fc.set(NEXT_DAY);
        let w = home.open();
        assert_eq!(w.at(), live, "{what}: memory is what the user left");
        assert_restart(&what, &home, &w, end, act != "stale-0");
    }
}

#[test]
fn t48_a_delete_that_is_refused() {
    for name in ["result.json", "note.json"] {
        let home = Home::begun("refused-put-back");
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        let base = w.at();
        let live = w.user_edit("the user's own");
        w.seam.refuse(&format!("delete runs/R/{name}"));
        let got = run.commit(base, |_| Ok(night(true)));
        if name == "result.json" {
            assert_unapplied(name, got, Some(home.run()));
            assert!(
                home.has("runs/R/note.json"),
                "{name}: the note stays with it"
            );
            assert_unapplied(name, run.stored(Trace::Debates, "d1"), Some(home.run()));
        } else {
            let got = memory_error(name, got);
            assert!(
                matches!(got, svapna_memory::MemoryError::StaleBase { .. }),
                "{got:?}"
            );
        }
        w.seam.calm();
        w.change(By::User, |_| Vec::new()).expect(name);
        assert_eq!(home.lab.live(), live, "{name}");
        drop(run);
        home.assert_open_again(name, &w);
        let (_run, done) = w.commit_night(true);
        assert_eq!(done.expect(name), Committed::Applied);
        home.assert_after(name);
    }
}

#[test]
fn t49_cuts_inside_the_recovery_itself() {
    let home = Home::begun("cut-recovery");
    cut(&home, &["night-m"], "memory RefMoved");
    let live = home.lab.live();
    let day = std::time::Duration::from_hours(24);
    let points: Vec<&str> = APPLYING[..9].iter().map(|(at, _)| *at).collect();
    for at in points {
        home.fc.forward(day);
        cut(&home, &["recover"], at);
        assert_eq!(home.lab.live(), live, "{at}");
    }
    let applied = home.fc.text();
    home.fc.forward(day);
    let w = home.open();
    assert_eq!(w.recover().expect("the last"), Recovery::Nothing);
    assert_eq!(home.lab.live(), live);
    let mut files = home.files();
    let torn = files.remove("ledger.jsonl.torn").expect("the torn line");
    assert_eq!(torn.lines().count(), 2, "one torn line: {torn}");
    assert_eq!(
        files,
        after_files(home.run(), T0),
        "with the time of `result.json`"
    );
    assert_eq!(
        home.run_files(home.run())["applied"],
        applied_text(&applied)
    );
    assert!(!home.has("runs/R/result.json"));
}

#[test]
fn t44_a_change_that_is_cut_or_refused() {
    let score =
        format!("{{\"kind\":\"score\",\"node\":\"{K3}\",\"delta\":1000,\"day\":\"{TODAY}\"}}");
    let added = line(&format!("score:{K3}:user"), T0, "user", &score);
    let mut want = before_files();
    want.insert("ledger.jsonl".to_owned(), seed_lines() + &added);
    want.insert(
        "candidates/PA.json".replace("PA", crate::nodes::PA),
        items_text(&[C1]),
    );
    want.insert(
        "pending/PA.json".replace("PA", crate::nodes::PA),
        items_text(&[W1, "w0000009"]),
    );

    let rows = [
        ("part ledger.jsonl", "append ledger.jsonl", "ledger.jsonl"),
        (
            "appended ledger.jsonl",
            "write candidates/PA.json",
            "candidates/PA.json",
        ),
        (
            "placed candidates/PA.json",
            "write pending/PA.json",
            "pending/PA.json",
        ),
        ("placed pending/PA.json", "", ""),
    ];
    for (at, refused, name) in rows {
        let home = Home::begun("cut-change");
        let keep = [("append ledger.jsonl", 20)];
        let keep = if at.starts_with("part") {
            &keep[..]
        } else {
            &[]
        };
        home.cut_as(&Told {
            acts: &["change"],
            at,
            nth: 1,
            keep,
            report: &[],
        });
        let w = home.open_no_git();
        assert_eq!(w.recover().expect(at), Recovery::Nothing);
        assert_eq!(w.status(), Status::Ready, "{at}");
        w.change(By::User, |_| user_list()).expect(at);
        let mut files = home.files();
        assert_eq!(
            files.remove("ledger.jsonl.torn").is_some(),
            at.starts_with("part"),
            "{at}"
        );
        assert_eq!(files, want, "{at}");

        if name.is_empty() {
            continue;
        }
        let home = Home::bare_begun("refused-change");
        let w = home.open_no_git();
        w.seam.refuse(refused);
        assert_io(
            refused,
            w.change(By::User, |_| user_list()),
            &home.file(name),
        );
        w.seam.calm();
        assert_eq!(w.status(), Status::Ready, "{refused}");
        w.change(By::User, |_| user_list()).expect(refused);
        assert_eq!(home.files(), want, "{refused}");
        let state = w.read().expect("read");
        assert_eq!(
            state.ledger.nodes[&node_id(K3)].score,
            Some(51_000),
            "{refused}: once"
        );
    }
}

#[test]
fn t73_c_the_process_ends_right_after_the_error() {
    let home = Home::begun("cut-reported");
    home.cut_as(&Told {
        acts: &["night-0"],
        at: "read runs/R/result.json",
        nth: 1,
        keep: &[],
        report: &["rename runs/R/result.json"],
    });
    let run = home.run().clone();
    let w = home.open();
    assert_eq!(
        w.status(),
        Status::InDoubt {
            run: Some(run.clone())
        }
    );
    assert_eq!(w.recover().expect("recover"), Recovery::Applied { run });
    home.assert_after("c");
    let next = w.begin(Trigger::Now).expect("begin");
    next.drop_run(EndReason::Cancelled).expect("drop");
}
