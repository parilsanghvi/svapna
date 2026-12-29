//! Accepting an outside change: what it commits, keeps, records and refuses (T-M1-126 to 130, 132, 134, 168, 180, and the acknowledge parts of 62, 75, 84, 89, 100, 103, 110, 119, 141).

use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::json;
use svapna_memory::{
    Action, CommitId, LiveRef, MemoryError, NotNow, Seams, StateName, Step, Unreadable,
};
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

/// What T-M1-129's acknowledge is called, also counted by the test from the spec's bytes.
const GOLD: &str = "4e0fc0e36a1f8fd6f52abcd7257cf8ba5f66fe2ada1ca4c31892e1de98a301ed";

fn assert_live_unreadable<T: std::fmt::Debug>(what: &str, got: Result<T, MemoryError>) {
    match got {
        Err(MemoryError::Unreadable { what: found }) => {
            assert_eq!(found, Unreadable::Live, "{what}");
        }
        other => panic!("{what}: expected unreadable, got {other:?}"),
    }
}

type Look = (&'static str, fn(&Repo));

#[test]
fn t126_an_outside_move_is_found_at_every_look() {
    let looks: [Look; 3] = [
        ("a write", |mem| {
            let base = mem.at();
            let got = mem.write(&one("NODE-TEXT-80"), Action::Create);
            match got {
                Err(MemoryError::Held { last, .. }) => assert_eq!(last, Some(base)),
                other => panic!("a write while held: {other:?}"),
            }
        }),
        ("check_live", |mem| {
            assert_eq!(mem.look().state, StateName::Held);
        }),
        ("gc", |mem| {
            let refused = NotNow::State(StateName::Held);
            assert_refused_now("gc", &mem.repo.gc(), refused);
        }),
    ];
    for (what, look) in looks {
        let lab = Lab::trusted("detect");
        let last = lab.mem.commit;
        let mem = lab.begin();
        mem.assert_ok(what, last);
        mem.heard.take();
        let outside = good(&lab);
        lab.set_live(outside);
        look(&mem);
        mem.assert_held(what, LiveRef::At(outside), Some(last));
        assert_eq!(mem.heard.take(), [mem.repo.status()], "{what}");
        look(&mem);
        assert_eq!(mem.heard.take(), [], "{what}: told twice");

        let second = good_on(&lab, outside, "a second move");
        lab.set_live(second);
        mem.sees(what, second, last);
        assert_eq!(mem.heard.take().len(), 1, "{what}");
        lab.set_live(last);
        mem.look();
        mem.assert_ok(what, last);
        assert_eq!(mem.heard.take().len(), 1, "{what}");
        lab.assert_recorded(what, Some(last), None);
    }

    let lab = Lab::trusted("detect-open");
    let outside = good(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    mem.assert_held("open", LiveRef::At(outside), Some(lab.mem.commit));
    assert_eq!(mem.heard.take(), [mem.repo.status()]);
}

#[test]
fn t128_t136_not_held_or_a_stale_view() {
    let lab = Lab::trusted("stale");
    let last = lab.mem.commit;
    let mem = lab.begin();
    mem.heard.take();
    mem.hook.take();
    let before = Before::of(&lab);
    let not_held = |what: &str, got: Result<(), MemoryError>| {
        assert!(matches!(got, Err(MemoryError::NotHeld)), "{what}: {got:?}");
        before.assert_same(&lab, what);
    };
    not_held("acknowledge", mem.accept().map(drop));
    not_held("revert", mem.put_back());
    not_held("check", mem.check_as(mem.shown()).map(drop));
    mem.assert_ok("not held", last);

    let first = good(&lab);
    let second = good_on(&lab, first, "later");
    lab.set_live(first);
    mem.sees("the first", first, last);
    let shown = mem.shown();
    // The user is still looking at the first when the second lands.
    lab.set_live(second);
    let before = Before::of(&lab);
    let now = LiveRef::At(second);
    assert_stale("an acknowledge", mem.accept_as(shown), now);
    mem.assert_held("an acknowledge", now, Some(last));
    assert_stale("a revert", mem.repo.revert(shown.0, shown.1), now);
    assert_stale("a check", mem.check_as(shown), now);
    before.assert_same(&lab, "stale");
    assert_eq!(mem.hook.take(), []);
    assert_eq!(numbered(&lab), these(&[]));
}

#[test]
fn t127_t168_when_shown_equals_live() {
    let lab = Lab::trusted("equal");
    let last = lab.mem.commit;
    let (c, d) = (good(&lab), good_on(&lab, lab.mem.commit, "another"));
    let mem = lab.begin();
    let set = |live: LiveRef, junk: &str| match live {
        LiveRef::At(commit) => put(&lab.live_file(), format!("{commit}\n")),
        LiveRef::Absent => drop(std::fs::remove_file(lab.live_file())),
        LiveRef::Foreign => put(&lab.live_file(), junk),
    };
    let held = |what: &str, live: LiveRef, junk: &str| {
        set(live, junk);
        mem.look();
        mem.assert_held(what, live, Some(last));
    };
    let (at_c, at_d) = (LiveRef::At(c), LiveRef::At(d));
    let (absent, foreign) = (LiveRef::Absent, LiveRef::Foreign);
    for (shown, live) in [
        (at_c, at_d),
        (at_c, foreign),
        (foreign, at_c),
        (absent, foreign),
        (foreign, absent),
        (at_c, absent),
    ] {
        let what = format!("{shown} shown, {live} there");
        held(&what, shown, "junk text A\n");
        set(live, "junk text B\n");
        let before = Before::of(&lab);
        let shown = (shown, Some(last));
        assert_stale(&what, mem.accept_as(shown), live);
        assert_stale(&what, mem.repo.revert(shown.0, shown.1), live);
        assert_stale(&what, mem.check_as(shown), live);
        before.assert_same(&lab, &what);
        mem.assert_held(&what, live, Some(last));
    }
    for live in [absent, foreign] {
        let what = format!("{live} shown and there");
        held(&what, live, "junk text A\n");
        if live == foreign {
            set(live, "junk text B\n");
        }
        let before = Before::of(&lab);
        assert_live_unreadable(&what, mem.accept());
        assert_live_unreadable(&what, mem.check_as(mem.shown()));
        before.assert_same(&lab, &what);
        mem.assert_held(&what, live, Some(last));
        mem.put_back().expect("a revert");
        mem.assert_ok(&what, last);
        assert_eq!(live_text(&lab), format!("{last}\n"), "{what}");
    }
    held("the same commit", at_c, "");
    let made = mem.accept().expect("an acknowledge");
    mem.assert_ok("the same commit", made);
}

#[test]
fn t180_the_last_the_user_was_shown() {
    let lab = Lab::trusted("shown-last");
    let first = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).begin();
    let old = mem.shown();
    assert_eq!(old, (LiveRef::At(outside), Some(first)));
    mem.put_back().expect("a revert");
    let second = mem.wrote(&[set(ZERO, node("00000000", "NODE-TEXT-81"))], Action::Edit);
    lab.set_live(outside);
    mem.sees("the same commit again", outside, second);
    let live = LiveRef::At(outside);

    let nothing = |what: &str, shown: Shown, may_have_no_last: bool| {
        mem.heard.take();
        mem.hook.take();
        spy.forget();
        let before = Before::of(&lab);
        assert_stale(what, mem.accept_as(shown), shown.0);
        assert_stale(what, mem.check_as(shown), shown.0);
        match mem.repo.revert(shown.0, shown.1) {
            Err(MemoryError::NoLast) if may_have_no_last => {}
            got => assert_stale(what, got, shown.0),
        }
        before.assert_same(&lab, what);
        assert_eq!(mem.hook.take(), [], "{what}");
        assert_eq!(mem.heard.take(), [], "{what}");
        assert_eq!(spy.subs(), Vec::<String>::new(), "{what}");
    };
    nothing("an older last", old, false);
    nothing("no last", (live, None), false);
    let now = (live, Some(second));
    assert_eq!(mem.check_as(now).expect("a check"), []);
    mem.repo.revert(now.0, now.1).expect("a revert");
    mem.assert_ok("the last there is", second);
    lab.set_live(outside);
    mem.look();
    let made = mem.accept_as(now).expect("an acknowledge");
    mem.assert_ok("the last there is", made);
    assert_eq!(
        numbered(&lab),
        these(&[("kept/1", second), ("rejected/1", outside)])
    );

    let lab = Lab::valid("shown-no-last");
    let live = LiveRef::At(lab.mem.commit);
    let mem = lab.begin();
    mem.assert_held("no last", live, None);
    let before = Before::of(&lab);
    let wrong = (live, Some(second));
    assert_stale("a last there isn't", mem.accept_as(wrong), live);
    assert_stale("a last there isn't", mem.check_as(wrong), live);
    match mem.repo.revert(wrong.0, wrong.1) {
        Err(MemoryError::NoLast) => {}
        got => assert_stale("a last there isn't", got, live),
    }
    let got = mem.put_back();
    assert!(matches!(got, Err(MemoryError::NoLast)), "{got:?}");
    before.assert_same(&lab, "no last");
    assert_eq!(mem.check_as((live, None)).expect("a check"), []);
    mem.accept().expect("an acknowledge");
}

#[test]
fn t129_t141_a_fast_forward() {
    let lab = Lab::trusted("forward");
    let last = lab.mem.commit;
    let outside = good(&lab);
    let spy = lab.spy();
    let during: Arc<Mutex<Vec<(Step, String)>>> = Arc::default();
    let (seen, state) = (Arc::clone(&during), lab.state_file());
    let seams = Seams {
        after_step: Some(Arc::new(move |step| {
            let text = std::fs::read_to_string(&state).expect("the state file");
            seen.lock().expect("seen").push((step, text));
        })),
        write_timeout: None,
    };
    let mem = lab.begin_on(&spy, seams);
    lab.set_live(outside);
    mem.sees("held", outside, last);
    mem.heard.take();
    mem.hook.take();
    during.lock().expect("seen").clear();

    let made = mem
        .repo
        .acknowledge(LiveRef::At(outside), Some(last), &inputs("secret"))
        .expect("an acknowledge");
    let want = accepted(&[PA, "user"], outside, Some(last));
    assert_eq!(lab.message(made), want);
    let tree = lab.id_at(outside, "");
    assert_eq!(made, own_commit(tree, Some(outside), &want, t0()));
    assert_eq!(made.to_string(), GOLD);

    let calls = mem.hook.take();
    let names = |commit| lab.tree(commit).into_keys().collect::<Vec<String>>();
    let checked = Checked {
        files: names(outside),
        base: Some(names(last)),
        values: vec![("KEY".to_owned(), "secret".to_owned())],
        refs: Some(svapna_memory::RefResults::default()),
    };
    assert_eq!(calls, [checked]);

    let steps = during.lock().expect("seen").clone();
    let names: Vec<Step> = steps.iter().map(|(step, _)| *step).collect();
    let want = [
        Step::CommitBuilt,
        Step::ReadBack,
        Step::PendingRecorded,
        Step::RefMoved,
        Step::LastRecorded,
    ];
    assert_eq!(names, want);
    let pending = state_bytes(Some(last), Some((made, outside)), T0_TEXT);
    let not_yet = state_bytes(Some(last), None, T0_TEXT);
    let done = state_bytes(Some(made), None, T0_TEXT);
    let texts: Vec<String> = steps.into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        texts,
        [&not_yet, &not_yet, &pending, &pending, &done].map(String::clone)
    );

    mem.assert_ok("accepted", made);
    assert_eq!(mem.heard.take(), [mem.repo.status()]);
    assert_eq!(lab.state_text(), state_bytes(Some(made), None, T0_TEXT));
    assert_eq!(numbered(&lab), these(&[]));
    assert_eq!(live_text(&lab), format!("{made}\n"));
    lab.assert_tmp_empty("accepted");
    lab.assert_sound("accepted");

    let calls = spy.called();
    let subs: Vec<&str> = calls.iter().map(|c| c.sub.as_str()).collect();
    assert_eq!(subs, ["merge-base", "commit-tree", "update-ref"]);
    let asked = [last.to_string(), outside.to_string()];
    assert_eq!(
        rest(&calls[0]),
        [&["--is-ancestor".to_owned()][..], &asked].concat()
    );
    let parent = outside.to_string();
    assert_eq!(
        rest(&calls[1]),
        [tree.to_string(), "-p".to_owned(), parent.clone()]
    );
    assert_eq!(calls[1].stdin, lab.message(made));
    assert_eq!(moves(&spy), [moving(LIVE, made, &parent)]);
    assert_all_guarded(&lab, &spy, t0());

    let read = mem.reader.read_tree(made, far()).expect("the new tree");
    assert_eq!(read.files.len(), lab.mem.files.len() + 1);
    let read = mem.reader.read_blob(made, &path(OUTSIDE), far());
    assert_eq!(
        read.expect("a file"),
        node("44444444", "outside").as_bytes()
    );
    let next = mem.wrote(&one("NODE-TEXT-82"), Action::Create);
    assert_eq!(lab.header(next)[1], format!("parent {made}"));
    drop(mem);
    assert_reopens(&lab, "after a restart", next);
}

