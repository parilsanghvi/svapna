//! `has_pending` after each way a write can end (T-D1-65).

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use svapna_memory::{Action, Seams, Step};

use crate::h::*;
use crate::own::*;

#[test]
fn t65_before_inside_and_after_a_write() {
    let lab = Lab::trusted("pending");
    let spy = lab.spy();
    let gate = Gate::default();
    let mem = lab.open_on(&spy, gate.after(Step::PendingRecorded));
    let base = mem.at();
    assert!(!mem.repo.has_pending(), "a fresh memory");
    thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-G0"), Action::Create));
        gate.wait();
        let calls = spy.started().len();
        assert!(mem.repo.has_pending(), "after step 11");
        assert_eq!(spy.started().len(), calls, "it starts no process");
        gate.open();
        write.join().expect("join").expect("the write");
    });
    assert!(!mem.repo.has_pending(), "after the write");
}

#[test]
fn t65_a_file_that_cannot_be_cleared() {
    let lab = Lab::trusted("pending-stays");
    let frozen = Frozen::new(&lab);
    let mem = lab.opening().seams(frozen.after(Step::RefMoved)).open();
    let made = mem.wrote(&one("NODE-TEXT-G1"), Action::Create);
    assert!(mem.repo.has_pending(), "step 13 couldn't write");
    frozen.release();
    assert!(mem.repo.has_pending(), "nothing has written since");
    drop(mem);
    let mem = lab.open();
    mem.assert_ok("the restart", made);
    assert!(!mem.repo.has_pending(), "the restart");
}

#[test]
fn t65_a_later_write_in_the_same_process() {
    let lab = Lab::trusted("pending-later");
    let frozen = Frozen::new(&lab);
    let first = AtomicBool::new(true);
    let to = frozen.clone();
    let seams = after(Step::RefMoved, move || {
        if first.swap(false, Ordering::SeqCst) {
            to.take();
        }
    });
    let mem = lab.opening().seams(seams).open();
    mem.wrote(&one("NODE-TEXT-G2"), Action::Create);
    frozen.release();
    assert!(mem.repo.has_pending());
    let made = mem.wrote(&one("NODE-TEXT-G3"), Action::Edit);
    assert!(!mem.repo.has_pending());
    lab.assert_recorded("the later write", Some(made), None);
}

#[test]
fn t65_only_the_file_knows_then_a_fresh_start() {
    let lab = Lab::trusted("pending-fresh");
    let base = lab.mem.commit;
    lab.record(Some(base), Some((lab.outside(), base)));
    put(&lab.planted(), "x");
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    assert!(mem.repo.has_pending(), "a start that stopped early");
    assert_eq!(spy.started().len(), 0);
    mem.repo.start_fresh().expect("a fresh start");
    assert!(!mem.repo.has_pending(), "after a fresh start");
    std::fs::remove_file(lab.state_file()).expect("the state file");
    assert!(!mem.repo.has_pending(), "no file");
    put(&lab.state_file(), "not json");
    assert!(!mem.repo.has_pending(), "a file that can't be used");
}
