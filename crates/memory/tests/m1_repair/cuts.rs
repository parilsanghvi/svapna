//! A repair whose process is ended at each of its steps, then a restart (T-M1-201).

use std::thread;

use serde_json::json;
use svapna_memory::Step;

use crate::h::*;
use crate::rejects::*;
use crate::tools::*;

/// Three damaged rejected refs, and a whole one.
fn damaged() -> Rejects {
    let r = Rejects::new("rj-ended", &[1, 2, 3, 4]);
    for (n, part) in [(1, Part::Blob), (2, Part::Tree), (3, Part::Blob)] {
        r.miss(n, part);
    }
    r
}

fn assert_mends(what: &str, r: &Rejects, state: &str, dropped: &[u32]) {
    assert_eq!(r.lab.state_text(), state, "{what}: no record");
    assert_eq!(numbered(&r.lab), r.refs_without(dropped), "{what}");
    let mem = r.lab.begin();
    mem.assert_ok(what, r.last());
    assert_no_locks(&r.lab, what);
    let got = mem.repo.gc();
    got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    r.assert_dropped(what, &[1, 2, 3], &[]);
    mem.assert_ok(what, r.last());
    assert_eq!(r.lab.state_text(), state, "{what}: no record");
}

fn cut_at(step: Step, nth: usize, dropped: &[u32]) {
    let what = format!("{step:?} {nth}");
    let r = damaged();
    let state = r.lab.state_text();
    stand_in_at(&r.lab, &real_git(), "gc", Some(step), nth).end_there();
    assert_mends(&what, &r, &state, dropped);
}

#[test]
fn t201_before_the_drops() {
    use Step::{ControlTested, RejectedTested, RepairLocked, RepairStarted};
    thread::scope(|s| {
        for (step, nth) in [
            (RepairStarted, 1),
            (ControlTested, 1),
            (RejectedTested, 1),
            (RejectedTested, 4),
            (RepairLocked, 1),
        ] {
            s.spawn(move || cut_at(step, nth, &[]));
        }
    });
}

#[test]
fn t201_after_each_drop() {
    thread::scope(|s| {
        for (nth, dropped) in [(1, &[1][..]), (2, &[1, 2]), (3, &[1, 2, 3])] {
            s.spawn(move || cut_at(Step::RejectedDropped, nth, dropped));
        }
    });
}

#[test]
fn t201_inside_a_drop() {
    let r = damaged();
    let state = r.lab.state_text();
    let spy = r.lab.spy();
    let lock = r.lab.repo().join("refs/svapna/rejected/1.lock");
    spy.on("lock", "update-ref", &json!(lock));
    let mut child = passing(&r.lab, &spy.located(), "gc", Step::RepairLocked);
    assert_eq!(child.next(), "opened");
    assert_eq!(child.next(), "passing");
    wait_until("git holds a lock", || lock.exists());
    drop(child);
    assert!(lock.exists(), "left behind");
    assert_mends("inside a drop", &r, &state, &[]);
}
