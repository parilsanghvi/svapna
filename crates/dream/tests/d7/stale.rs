//! Code that is gone (T-D7-43, 44, 46, 48 to 50), with the answers of the looks scripted.

use svapna_dream::BenchState::{Deletion, Stale};
use svapna_dream::scores::is_gone;
use svapna_dream::{Event, Label, Origin};
use svapna_memory::{AtCommit, AtTip, RefState, SymbolState, Unchecked};

use crate::house::Home;
use crate::world::*;

const GONE: Option<bool> = Some(true);
const FOUND: Option<bool> = Some(false);

fn ptr(answers: &[(i64, Option<bool>)]) -> Home {
    home(World::new(&[PTR]).code(PTR, answers), 40_000)
}

fn home(world: World, score: u32) -> Home {
    Home::after(world, 0, &[(PTR, score)])
}

fn hidden(night: i64) -> (i64, String) {
    (night, format!("benchStale {PTR}"))
}

fn back(night: i64) -> (i64, String) {
    (night, format!("unbench {PTR}"))
}

fn deleted(night: i64) -> (i64, String) {
    (night, format!("delete {PTR} stale"))
}

fn state(at_commit: AtCommit, at_tip: AtTip, symbol: SymbolState) -> RefState {
    RefState {
        at_commit,
        at_tip,
        tip: None,
        symbol,
    }
}

#[test]
fn t43_what_a_look_says() {
    let of = |at_tip| state(AtCommit::Present, at_tip, SymbolState::None);
    let present = of(AtTip::Present);
    let missing = of(AtTip::PathMissing);
    let late = of(AtTip::Unchecked(Unchecked::TimedOut));
    let symbol = |symbol| state(AtCommit::Present, AtTip::Present, symbol);
    let away = state(AtCommit::CommitMissing, AtTip::Present, SymbolState::None);
    let nowhere = of(AtTip::Unchecked(Unchecked::NoDefaultBranch));
    let rows = [
        ("a", vec![present.clone()], FOUND),
        ("b", vec![missing.clone()], GONE),
        ("c", vec![missing.clone(), present.clone()], FOUND),
        ("d", vec![missing.clone(), missing.clone()], GONE),
        ("e", vec![missing.clone(), late.clone()], None),
        ("f", vec![symbol(SymbolState::Missing)], GONE),
        ("g", vec![symbol(SymbolState::NotCheckedYet)], FOUND),
        ("h", vec![away], FOUND),
        ("i", vec![of(AtTip::None)], None),
        ("j", vec![nowhere], None),
        ("found and no answer", vec![late, present], FOUND),
        ("no reference", vec![], None),
    ];
    for (row, states, want) in rows {
        assert_eq!(is_gone(&states), want, "{row}");
    }
}

#[test]
fn t43_one_line_with_ids_only() {
    let world = World::new(&[PTR, PTR2, CONV])
        .code(PTR, &[(3, GONE)])
        .code(PTR2, &[(3, FOUND)])
        .code(CONV, &[(3, None)]);
    let scores = [(PTR, 40_000), (PTR2, 40_000), (CONV, 40_000)];
    let home = Home::after(world, 1, &scores).sleep([3]);
    let event = home.event(&format!("look:{PA}:{}", day_text(2)));
    let want = format!(
        r#"{{"kind":"look","project":"{PA}","day":"2026-12-24","stale":["ptr00001"],"found":["ptr00002"]}}"#
    );
    assert_eq!(serde_json::to_string(event).expect("json"), want);
}

