//! `write_run` beside `write`: the same steps, refusals and failures, and whether `live` moved (T-D1-62).

use std::fs::File;
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::json;
use svapna_memory::{
    Action, Change as Edit, CommitId, LiveRef, MemoryError, Moved, RefResults, Seams, StateName,
    Step,
};
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::runs::*;
use crate::tools::*;

type Is = fn(&MemoryError) -> bool;

/// Rows W4 refuses before any git process, on MR-3M.
fn refusals(lab: &Lab) -> Vec<(&'static str, Vec<Edit>, Is)> {
    let zero = node("00000000", "NODE-TEXT-D2");
    let many = (0..1001)
        .map(|n| {
            let id = format!("{n:08}");
            set(&format!("user/bench/{id}.md"), node(&id, "NODE-TEXT-D2"))
        })
        .collect();
    vec![
        ("an empty set", vec![], |e| {
            matches!(e, MemoryError::EmptyChange)
        }),
        (
            "the same bytes",
            vec![set(ZERO, &lab.mem.files[ZERO])],
            |e| matches!(e, MemoryError::NoChange),
        ),
        ("no such file", vec![gone("user/nodes/99999999.md")], |e| {
            matches!(e, MemoryError::NotFound { .. })
        }),
        ("put and removed", vec![set(ZERO, &zero), gone(ZERO)], |e| {
            matches!(e, MemoryError::InvalidChange { .. })
        }),
        ("1,001 changes", many, |e| {
            matches!(e, MemoryError::InvalidChange { .. })
        }),
        (
            "a CRLF file",
            vec![set(ZERO, zero.replace('\n', "\r\n"))],
            |e| matches!(e, MemoryError::NotCanonical { .. }),
        ),
        (
            "a newer file",
            vec![set(ZERO, zero.replacen("v = 1\n", "v = 3\n", 1))],
            |e| matches!(e, MemoryError::NewerFormat { .. }),
        ),
        (
            "a file over 64 KiB",
            vec![set(ZERO, node("00000000", &"x".repeat(65_537)))],
            |e| matches!(e, MemoryError::TooLarge { .. }),
        ),
        (
            "what M2's checker refuses",
            vec![set(
                "user/root.md",
                user_root().replacen(
                    "links = [",
                    "links = [{ to = \"99999999\", rel = \"open\" }, ",
                    1,
                ),
            )],
            |e| matches!(e, MemoryError::CheckFailed { .. }),
        ),
    ]
}

#[test]
fn t62_refusals_before_any_git_process() {
    let lab = Lab::trusted("run-refused");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let before = Before::of(&lab);
    for (what, changes, is) in refusals(&lab) {
        let by_run = failed(what, mem.run_on(base, &changes), Moved::No);
        assert!(is(&by_run), "{what}: {by_run:?}");
        let by_user = mem.write_on(base, &changes, Action::Edit);
        assert_eq!(words(&by_user), format!("Err({by_run:?})"), "{what}");
        assert_eq!(spy.called().len(), 0, "{what}");
        before.assert_same(&lab, what);
        mem.assert_ok(what, base);
    }
    assert_eq!(mem.heard.take(), []);
    mem.ran(&three_dreamt("NODE-TEXT-D2"));
}

#[test]
fn t62_state_live_and_base_come_first() {
    let lab = Lab::trusted("run-order");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let changes = one_dreamt("NODE-TEXT-D3");
    for changes in [&changes[..], &[]] {
        match failed("base", mem.run_on(commit_id(H1), changes), Moved::No) {
            MemoryError::StaleBase { live } => assert_eq!(live, base),
            other => panic!("another base: {other:?}"),
        }
    }
    let outside = lab.moved();
    let before = Before::of(&lab);
    for what in ["a move not seen yet", "held"] {
        match failed(what, mem.run_on(base, &changes), Moved::No) {
            MemoryError::Held { live, last } => {
                assert_eq!((live, last), (LiveRef::At(outside), Some(base)), "{what}");
            }
            other => panic!("{what}: {other:?}"),
        }
        mem.assert_held(what, LiveRef::At(outside), Some(base));
        before.assert_same(&lab, what);
    }
    assert_eq!(mem.heard.take(), [mem.repo.status()], "told once");
    break_it(&lab, &mem);
    spy.forget();
    let error = failed("unavailable", mem.run_on(base, &changes), Moved::No);
    assert_unavailable_error::<()>("unavailable", Err(error), &lab.refused());
    assert_eq!(spy.started().len(), 0);
}