#[test]
fn t130_the_old_tip_is_kept_when_history_was_rewritten() {
    let lab = Lab::trusted("rewritten");
    let first = lab.mem.commit;
    let mem = lab.begin();
    let one = rewritten(&lab, "one");
    lab.set_live(one);
    mem.sees("the first", one, first);
    let second = mem.accept().expect("the first acknowledge");
    assert_eq!(numbered(&lab), these(&[("kept/1", first)]));
    let two = rewritten(&lab, "two");
    lab.set_live(two);
    mem.sees("the second", two, second);
    let third = mem.accept().expect("the second acknowledge");
    let kept = these(&[("kept/1", first), ("kept/2", second)]);
    assert_eq!(numbered(&lab), kept);
    assert_eq!(lab.header(third)[1], format!("parent {two}"));
    let want = accepted(&[PA, "user"], two, Some(second));
    assert_eq!(lab.message(third), want);
    mem.assert_ok("the second", third);

    // Any commit after the trusted one keeps nothing.
    let after = lab.outside_with("a fast-forward");
    lab.set_live(after);
    mem.sees("the third", after, third);
    mem.accept().expect("the third acknowledge");
    assert_eq!(numbered(&lab), kept);
}

#[test]
fn t130_the_old_tip_is_kept_when_the_ancestry_test_gives_no_answer() {
    thread::scope(|s| {
        for (rule, value) in [
            ("hang", json!("merge-base")),
            ("fail", json!({ "merge-base": 128 })),
        ] {
            s.spawn(move || {
                let lab = Lab::trusted("ancestry");
                let last = lab.mem.commit;
                let spy = lab.spy();
                let mem = lab.begin_on(&spy, Seams::default());
                let outside = good(&lab);
                lab.set_live(outside);
                mem.sees(rule, outside, last);
                spy.rule(rule, value);
                let made = mem.accept().expect("an acknowledge");
                mem.assert_ok(rule, made);
                assert_eq!(numbered(&lab), these(&[("kept/1", last)]), "{rule}");
                let kept = moving("refs/svapna/kept/1", last, &zeros());
                let moved = moving(LIVE, made, &outside.to_string());
                assert_eq!(moves(&spy), [kept, moved], "{rule}");
                assert_all_guarded(&lab, &spy, t0());
            });
        }
    });
}