#[test]
fn t44_two_looks_on_two_days() {
    let stays = |row: &str, answers: &[(i64, Option<bool>)], until: i64| {
        let home = ptr(answers).sleep(1..=until);
        assert!(home.ops().is_empty(), "{row}: {:?}", home.ops());
        home
    };
    stays("a", &[(3, GONE), (4, None)], 10);

    let mut twice = ptr(&[(3, GONE)]).sleep(1..=3);
    let again = twice.run(on(3, LATE));
    assert!(again.keys.is_empty() && again.ops.is_empty(), "b");

    let home = ptr(&[(3, GONE)]).sleep(1..=4);
    assert_eq!(home.ops(), [hidden(4)], "c");
    let key = format!("bench:{PTR}:stale:{}", day_text(3));
    let Event::Bench { since, from, .. } = home.event(&key) else {
        panic!("a bench");
    };
    assert_eq!(
        (since.as_str(), from.as_str()),
        (&*day_text(3), &*day_text(3)),
        "c"
    );

    let home = ptr(&[(3, GONE), (4, None), (5, GONE)]).sleep(1..=5);
    assert_eq!(home.ops(), [hidden(5)], "d");
    let between = [(3, GONE), (4, FOUND), (5, GONE)];
    stays("e", &between, 5);
    assert_eq!(ptr(&between).sleep(1..=6).ops(), [hidden(6)], "e");

    let world = World::new(&[PTR]).code(PTR, &[(3, GONE)]).quiet([3]);
    let home = home_of_f(world);
    assert_eq!(home.ops(), [hidden(5)], "f");
    assert_eq!(
        home.nights[&4]
            .keys
            .iter()
            .filter(|key| key.starts_with("look"))
            .count(),
        0
    );

    let world = World::new(&[PTR])
        .code(PTR, &[(3, GONE), (4, None), (5, GONE)])
        .act(on(4, LATE), PTR, What::Recode);
    let five = self::home(world, 40_000).sleep(1..=5);
    assert!(five.has(&format!("codeChanged:{PTR}:{}", commit(1))), "i");
    assert!(five.ops().is_empty() && five.told().is_empty(), "i");
    let six = five.sleep([6]);
    assert!(six.ops().is_empty() && six.is_live(PTR), "i");
    assert_eq!(six.told(), [(6, format!("codeGone {PTR}"))], "i");
}

fn home_of_f(world: World) -> Home {
    home(world, 40_000).sleep(1..=5)
}

#[test]
fn t46_found_again() {
    let answers = [(3, GONE), (12, FOUND)];
    let home = |last| ptr(&answers).sleep(1..=last);
    assert_eq!(home(4).score(PTR), Some(38_500));
    for n in 5..=12 {
        assert_eq!(home(n).score(PTR), Some(38_500), "hidden days cost nothing");
    }
    let night = home(12);
    assert_eq!(night.ops(), [hidden(4), back(12)]);
    let last = night.nights[&12].keys.last().cloned();
    assert_eq!(last, Some(format!("bench:{PTR}:none:{}", day_text(11))));
    assert!(
        !night
            .keys
            .iter()
            .any(|key| key.starts_with("scoreSet") && !key.ends_with("first"))
    );
    let after = home(13);
    assert_eq!(after.score(PTR), Some(38_000));
    assert!(after.is_live(PTR) && !after.mem[&id(PTR)].in_root);
}

#[test]
fn t48_deleted_after_30_days_as_stale() {
    let run = |world: World, last: i64| home(world, 40_000).sleep(1..=last).ops();
    let world = |answers: &[(i64, Option<bool>)]| World::new(&[PTR]).code(PTR, answers);
    let gone = || world(&[(3, GONE)]);
    assert_eq!(run(gone(), 40), [hidden(4), deleted(34)], "a");
    let silent = world(&[(3, GONE), (20, None), (37, GONE)]);
    assert_eq!(run(silent, 40), [hidden(4), deleted(37)], "b");
    let said = |origin| gone().source(on(20, WORDS), PTR, 7, 20, origin);
    let home = home(said(Origin::Typed), 40_000).sleep(1..=60);
    assert_eq!(home.ops(), [hidden(4), deleted(51)], "c");
    let key = format!("bench:{PTR}:stale:{}", day_text(20));
    let Event::Bench { since, from, .. } = home.event(&key) else {
        panic!("a bench");
    };
    assert_eq!(
        (since.as_str(), from.as_str()),
        (&*day_text(3), &*day_text(20)),
        "c"
    );
    assert_eq!(home.written(&key), Some(20), "c");
    assert_eq!(home.told(), [(20, format!("codeGone {PTR}"))], "c");
    assert_eq!(run(said(Origin::Reply), 40), [hidden(4), deleted(34)], "d");
    assert_eq!(
        run(world(&[(3, GONE), (34, FOUND)]), 40),
        [hidden(4), back(34)],
        "e"
    );
    assert_eq!(run(gone().quiet(15..25), 50), [hidden(4), deleted(44)], "f");
    let task = Task::new(1, 5, Label::PassedFirst).declares(&[PTR]);
    let task = task.between(on(3, 600), on(5, 700));
    let used = self::home(gone().task(task), 40_000).sleep(1..=40);
    assert_eq!(used.ops(), [hidden(4), deleted(34)], "g");
    assert!(used.has(&format!("score:{PTR}:reward:{}", tk(1))), "g");
}

