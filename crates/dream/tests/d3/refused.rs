//! What the checker refused, on one night and on three (T-D3-75).

use svapna_dream::{Decision, Op};
use svapna_memory::DeleteReason;

use crate::lab::*;
use crate::mem::NONE;

const FOUR: &str = "PA/pc000004";

/// A night whose operations with these keys were refused.
fn refusing(mem: &Mem, list: Vec<Decision>, ops: &[Op]) -> Night {
    let mut night = mem.night_of(list);
    let refused = ops.iter().map(|op| (op.key(), "badCharacter".to_owned()));
    night.refused = refused.collect();
    night
}

fn times(mem: &Mem, op: Op, refusals: u8) -> Vec<Decision> {
    let mut decision = mem.decide(op);
    decision.refusals = refusals;
    vec![decision]
}

#[test]
fn t75_three_nights() {
    let op = promote(FOUR);
    let mut mem = Mem::d();
    let mut list = times(&mem, op.clone(), 0);
    for night in 1..=2 {
        let out = refusing(&mem, list, std::slice::from_ref(&op)).run();
        assert_eq!(out.changed(), NONE);
        assert_eq!(out.waits(), ["Promote pc000004 badCharacter"]);
        assert_eq!(out.told(), ["waits pc000004 badCharacter"]);
        mem = out.mem.restart();
        list = mem.kept();
        assert_eq!(list[0].refusals, night);

        let mut quiet = mem.night_of(list.clone());
        quiet.without_memory = true;
        let kept = quiet.run().mem.kept();
        assert_eq!(kept[0].refusals, night, "no refusal, the same count");
    }
    let out = refusing(&mem, list, &[op]).run();
    assert_eq!(out.applied(), ["Delete pc000004"]);
    assert_eq!(out.told(), ["refusedThrice pc000004"]);
    let stone = out.mem.text("PA/tombstones/pc000004");
    assert_eq!(stone, crate::gold::T5);
    assert_eq!((out.mem.kept(), out.mem.item(FOUR)), (vec![], None));
}

#[test]
fn t75_the_third_time_it_works() {
    let mem = Mem::d();
    let out = mem.night_of(times(&mem, promote(FOUR), 2)).run();
    assert_eq!(out.applied(), ["Promote pc000004"]);
    assert_eq!(out.mem.kept(), []);
}

#[test]
fn t75_the_delete_waits_when_it_can_not_run() {
    let mem = Mem::d();
    let drop_it = delete(FOUR, DeleteReason::Dropped);
    let list = || times(&mem, promote(FOUR), 2);
    let mut without = refusing(&mem, list(), &[promote(FOUR)]);
    without.without_memory = true;
    let twice = refusing(&mem, list(), &[promote(FOUR), drop_it.clone()]);
    for (row, night, count) in [("no memory", without, 0), ("refused too", twice, 1)] {
        let out = night.run();
        assert_eq!(out.changed(), NONE, "{row}");
        let kept = out.mem.restart().kept();
        assert_eq!(kept.len(), 1, "{row}");
        assert_eq!((&kept[0].op, kept[0].refusals), (&drop_it, count), "{row}");
        let next = out.mem.night_of(kept).run();
        assert_eq!(next.applied(), ["Delete pc000004"], "{row}");
        assert_eq!(next.mem.item(FOUR), None, "{row}");
    }
}

#[test]
fn t75_the_users_file_is_not_dropped() {
    let mem = Mem::d().with(|mem| {
        mem.files
            .edit("PA/bench/pc000004", |node| node.protected = true);
    });
    let list = times(&mem, promote(FOUR), 2);
    let out = refusing(&mem, list, &[promote(FOUR)]).run();
    assert_eq!(out.changed(), NONE);
    assert_eq!(
        out.mem.text("PA/bench/pc000004"),
        mem.text("PA/bench/pc000004")
    );
    assert_eq!(out.told(), ["refusedThrice pc000004"]);
}

#[test]
fn t75_a_pinned_file_is_not_dropped() {
    let mem = Mem::d().with(|mem| {
        mem.files
            .edit("PA/bench/pc000004", |node| node.pinned = true);
    });
    let list = times(&mem, promote(FOUR), 2);
    let out = refusing(&mem, list, &[promote(FOUR)]).run();
    assert_eq!(out.changed(), NONE, "refused three times (OPS1)");
    assert_eq!(out.told(), ["refusedThrice pc000004"]);
    assert_eq!(out.mem.kept(), [], "never tried again");

    let other = mem.with(|mem| {
        mem.files
            .edit("PA/bench/pc000004", |node| node.title.push('x'));
    });
    let out = other.night([promote(FOUR)]).run();
    assert_eq!(out.changed(), NONE, "another text (OPS1 before OPS4)");
    assert_eq!(out.told(), ["kept pc000004"]);
}

#[test]
fn t75_every_dropped_one_has_a_line() {
    let new = bench("PA/pc000005", convention("new"));
    for op in [learn("PA/pc000002", [typed(1)]), new] {
        let mem = Mem::d();
        let id = op.key().1;
        let list = times(&mem, op.clone(), 2);
        let out = refusing(&mem, list, &[op]).run();
        assert_eq!((out.changed(), out.waits()), (vec![], vec![]), "{id}");
        assert_eq!(out.mem.kept(), [], "{id}: never tried again");
        assert_eq!(out.told(), [format!("refusedThrice {id}")], "{id}");
    }
}

#[test]
fn t75_two_of_one_memory_count_apart() {
    let mem = Mem::d();
    let ops = [promote(FOUR), learn(FOUR, [typed(1)])];
    let list = ops
        .iter()
        .flat_map(|op| times(&mem, op.clone(), 1))
        .collect();
    let out = refusing(&mem, list, &ops).run();
    let kept = out.mem.kept();
    assert_eq!(kept.len(), 2);
    assert!(kept.iter().all(|decision| decision.refusals == 2));
}
