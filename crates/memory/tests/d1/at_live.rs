//! `at_live`: when the step runs, and what it holds up (T-D1-63).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use svapna_memory::{Action, CommitId, LiveRef, MemoryError, Seams, StateName};
use svapna_store::git::GuardCheck;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

/// Asks at `base` with a step that must not run.
fn refused(what: &str, mem: &Repo, base: CommitId) -> MemoryError {
    let got = mem.repo.at_live(base, || panic!("{what}: the step ran"));
    got.expect_err(what)
}

#[test]
fn t63_the_step_runs_once_and_its_value_comes_back() {
    let lab = Lab::trusted("at-live");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let (before, objects) = (Before::of(&lab), lab.objects());
    let runs = AtomicU32::new(0);
    let step = || runs.fetch_add(1, Ordering::SeqCst) + 41;
    assert_eq!(mem.repo.at_live(base, step).expect("ok"), 41);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let failed: Result<Result<(), &str>, _> = mem.repo.at_live(base, || Err("a full disk"));
    assert_eq!(failed.expect("the step ran"), Err("a full disk"));
    assert_eq!(spy.called().len(), 0);
    before.assert_same(&lab, "after both");
    assert_eq!(lab.objects(), objects);
    assert_eq!(mem.heard.take(), []);

    let next = mem.wrote(&one("NODE-TEXT-F0"), Action::Create);
    let before = Before::of(&lab);
    match refused("an older commit", &mem, base) {
        MemoryError::StaleBase { live } => assert_eq!(live, next),
        other => panic!("an older commit: {other:?}"),
    }
    before.assert_same(&lab, "an older commit");
    assert_eq!(mem.repo.at_live(next, || 7).expect("the lock is free"), 7);
}

#[test]
fn t63_not_while_held_or_unavailable() {
    let lab = Lab::trusted("at-live-held");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let outside = lab.moved();
    let before = Before::of(&lab);
    for (what, at) in [
        ("a move not seen yet", base),
        ("held", base),
        ("held, at the outside commit", outside),
    ] {
        match refused(what, &mem, at) {
            MemoryError::Held { live, last } => {
                assert_eq!((live, last), (LiveRef::At(outside), Some(base)), "{what}");
            }
            other => panic!("{what}: {other:?}"),
        }
        mem.assert_held(what, LiveRef::At(outside), Some(base));
        before.assert_same(&lab, what);
    }
    assert_eq!(mem.heard.take(), [mem.repo.status()], "told once");
    lab.set_live(base);
    assert_eq!(mem.look().state, StateName::Ok);

    put(&lab.planted(), "x");
    let before = Before::of(&lab);
    spy.forget();
    for what in ["a plant not seen yet", "unavailable"] {
        let got = Err::<(), _>(refused(what, &mem, base));
        assert_unavailable_error(what, got, &guard(GuardCheck::Contents));
        mem.assert_unavailable(what, &guard(GuardCheck::Contents));
        before.assert_same(&lab, what);
    }
    assert_eq!(spy.called().len(), 0);
}

#[test]
fn t63_what_waits_for_the_step() {
    let lab = Lab::trusted("at-live-waits");
    let mem = lab.open();
    let base = mem.at();
    let gate = Gate::default();
    let ended = AtomicBool::new(false);
    thread::scope(|s| {
        let step = s.spawn(|| {
            mem.repo.at_live(base, || {
                gate.pass();
                assert_eq!(lab.live(), base, "nothing moved live meanwhile");
                ended.store(true, Ordering::SeqCst);
            })
        });
        gate.wait();
        assert_not_now("a check", &mem.reader.check_live(within(200)));
        let read = mem.reader.history(base, &path(ZERO), 5, within(200));
        assert_not_now("a history", &read);
        let write = s.spawn(|| {
            let made = mem.write_on(base, &one("NODE-TEXT-F1"), Action::Create);
            (made, ended.load(Ordering::SeqCst))
        });
        let patient = s.spawn(|| mem.reader.check_live(far()));
        thread::sleep(Duration::from_millis(300));
        assert!(!write.is_finished() && !patient.is_finished());
        gate.open();
        step.join().expect("join").expect("the step");
        let (made, after) = write.join().expect("join");
        assert!(after, "the write came first");
        assert_eq!(lab.live(), made.expect("the write"));
        let status = patient.join().expect("join").expect("the check");
        assert_eq!(status.state, StateName::Ok);
    });
}