#[test]
fn t49_stale_and_fading_at_once() {
    let words = |answers: &[(i64, Option<bool>)]| {
        let world = World::new(&[PTR]).code(PTR, answers);
        home(world.against(on(6, WORDS), PTR, 1), 30_000)
    };
    let a = words(&[(3, GONE)]).sleep(1..=12);
    assert_eq!((a.score(PTR), a.is_live(PTR)), (Some(3_500), false), "a");
    assert_eq!(a.bench(PTR).map(|bench| bench.0), Some(Stale), "a");
    assert!(!a.keys.iter().any(|key| key.contains(":deletion:")), "a");
    let b = words(&[(3, GONE), (12, FOUND)]).sleep(1..=50);
    assert!(
        b.has(&format!("bench:{PTR}:deletion:{}", day_text(12))),
        "b"
    );
    let ops = [hidden(4), back(12), (43, format!("delete {PTR} faded"))];
    assert_eq!(b.ops(), ops, "b");
    let world = World::new(&[PTR]).code(PTR, &[(20, GONE)]);
    let c = home(world, 21_000).sleep(1..=55);
    assert!(c.has(&format!("bench:{PTR}:deletion:{}", day_text(3))), "c");
    assert!(c.has(&format!("bench:{PTR}:stale:{}", day_text(20))), "c");
    assert_eq!(c.ops(), [hidden(21), deleted(51)], "c");
    let world = World::new(&[PTR]).code(PTR, &[(33, GONE)]);
    let d = home(world, 21_000).sleep(1..=40);
    assert_eq!(d.ops(), [hidden(34)], "d: 30 days since DAY(3) end tonight");
}

#[test]
fn t50_gone_code_of_a_memory_the_user_keeps() {
    let world = |change: fn(&mut Start)| {
        let mut world = World::new(&[PTR]).code(PTR, &[(3, GONE)]);
        change(world.start.get_mut(&id(PTR)).expect("it"));
        world
    };
    let pinned = |start: &mut Start| start.pinned = true;
    let own = |start: &mut Start| start.by_user = true;
    let says = |what: &str| format!("{what} {PTR}");
    let a = home(world(pinned), 40_000).sleep(1..=63);
    assert_eq!(a.told(), [(4, says("codeGone"))], "a");
    assert!(a.ops().is_empty() && a.about(PTR).is_empty(), "a");
    assert_eq!(a.score(PTR), Some(40_000), "a");
    let mut placed = home(world(|_| {}), 40_000);
    placed.known_placed(PTR, -20);
    for (row, home) in [("b", home(world(own), 40_000)), ("d", placed)] {
        let home = home.sleep(1..=63);
        assert_eq!(home.told()[0], (4, says("codeGone")), "{row}");
        assert_eq!(home.told().len(), 1, "{row}");
        assert_eq!(
            home.about(PTR),
            [format!("bench:{PTR}:deletion:{}", day_text(41))],
            "{row}"
        );
        assert!(home.ops().is_empty(), "{row}");
    }
    let restored = world(|_| {}).act(on(6, COMMIT), PTR, What::Restore);
    let e = home(restored, 40_000).sleep(1..=63);
    assert_eq!(e.ops(), [hidden(4)], "e");
    assert!(e.is_live(PTR), "e");
    assert!(e.has(&format!("bench:{PTR}:none:{}", day_text(6))), "e");

    let unpinned = world(pinned).act(on(30, COMMIT), PTR, What::Unpin);
    let home = home(unpinned, 40_000).sleep(1..=31);
    assert_eq!(home.ops(), [hidden(30)]);
}