#[test]
fn t62_the_steps_of_a_write() {
    let lab = Lab::trusted("run-steps");
    let spy = lab.spy();
    let steps = Steps::default();
    let mem = lab.open_on(&spy, steps.seams());
    let base = mem.at();
    mem.told();
    mem.hook.take();
    steps.take();
    let changes = three_dreamt("NODE-TEXT-D4");
    let inputs = inputs("a value");
    let (commit, lines) = log_lines(|| {
        let made = mem.repo.write_run(&changes, base, &inputs, &run_id(R));
        made.expect("the run's write")
    });
    let own = [
        "hash-object",
        "read-tree",
        "update-index",
        "write-tree",
        "commit-tree",
        "update-ref",
    ];
    assert_eq!(spy.subs(), own);
    assert_guarded(&lab, &spy, t0());
    let want = [
        Step::BlobsStored,
        Step::CommitBuilt,
        Step::ReadBack,
        Step::PendingRecorded,
        Step::RefMoved,
        Step::LastRecorded,
    ];
    assert_eq!(steps.take(), want);
    let calls = mem.hook.take();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].files,
        lab.tree(commit).into_keys().collect::<Vec<_>>()
    );
    assert_eq!(calls[0].values, [("KEY".to_owned(), "a value".to_owned())]);
    assert_eq!(calls[0].refs, Some(RefResults::default()));
    assert_eq!(lab.header(commit)[1], format!("parent {base}"));
    assert_eq!(lab.live(), commit);
    lab.assert_recorded("a run's write", Some(commit), None);
    lab.assert_tmp_empty("a run's write");
    assert_eq!(mem.heard.take(), [], "ok stays ok");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("dream") && lines[0].contains(&commit.to_string()));
    assert!(!lines[0].contains("NODE-TEXT"), "{lines:?}");
}

#[test]
fn t62_a_run_and_the_user_at_once() {
    let lab = Lab::trusted("run-at-once");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::BlobsStored)).open();
    let base = mem.at();
    let edit = [set(ZERO, node("00000000", "NODE-TEXT-D5"))];
    thread::scope(|s| {
        let user = s.spawn(|| mem.write_on(base, &edit, Action::Edit));
        gate.wait();
        let run = s.spawn(|| mem.run_on(base, &one_dreamt("NODE-TEXT-D5")));
        gate.open();
        let won = user.join().expect("join").expect("the user's write");
        match failed("the run", run.join().expect("join"), Moved::No) {
            MemoryError::StaleBase { live } => assert_eq!(live, won),
            other => panic!("the run: {other:?}"),
        }
        let again = mem.run_on(won, &one_dreamt("NODE-TEXT-D5"));
        assert_eq!(lab.live(), again.expect("built again"));
    });
}

#[test]
fn t62_failures_before_the_move() {
    let lab = Lab::trusted("run-wrong-git");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let state = lab.state_text();
    let blob = format!("{}\n", lab.id_at(base, ZERO));
    let extra = lab.outside_with("NODE-TEXT-D6 extra").to_string();
    let rows = [
        ("another blob id", "print", "hash-object", json!(blob)),
        ("a failed call", "fail", "read-tree", json!(128)),
        ("not a tree id", "print", "write-tree", json!("fine\n")),
        (
            "two parents",
            "add_args",
            "commit-tree",
            json!(["-p", extra]),
        ),
    ];
    for (what, rule, sub, value) in rows {
        spy.on(rule, sub, &value);
        let error = failed(
            what,
            mem.run_on(base, &one_dreamt("NODE-TEXT-D6")),
            Moved::No,
        );
        assert!(matches!(error, MemoryError::Git(_)), "{what}: {error:?}");
        spy.rule(rule, json!(null));
        assert_eq!((lab.live(), lab.state_text()), (base, state.clone()));
        lab.assert_tmp_empty(what);
        mem.assert_ok(what, base);
        assert!(!mem.repo.has_pending(), "{what}");
    }
    drop(mem);

    let frozen = Frozen::new(&lab);
    let mem = lab.opening().seams(frozen.after(Step::ReadBack)).open();
    let what = "pending can't be recorded";
    let error = failed(
        what,
        mem.run_on(base, &one_dreamt("NODE-TEXT-D6")),
        Moved::No,
    );
    frozen.release();
    assert_io::<()>(what, &Err(error), &lab.state_file());
    assert_eq!((lab.live(), lab.state_text()), (base, state));
    assert!(!mem.repo.has_pending(), "{what}");
}