type Row = (&'static str, fn(&Lab) -> CommitId, &'static [&'static str]);

#[test]
fn t132_with_nothing_trusted_before() {
    let empty = |lab: &Lab| {
        let tree = lab.object("tree", b"");
        lab.raw_commit(tree, &[], b"an empty tree")
    };
    let whole = |lab: &Lab| lab.mem.commit;
    let rows: [Row; 2] = [
        ("MR-3", whole, &[PA, "user"]),
        ("an empty tree", empty, &[]),
    ];
    for (what, make, scopes) in rows {
        let lab = Lab::valid("no-last");
        let live = make(&lab);
        lab.set_live(live);
        let recorded: Arc<Mutex<String>> = Arc::default();
        let (seen, state) = (Arc::clone(&recorded), lab.state_file());
        let mem = lab
            .opening()
            .seams(after(Step::PendingRecorded, move || {
                *seen.lock().expect("seen") = std::fs::read_to_string(&state).expect("state");
            }))
            .begin();
        mem.assert_held(what, LiveRef::At(live), None);
        assert_eq!(mem.trusted(), None, "{what}: there is nothing to read");
        assert!(!lab.state_file().exists(), "{what}");
        mem.hook.take();
        let made = mem.accept().expect("an acknowledge");
        let calls = mem.hook.take();
        assert_eq!(calls.len(), 1, "{what}");
        assert_eq!(calls[0].base, None, "{what}");
        let want = accepted(scopes, live, None);
        assert_eq!(lab.message(made), want, "{what}");
        let tree = lab.id_at(live, "");
        assert_eq!(made, own_commit(tree, Some(live), &want, t0()), "{what}");
        let recorded = recorded.lock().expect("seen").clone();
        assert_eq!(recorded, state_bytes(None, Some((made, live)), T0_TEXT));
        assert_eq!(lab.state_text(), state_bytes(Some(made), None, T0_TEXT));
        assert_eq!(numbered(&lab), these(&[]), "{what}");
        mem.assert_ok(what, made);
        drop(mem);
        assert_reopens(&lab, what, made);
    }
}

#[test]
fn t134_an_acknowledge_that_loses_its_swap() {
    let lab = Lab::trusted("lost-swap");
    let last = lab.mem.commit;
    let first = good(&lab);
    let second = good_on(&lab, first, "meanwhile");
    lab.set_live(first);
    let gate = Gate::default();
    let mem = lab
        .opening()
        .seams(gate.after(Step::PendingRecorded))
        .begin();
    mem.heard.take();
    thread::scope(|s| {
        let accept = s.spawn(|| mem.accept_as((LiveRef::At(first), Some(last))));
        gate.wait();
        lab.set_live(second);
        gate.open();
        match accept.join().expect("join") {
            Err(MemoryError::Held { live, last: known }) => {
                assert_eq!((live, known), (LiveRef::At(second), Some(last)));
            }
            other => panic!("a lost swap: {other:?}"),
        }
    });
    mem.assert_held("a lost swap", LiveRef::At(second), Some(last));
    assert_eq!(mem.heard.take(), [mem.repo.status()]);
    lab.assert_recorded("a lost swap", Some(last), None);
    assert_eq!(live_text(&lab), format!("{second}\n"));
    lab.assert_tmp_empty("a lost swap");
    assert_no_locks(&lab, "a lost swap");
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
}

#[test]
fn t134_t119_a_ref_move_that_does_not_end() {
    thread::scope(|s| {
        s.spawn(|| {
            let lab = Lab::trusted("late-move");
            let outside = good(&lab);
            lab.set_live(outside);
            let spy = lab.spy();
            let mem = lab.opening().git(spy.located()).seams(cut_off()).begin();
            spy.rule("hang_after", json!("update-ref"));
            let made = mem.accept().expect("the ref had moved");
            assert_eq!(lab.live(), made);
            mem.assert_ok("moved, then killed", made);
            lab.assert_recorded("moved, then killed", Some(made), None);
        });
        s.spawn(|| {
            let lab = Lab::trusted("no-move");
            let last = lab.mem.commit;
            let outside = good(&lab);
            lab.set_live(outside);
            let spy = lab.spy();
            let mem = lab.opening().git(spy.located()).seams(cut_off()).begin();
            mem.heard.take();
            let lock = lab.live_file().with_extension("lock");
            spy.on("lock", "update-ref", &json!(lock));
            let got = mem.accept();
            let timed_out = matches!(got, Err(MemoryError::Git(GitError::TimedOut)));
            assert!(timed_out, "{got:?}");
            assert_no_locks(&lab, "killed holding its lock");
            mem.assert_held("not moved", LiveRef::At(outside), Some(last));
            assert_eq!(mem.heard.take(), []);
            lab.assert_recorded("not moved", Some(last), None);
            spy.rule("lock", json!(null));
            let made = mem.accept().expect("the next one");
            mem.assert_ok("the next one", made);
        });
    });
}

#[test]
fn t103_t89_a_state_file_that_cannot_be_written() {
    let lab = Lab::trusted("no-pending");
    let last = lab.mem.commit;
    let outside = rewritten(&lab, "rewritten");
    lab.set_live(outside);
    let frozen = Frozen::new(&lab);
    let mem = lab.opening().seams(frozen.after(Step::ReadBack)).begin();
    let got = mem.accept();
    assert_io("no pending", &got, &lab.state_file());
    frozen.release();
    mem.assert_held("no pending", LiveRef::At(outside), Some(last));
    lab.assert_recorded("no pending", Some(last), None);
    assert_eq!(live_text(&lab), format!("{outside}\n"));
    drop(mem);

    let mem = lab
        .opening()
        .seams(frozen.after(Step::PendingRecorded))
        .begin();
    let (made, lines) = log_lines(|| mem.accept().expect("the ref moved"));
    mem.assert_ok("last can't be written", made);
    let failed = lines.iter().filter(|l| l.contains("can't be written"));
    assert_eq!(failed.count(), 1, "{lines:?}");
    lab.assert_recorded("not yet", Some(last), Some((made, outside)));
    frozen.release();
    drop(mem);
    assert_reopens(&lab, "after a restart", made);
    assert_eq!(numbered(&lab), these(&[("kept/1", last)]));
}

#[test]
fn t100_a_commit_that_is_not_the_one_accepted() {
    let lab = Lab::trusted("wrong-git");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).begin();
    let state = lab.state_text();
    for (what, rule, value) in [
        ("two parents", "add_args", json!(["-p", last.to_string()])),
        ("another commit", "print", json!(format!("{last}\n"))),
        ("no id", "print", json!("fine\n")),
        ("a failed call", "fail", json!(128)),
    ] {
        spy.forget();
        spy.on(rule, "commit-tree", &value);
        let got = mem.accept();
        assert!(matches!(got, Err(MemoryError::Git(_))), "{what}: {got:?}");
        spy.rule(rule, json!(null));
        mem.assert_held(what, LiveRef::At(outside), Some(last));
        assert_eq!(moves(&spy), Vec::<Vec<String>>::new(), "{what}");
        assert_eq!(lab.state_text(), state, "{what}");
    }
    mem.accept().expect("an acknowledge");
}

#[test]
fn t75_t185_history_marks_the_range_svapna_accepted() {
    let lab = Lab::trusted("range");
    let mem = lab.begin();
    let zero = |text: &str| set(ZERO, node("00000000", text));
    let own = mem.wrote(&[zero("NODE-TEXT-83")], Action::Edit);
    let change = |text: &str| vec![put_file(ZERO, node("00000000", text))];
    let outside = lab.import(&[
        NewCommit::new(From::At(own), "outside", change("first")),
        NewCommit::new(From::Last, lab.message(own), change("second")),
    ]);
    lab.set_live(outside[1]);
    mem.look();
    let made = mem.accept().expect("an acknowledge");
    let after = mem.wrote(&[zero("NODE-TEXT-84")], Action::Edit);
    let read = mem.reader.history(after, &path(ZERO), 200, far());
    let entries = read.expect("history").entries;
    let got: Vec<_> = entries
        .iter()
        .map(|e| (e.commit, e.outside, e.trailers.is_some()))
        .collect();
    let want = [
        (after, false, true),
        (outside[1], true, false),
        (outside[0], true, false),
        (own, false, true),
        (lab.mem.commit, false, false),
    ];
    assert_eq!(got, want);
    assert!(!lab.message(made).contains("Svapna-Node"));
}