#[test]
fn t50_a_hidden_one_that_is_pinned_from_outside() {
    let world = World::new(&[PTR]).code(PTR, &[(3, GONE)]);
    let mut home = home(world, 40_000).sleep(1..=5);
    assert_eq!(home.ops(), [hidden(4)]);
    home.mem.get_mut(&id(PTR)).expect("it").pinned = true;
    let home = home.sleep(6..=63);
    assert_eq!(home.ops(), [hidden(4)], "never deleted");
    let below = format!("belowLine {PTR}");
    assert!(
        !home.told().iter().any(|(_, what)| *what == below),
        "it has 38 points"
    );
}

#[test]
fn t44_a_fall_and_no_bench_are_the_same_to_a_look() {
    let world = World::new(&[PTR]).code(PTR, &[(3, GONE)]);
    let home = home(world, 20_000)
        .known_bench(PTR, Deletion, -2)
        .sleep(1..=4);
    assert_eq!(home.bench(PTR).map(|bench| bench.0), Some(Stale));
}

#[test]
fn t49_found_again_under_the_line_and_nights_are_missed() {
    let world = World::new(&[PTR])
        .code(PTR, &[(3, GONE), (7, FOUND)])
        .against(on(5, WORDS), PTR, 9)
        .task(Task::new(1, 7, Label::NoSignal).declares(&[PTR]))
        .task(Task::new(2, 8, Label::PassedFirst).declares(&[PTR]));
    let on_time = home(world.clone(), 30_000).sleep(1..=11);
    let missed = home(world, 30_000).sleep((1..=7).chain([11]));
    let since = |home: &Home| home.bench(PTR).map(|bench| bench.1);
    assert_eq!(
        since(&on_time),
        Some(day_text(7)),
        "{:?}",
        on_time.about(PTR)
    );
    assert_eq!(since(&missed), Some(day_text(7)), "{:?}", missed.about(PTR));
    for home in [on_time, missed] {
        assert_eq!(home.sleep([12]).score(PTR), Some(35_000), "used on DAY(8)");
    }
}

#[test]
fn t49_found_again_before_a_quiet_day_and_nights_are_missed() {
    let world = World::new(&[PTR])
        .quiet([7])
        .code(PTR, &[(3, GONE), (7, FOUND)])
        .against(on(5, WORDS), PTR, 9)
        .task(Task::new(1, 8, Label::PassedFirst).declares(&[PTR]));
    for nights in [vec![8, 9, 10, 11], vec![11]] {
        let home = home(world.clone(), 30_000).sleep((1..=7).chain(nights.clone()));
        let since = home.bench(PTR).map(|bench| bench.1);
        let about = home.about(PTR);
        assert_eq!(since, Some(day_text(7)), "{nights:?}: {about:?}");
        assert_eq!(home.sleep([12]).score(PTR), Some(35_000), "{nights:?}");
    }
}

#[test]
fn t49_the_day_before_it_was_found_is_not_looked_at_again() {
    let world = World::new(&[PTR])
        .quiet([6])
        .code(PTR, &[(3, GONE), (7, FOUND)])
        .against(on(6, WORDS), PTR, 9);
    let home = home(world, 30_000).sleep([1, 2, 3, 4, 5, 7, 8]);
    assert!(home.has(&format!("bench:{PTR}:none:{}", day_text(6))));
    let since = home.bench(PTR).map(|bench| bench.1);
    assert_eq!(since, Some(day_text(7)), "{:?}", home.about(PTR));
}
