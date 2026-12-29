//! Dropping the rejected refs that a repair found damaged (T-M1-200).

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::{Action, LiveRef, MemoryError, Seams, Step};

use crate::h::*;
use crate::own::*;
use crate::rejects::*;
use crate::tools::*;

/// RJ with all of these rejected refs, and the first few damaged.
fn damaged(label: &str, numbers: &[u32], damaged: usize) -> (Rejects, Arc<Spy>) {
    let r = Rejects::new(label, numbers);
    for n in &numbers[..damaged] {
        r.miss(*n, Part::Blob);
    }
    let spy = Arc::new(r.lab.spy());
    (r, spy)
}

fn packed(lab: &Lab) -> String {
    std::fs::read_to_string(lab.repo().join("packed-refs")).unwrap_or_default()
}

/// Where a ref is kept: as a file of its own, and in `packed-refs`.
fn places(lab: &Lab, n: u32) -> (bool, bool) {
    let loose = lab.repo().join(name(n)).is_file();
    let line = format!(" {}", name(n));
    (loose, packed(lab).lines().any(|l| l.ends_with(&line)))
}

#[test]
fn t200_loose_packed_or_both() {
    thread::scope(|s| {
        for at in [(true, false), (false, true), (true, true)] {
            s.spawn(move || dropped_from(at));
        }
    });
}