/// Everything one failed move of `live` can leave.
struct Row {
    what: &'static str,
    /// The spy's rule for `update-ref`.
    rule: Option<(&'static str, i64)>,
    /// Run just before `update-ref`.
    act: fn(&Lab, CommitId),
    moved: Moved,
    is: Is,
    state: StateName,
}

#[test]
fn t62_what_a_failed_move_says() {
    let held: Is = |e| matches!(e, MemoryError::Held { .. });
    let git: Is = |e| matches!(e, MemoryError::Git(GitError::Exit { .. }));
    let rows = [
        Row {
            what: "git fails",
            rule: Some(("fail", 128)),
            act: |_, _| {},
            moved: Moved::No,
            is: git,
            state: StateName::Ok,
        },
        Row {
            what: "an outside commit wins",
            rule: None,
            act: |lab, outside| lab.set_live(outside),
            moved: Moved::Unknown,
            is: held,
            state: StateName::Held,
        },
        Row {
            what: "the ref is deleted",
            rule: None,
            act: |lab, _| std::fs::remove_file(lab.live_file()).expect("live"),
            moved: Moved::Unknown,
            is: held,
            state: StateName::Held,
        },
        Row {
            what: "the ref is junk",
            rule: None,
            act: |lab, _| put(&lab.live_file(), "junk text\n"),
            moved: Moved::Unknown,
            is: held,
            state: StateName::Held,
        },
        Row {
            what: "a guard fails, and live is still the base",
            rule: None,
            act: |lab, _| put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n"),
            moved: Moved::No,
            is: |e| matches!(e, MemoryError::Unavailable { .. }),
            state: StateName::Unavailable,
        },
    ];
    thread::scope(|s| {
        for row in rows {
            s.spawn(move || {
                let what = row.what;
                let lab = Arc::new(Lab::trusted("run-swap"));
                let outside = lab.outside();
                let spy = lab.spy();
                let (to, act) = (Arc::clone(&lab), row.act);
                let seams = after(Step::PendingRecorded, move || act(&to, outside));
                let mem = lab.open_on(&spy, seams);
                let base = mem.at();
                if let Some((rule, code)) = row.rule {
                    spy.on(rule, "update-ref", &json!(code));
                }
                let got = mem.run_on(base, &one_dreamt("NODE-TEXT-D7"));
                let error = failed(what, got, row.moved);
                assert!((row.is)(&error), "{what}: {error:?}");
                assert_eq!(mem.repo.status().state, row.state, "{what}");
                assert!(!mem.repo.has_pending(), "{what}");
                lab.assert_recorded(what, Some(base), None);
                lab.assert_tmp_empty(what);
            });
        }
    });
}

#[test]
fn t62_a_move_that_does_not_end() {
    thread::scope(|s| {
        s.spawn(|| {
            let lab = Lab::trusted("run-late-move");
            let spy = lab.spy();
            let mem = lab.open_on(&spy, cut_off());
            spy.rule("hang_after", json!("update-ref"));
            let commit = mem.ran(&one_dreamt("NODE-TEXT-D8"));
            assert_eq!(lab.live(), commit);
            mem.assert_ok("moved, then killed", commit);
        });
        s.spawn(|| {
            let what = "killed early, and pending can't be cleared";
            let lab = Lab::trusted("run-stale-pending");
            let spy = lab.spy();
            let frozen = Frozen::new(&lab);
            let mut seams = frozen.after(Step::PendingRecorded);
            seams.write_timeout = Some(CUT_OFF);
            let mem = lab.open_on(&spy, seams);
            let base = mem.at();
            spy.rule("hang", json!("update-ref"));
            let error = failed(
                what,
                mem.run_on(base, &one_dreamt("NODE-TEXT-D8")),
                Moved::No,
            );
            assert!(matches!(error, MemoryError::Git(GitError::TimedOut)));
            frozen.release();
            assert_eq!(lab.live(), base);
            assert!(mem.repo.has_pending(), "{what}");
            drop(mem);
            spy.rule("hang", json!(null));
            let mem = lab.open();
            let made = mem.at();
            assert_ne!(made, base, "the restart makes it");
            assert_eq!(lab.live(), made);
            let found = mem.reader.find_run(&run_id(R), base, far());
            assert_eq!(found.expect("an answer"), Some(made));
            assert!(!mem.repo.has_pending(), "after the restart");
        });
    });
}

#[test]
fn t62_live_cannot_be_read_after_a_failed_move() {
    let what = "live is locked";
    let lab = Lab::trusted("run-unread");
    let spy = lab.spy();
    let locked: Arc<Mutex<Option<File>>> = Arc::default();
    let (to, at) = (Arc::clone(&locked), lab.live_file());
    let seams = after(Step::RefMoved, move || {
        *to.lock().expect("locked") = Some(shut(&at));
    });
    let mem = lab.open_on(&spy, seams);
    let base = mem.at();
    spy.on("fail", "update-ref", &json!(128));
    let error = failed(
        what,
        mem.run_on(base, &one_dreamt("NODE-TEXT-D9")),
        Moved::Unknown,
    );
    assert!(matches!(error, MemoryError::Io { .. }), "{error:?}");
    assert!(mem.repo.has_pending(), "{what}");
    *locked.lock().expect("locked") = None;
    drop(mem);
    let mem = lab.open();
    let now = mem.at();
    assert_ne!(now, base, "the restart makes it after all");
    let found = mem.reader.find_run(&run_id(R), base, far());
    assert_eq!(found.expect("an answer"), Some(now));
}