fn dropped_from(at: (bool, bool)) {
    let what = format!("loose and packed {at:?}");
    let (r, spy) = damaged("rj-places", &[1, 2], 1);
    let (lab, rules) = (Arc::clone(&r.lab), Arc::clone(&spy));
    let was = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&was);
    let commit = r.all[&1];
    let seams = watching(None, move |step, _| {
        if step == Step::RepairStarted {
            rules.rule("fail", json!(null));
        }
        if step == Step::RepairLocked {
            if at == (true, true) {
                put(&lab.repo().join(name(1)), format!("{commit}\n"));
            }
            *seen.lock().expect("places") = Some(places(&lab, 1));
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    if at == (true, false) {
        // A gc that git never gets to run packs no ref.
        spy.on("fail", "gc", &json!(128));
    }
    let got = mem.repo.gc();
    got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(*was.lock().expect("places"), Some(at), "{what}");
    assert_eq!(places(&r.lab, 1), (false, false), "{what}");
    assert_eq!(drops(&spy), [dropping(1, commit)], "{what}");
    r.assert_dropped(&what, &[1], &[]);
    let live = mem.reader.read_live(far()).expect("live");
    assert_eq!(live, LiveRef::At(r.last()), "{what}");
    mem.assert_ok(&what, r.last());
}

#[test]
fn t200_a_ref_moved_after_its_test() {
    let (r, spy) = damaged("rj-moved", &[1, 2], 1);
    let (lab, kept) = (Arc::clone(&r.lab), r.kept);
    let seams = watching(None, move |step, nth| {
        if (step, nth) == (Step::RejectedTested, 1) {
            plant_ref(&lab, &name(1), kept);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    let (got, lines) = log_lines(|| mem.repo.gc());
    assert_failed("moved", &got);
    assert_eq!(collections(&spy), 1);
    assert_eq!(drops(&spy), [dropping(1, r.all[&1])], "once, with its id");
    let mut want = r.refs_without(&[]);
    want.insert("rejected/1".to_owned(), kept.to_string());
    assert_eq!(numbered(&r.lab), want);
    let told = |l: &&String| l.contains("now=") && l.contains(&kept.to_string());
    assert_eq!(lines.iter().filter(told).count(), 1, "{lines:?}");
    mem.assert_ok("moved", r.last());
    assert_no_locks(&r.lab, "moved");
}

#[test]
fn t200_a_ref_deleted_after_its_test() {
    let (r, spy) = damaged("rj-deleted", &[1, 2], 1);
    let lab = Arc::clone(&r.lab);
    let seams = watching(None, move |step, nth| {
        if (step, nth) == (Step::RejectedTested, 1) {
            lab.hg(&["update-ref", "-d", &name(1)]);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    let _ = mem.repo.gc();
    assert_eq!(drops(&spy), [dropping(1, r.all[&1])], "once");
    r.assert_dropped("deleted", &[1], &[]);
    mem.assert_ok("deleted", r.last());
    mem.repo.gc().expect("the next gc");
}

#[test]
fn t200_memory_held_after_the_tests() {
    let (r, spy) = damaged("rj-held-late", &[1, 2], 1);
    let outside = good(&r.lab);
    drop_fixture_refs(&r.lab);
    let lab = Arc::clone(&r.lab);
    let seams = watching(None, move |step, nth| {
        if (step, nth) == (Step::RejectedTested, 2) {
            lab.set_live(outside);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    assert_failed("held late", &mem.repo.gc());
    assert_eq!(tests(&spy).len(), 3);
    assert_eq!(collections(&spy), 1);
    assert_eq!(drops(&spy).len(), 0);
    assert_eq!(numbered(&r.lab), r.refs_without(&[]));
    mem.assert_held("held late", LiveRef::At(outside), Some(r.last()));
}

#[test]
fn t200_a_write_left_unfinished_after_the_tests() {
    let (r, spy) = damaged("rj-pending", &[1, 2], 1);
    let frozen = Frozen::new(&r.lab);
    let gate = Gate::default();
    let (ice, stop) = (frozen.clone(), gate.clone());
    let seams = watching(None, move |step, nth| {
        if step == Step::PendingRecorded {
            ice.take();
        }
        if (step, nth) == (Step::RejectedTested, 2) {
            stop.pass();
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        gate.wait();
        spy.on("fail", "update-ref", &json!(128));
        let got = mem.write(&one("NODE-TEXT-A3"), Action::Edit);
        assert!(matches!(got, Err(MemoryError::Git(_))), "{got:?}");
        assert!(r.lab.state_text().contains("\"pending\":{"));
        spy.rule("fail", json!(null));
        gate.open();
        assert_failed("pending", &run.join().expect("join"));
    });
    assert_eq!(drops(&spy).len(), 0);
    assert_eq!(collections(&spy), 1);
    assert_eq!(numbered(&r.lab), r.refs_without(&[]));
    frozen.release();
    mem.assert_ok("pending", r.last());
}

#[test]
fn t200_a_drop_that_fails() {
    let (r, spy) = damaged("rj-drop-fails", &[1, 2, 3], 2);
    let rules = Arc::clone(&spy);
    let seams = watching(None, move |step, _| match step {
        Step::RepairLocked => rules.on("fail", "update-ref", &json!(128)),
        Step::RejectedDropped => rules.rule("fail", json!(null)),
        _ => {}
    });
    let mem = r.lab.begin_on(&spy, seams);
    let (got, lines) = log_lines(|| mem.repo.gc());
    assert_failed("the first is still there", &got);
    let want = [dropping(1, r.all[&1]), dropping(2, r.all[&2])];
    assert_eq!(drops(&spy), want, "each once");
    assert_eq!(collections(&spy), 2);
    r.assert_dropped("one failed", &[2], &[1]);
    let told = |l: &&String| {
        let commit = r.all[&1].to_string();
        l.contains("now=") && l.contains(&name(1)) && l.matches(&commit).count() == 2
    };
    assert_eq!(lines.iter().filter(told).count(), 1, "{lines:?}");
    mem.assert_ok("one failed", r.last());
}

#[test]
fn t200_a_drop_that_hangs_holding_a_lock() {
    let (r, spy) = damaged("rj-drop-hangs", &[1, 2], 2);
    let lock = r.lab.repo().join("refs/svapna/rejected/1.lock");
    let (rules, made) = (Arc::clone(&spy), lock.clone());
    let there = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&there);
    let seams = watching(Some(CUT_OFF), move |step, nth| match (step, nth) {
        (Step::RepairLocked, 1) => rules.on("lock", "update-ref", &json!(made)),
        (Step::RejectedDropped, 1) => *seen.lock().expect("lock") = Some(made.exists()),
        _ => {}
    });
    let mem = r.lab.begin_on(&spy, seams);
    let start = Instant::now();
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        wait_until("git holds a lock", || lock.exists());
        assert_failed("a drop hangs", &run.join().expect("join"));
    });
    assert!(start.elapsed() >= CUT_OFF);
    assert!(start.elapsed() < Duration::from_secs(40), "the time is one");
    assert_eq!(*there.lock().expect("lock"), Some(false), "freed at once");
    assert_eq!(drops(&spy), [dropping(1, r.all[&1])], "no time is left");
    assert_eq!(collections(&spy), 1);
    r.assert_dropped("a drop hangs", &[], &[1, 2]);
    assert_no_locks(&r.lab, "a drop hangs");
    mem.assert_ok("a drop hangs", r.last());
    spy.rule("lock", json!(null));
    mem.repo.gc().expect("the next gc");
    r.assert_dropped("the next gc", &[1, 2], &[]);
}

#[test]
fn t200_a_drop_that_hangs_once_it_is_done() {
    let (r, spy) = damaged("rj-drop-done", &[1, 2], 1);
    let rules = Arc::clone(&spy);
    let seams = watching(Some(CUT_OFF), move |step, _| match step {
        Step::RepairLocked => rules.rule("hang_after", json!("update-ref")),
        Step::RejectedDropped => rules.rule("hang_after", json!(null)),
        _ => {}
    });
    let mem = r.lab.begin_on(&spy, seams);
    mem.repo.gc().expect("gc once the ref is gone");
    assert_eq!(drops(&spy).len(), 1);
    assert_eq!(collections(&spy), 2);
    r.assert_dropped("done", &[1], &[]);
    mem.assert_ok("done", r.last());
}

#[test]
fn t200_all_damaged_in_the_order_of_their_numbers() {
    let (r, spy) = damaged("rj-all", &[2, 9, 10], 3);
    let mem = r.lab.begin_on(&spy, Seams::default());
    let state = r.lab.state_text();
    mem.repo.gc().expect("gc once all are gone");
    let commits = [2, 9, 10].map(|n| (n, r.all[&n]));
    assert_eq!(drops(&spy), commits.map(|(n, commit)| dropping(n, commit)));
    let ids = commits.map(|(_, commit)| commit.to_string());
    assert_eq!(tested(&spy)[1..], ids);
    r.assert_dropped("all", &[2, 9, 10], &[]);
    assert_eq!(r.lab.state_text(), state);
}
