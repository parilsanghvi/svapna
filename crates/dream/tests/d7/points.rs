//! First sight, rewards, strikes and contradictions (T-D7-02 to 13).

use svapna_dream::reading::Cause;
use svapna_dream::{BenchState, Event, Label, Origin};

use crate::house::Home;
use crate::world::*;

const BAD: [Label; 3] = [Label::PassedAfterRetry, Label::Corrected, Label::Failed];

/// These memories and no day of work, so that no decay mixes with the points.
fn flat(ids: &[&str]) -> World {
    World::new(ids).worked(PA, &[])
}

/// CONV's score at the end of these nights.
#[track_caller]
fn ends(
    what: &str,
    world: World,
    start: u32,
    nights: std::ops::RangeInclusive<i64>,
    want: u32,
) -> Home {
    let home = Home::after(world, 0, &[(CONV, start)]).sleep(nights);
    assert_eq!(
        home.score(CONV),
        Some(want),
        "{what}: {:?}",
        home.about(CONV)
    );
    home
}

fn reward(task: usize) -> String {
    format!("score:{CONV}:reward:{}", tk(task))
}

fn blame(task: usize) -> String {
    format!("score:{CONV}:blame:{}", tk(task))
}

fn struck(task: usize) -> String {
    format!("strike:{CONV}:{}", tk(task))
}

fn against(who: &str) -> String {
    format!("score:{CONV}:contradicted:{who}")
}

#[track_caller]
fn delta(home: &Home, key: &str) -> i64 {
    match home.event(key) {
        Event::Score { delta, .. } => *delta,
        other => panic!("{key}: {other:?}"),
    }
}

#[track_caller]
fn dated(home: &Home, key: &str, want: i64) {
    let (Event::Score { day: got, .. }
    | Event::ScoreSet { day: got, .. }
    | Event::Strike { day: got, .. }) = home.event(key)
    else {
        panic!("{key} has no day");
    };
    assert_eq!(got.as_str(), day_text(want), "{key}");
}

#[test]
fn t02_the_first_night_charges_no_old_day() {
    let mut world = World::new(&[OWN]);
    world.start.get_mut(&id(OWN)).expect("it").in_root = false;
    world.days.insert(project(PA), (-90..400).collect());
    let mut home = Home::new(world);
    let night = home.night(0);
    let first = format!("scoreSet:{OWN}:first");
    dated(&home, &first, 0);
    assert!(night.keys.contains(&first));
    assert_eq!(home.score(OWN), Some(50_000));
    let home = home.sleep([1, 2]);
    assert_eq!(home.score(OWN), Some(49_500), "only DAY(1) has ended since");
}

#[test]
fn t02_a_lost_ledger_gives_all_fifty_again() {
    let ids = [CONV, PREF, RCONV, RPREF, PTR];
    let mut home = Home::new(World::new(&ids));
    let night = home.night(7);
    for node in ids {
        assert_eq!(home.score(node), Some(50_000));
        dated(&home, &format!("scoreSet:{node}:first"), 7);
    }
    let again = home.night(8);
    assert!(night.keys.iter().any(|key| key.ends_with(":first")));
    assert!(!again.keys.iter().any(|key| key.ends_with(":first")));
}

#[test]
fn t02_a_memory_the_user_makes_has_its_commits_day() {
    let made = |nights: &[i64]| {
        let world = World::new(&[PREF]).act(on(2, COMMIT), CONV, What::Make(false));
        let home = Home::after(world, 0, &[(PREF, 50_000)]);
        let home = home.sleep(nights.iter().copied());
        dated(&home, &format!("scoreSet:{CONV}:first"), 2);
        home.score(CONV)
    };
    assert_eq!(made(&[1, 2, 3]), Some(50_000));
    assert_eq!(made(&[1, 6]), Some(48_500));
    assert_eq!(made(&[1, 2, 3, 4, 5, 6]), Some(48_500));
}

#[test]
fn t02_no_score_for_an_index_or_a_bench() {
    let mut world = World::new(&[IDX, CONV]);
    world.start.get_mut(&id(CONV)).expect("it").live = false;
    let home = Home::new(world).sleep(0..5);
    assert_eq!((home.score(IDX), home.score(CONV)), (None, None));
    assert!(home.about(CONV).is_empty() && home.about(IDX).is_empty());
}

#[test]
fn t03_what_has_no_score_gets_no_event() {
    let world = flat(&[IDX, CONV, PREF, PTR])
        .task(Task::new(1, 1, Label::PassedFirst).declares(&[IDX, CONV]))
        .task(Task::new(2, 1, Label::Failed).blames(IDX))
        .task(Task::new(3, 1, Label::PassedFirst).declares(&[PREF]))
        .task(Task::new(4, 1, Label::PassedFirst).declares(&[PTR]))
        .act(on(2, COMMIT), PREF, What::Delete)
        .act(on(2, COMMIT), IDX, What::Place(false));
    let scores = [(CONV, 50_000), (PREF, 50_000), (PTR, 50_000)];
    let home = Home::after(world, 0, &scores).known_bench(PTR, BenchState::Stale, 0);
    let home = home.sleep(1..=5);
    assert_eq!(home.score(CONV), Some(55_000));
    assert_eq!(home.score(PTR), Some(55_000), "a hidden one has a score");
    assert_eq!(home.about(PREF), Vec::<String>::new());
    assert_eq!(
        home.about(IDX),
        [format!("placedByUser:{IDX}:{}", commit(2))]
    );
    let cause = home.event(&format!("cause:{}", tk(2)));
    assert!(matches!(cause, Event::Cause { node: None, .. }));
    assert!(!home.keys.iter().any(|key| key.starts_with("strike")));
}

#[test]
fn t03_words_against_a_memory_on_probation_take_nothing() {
    let mut world = flat(&[CONV]).against(on(1, WORDS), CONV, 1);
    world.start.get_mut(&id(CONV)).expect("it").live = false;
    let home = Home::new(world).sleep(1..=3);
    assert_eq!(home.score(CONV), None);
    assert_eq!(home.about(CONV), Vec::<String>::new());
}

#[test]
fn t05_rewards_by_label_and_place() {
    let rows = [
        (Label::PassedFirst, 55_000, 51_000),
        (Label::ReviewedClean, 52_000, 51_000),
        (Label::PassedAfterRetry, 50_000, 50_000),
        (Label::Corrected, 50_000, 50_000),
        (Label::Failed, 50_000, 50_000),
        (Label::NoSignal, 50_000, 50_000),
        (Label::Discarded, 50_000, 50_000),
        (Label::Abandoned, 50_000, 50_000),
    ];
    for (label, elsewhere, in_root) in rows {
        for (was_shown, is_weak) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut task = Task::new(1, 1, label).declares(&[CONV]);
            if was_shown {
                task = task.shows(&[CONV]);
            }
            if is_weak {
                task = task.weakened();
            }
            let want = match (was_shown, is_weak) {
                (_, true) => 50_000,
                (true, false) => in_root,
                (false, false) => elsewhere,
            };
            let what = format!("{label:?}, shown {was_shown}, weakened {is_weak}");
            let home = ends(&what, flat(&[CONV]).task(task), 50_000, 1..=5, want);
            assert_eq!(home.has(&reward(1)), want != 50_000, "{what}");
            if want != 50_000 {
                dated(&home, &reward(1), 4);
                assert_eq!(home.written(&reward(1)), Some(5));
            }
        }
    }
}

#[test]
fn t05_what_counts_as_used() {
    let passed = |n| Task::new(n, 1, Label::PassedFirst);
    let shown = flat(&[CONV]).task(passed(1).shows(&[CONV]).opens(&[CONV]));
    let home = ends("not declared", shown, 50_000, 1..=5, 50_000);
    assert!(!home.has(&reward(1)));

    let mut world = flat(&[CONV]).task(passed(1).declares(&[CONV]));
    world.start.get_mut(&id(CONV)).expect("it").in_root = true;
    ends("in the root tonight only", world, 50_000, 1..=5, 55_000);

    let world = flat(&[UPREF]).task(passed(1).declares(&[UPREF]).shows(&[UPREF]));
    let home = Home::after(world, 0, &[(UPREF, 50_000)]).sleep(1..=5);
    assert_eq!(home.score(UPREF), Some(51_000), "in the user's slot then");

    let three = (1..=3).fold(flat(&[CONV]), |world, n| {
        world.task(passed(n).declares(&[CONV]))
    });
    ends("three tasks", three, 50_000, 1..=5, 65_000);
    for start in [97_000, 100_000] {
        let world = flat(&[CONV]).task(passed(1).declares(&[CONV]));
        let home = ends("near the top", world, start, 1..=5, 100_000);
        assert_eq!(delta(&home, &reward(1)), 5_000);
    }
    let replies = flat(&[CONV]).source(on(1, WORDS), CONV, 7, 1, Origin::Reply);
    let home = ends("a reply", replies, 50_000, 1..=5, 50_000);
    assert_eq!(home.about(CONV), Vec::<String>::new());
}

fn three_failed() -> World {
    let failed = |n: usize| {
        let ended = i64::try_from(n).expect("small");
        Task::new(n, ended, Label::Failed).blames(CONV)
    };
    (1..=3).fold(flat(&[CONV]), |world, n| world.task(failed(n)))
}

#[test]
fn t07_one_two_and_three_strikes() {
    let first = ends("one", three_failed(), 60_000, 1..=5, 60_000);
    assert_eq!(first.about(CONV), [struck(1)]);
    let second = ends("two", three_failed(), 60_000, 1..=6, 40_000);
    assert_eq!(
        second.about(CONV),
        [struck(1), struck(2), blame(1), blame(2)]
    );
    let third = ends("three", three_failed(), 60_000, 1..=7, 30_000);
    let keys = [
        struck(1),
        struck(2),
        blame(1),
        blame(2),
        struck(3),
        blame(3),
    ];
    assert_eq!(third.about(CONV), keys);
    for n in 1..=3 {
        assert_eq!(delta(&third, &blame(n)), -10_000);
    }
}

#[test]
fn t07_more_strikes() {
    let failed = |n, ended| Task::new(n, ended, Label::Failed);
    let both = flat(&[CONV])
        .task(failed(1, 1).blames(CONV))
        .task(failed(2, 1).blames(CONV));
    ends("two in one night", both.clone(), 60_000, 1..=5, 40_000);
    let far = flat(&[CONV])
        .task(failed(1, 1).blames(CONV))
        .task(failed(2, 201).blames(CONV));
    ends("strikes don't lapse", far, 60_000, 1..=205, 40_000);
    ends("not below 0", both, 15_000, 1..=5, 0);
    let other = flat(&[CONV, PREF])
        .task(failed(1, 1).blames(CONV))
        .task(failed(2, 1).blames(PREF));
    let home = Home::after(other, 0, &[(CONV, 60_000), (PREF, 60_000)]).sleep(1..=5);
    assert_eq!(
        (home.score(CONV), home.score(PREF)),
        (Some(60_000), Some(60_000))
    );
    let one = |node: &str| home.state.nodes[&id(node)].strikes.len();
    assert_eq!((one(CONV), one(PREF)), (1, 1));
}

/// CONV has one strike of TK1; the second task ended on DAY(1).
#[track_caller]
fn blamed(what: &str, task: Task, is_struck: bool) {
    let world = flat(&[CONV]).task(task);
    let home = Home::after(world, 0, &[(CONV, 60_000)]).known_strike(CONV, 1, -3);
    let home = home.sleep(1..=5);
    let want = if is_struck { 40_000 } else { 60_000 };
    assert_eq!(home.score(CONV), Some(want), "{what}");
    assert_eq!(home.has(&struck(2)), is_struck, "{what}");
}

#[test]
fn t08_whom_a_cause_can_blame() {
    let task = |label| Task::new(2, 1, label).because(1, Cause::Memory, Some(CONV));
    blamed("a", task(Label::PassedAfterRetry).shows(&[CONV]), true);
    blamed("b", task(Label::Corrected).opens(&[CONV]), true);
    blamed("c", task(Label::Failed).declares(&[CONV]), true);
    blamed("d", task(Label::Failed), false);
    let mut world = flat(&[CONV]).task(task(Label::Failed));
    world.start.get_mut(&id(CONV)).expect("it").in_root = true;
    let home = Home::after(world, 0, &[(CONV, 60_000)]).known_strike(CONV, 1, -3);
    assert_eq!(home.sleep(1..=5).score(CONV), Some(60_000), "e");
    for label in [
        Label::PassedFirst,
        Label::ReviewedClean,
        Label::NoSignal,
        Label::Discarded,
        Label::Abandoned,
    ] {
        blamed("f", task(label).opens(&[CONV]), false);
    }
    for cause in [Cause::Model, Cause::Harness, Cause::Human, Cause::Unclear] {
        let task = Task::new(2, 1, Label::Failed).opens(&[CONV]);
        blamed("g", task.because(1, cause, None), false);
    }
    blamed("h", task(Label::Corrected).opens(&[CONV]).weakened(), true);
    blamed("i", task(Label::NoSignal).opens(&[CONV]).unread(), false);
}

/// CONV has one strike, and TK2 of DAY(1) was corrected.
fn waits(night: i64, final_in: i64, cause: Cause) -> Home {
    let node = (cause == Cause::Memory).then_some(CONV);
    let task = Task::new(2, 1, Label::Corrected).opens(&[CONV]);
    let task = task.because(night, cause, node).final_in(final_in);
    // The pin keeps the days, which are worked through, from costing anything.
    let mut world = World::new(&[CONV]).task(task);
    world.start.get_mut(&id(CONV)).expect("it").pinned = true;
    let home = Home::after(world, 0, &[(CONV, 60_000)]);
    home.known_strike(CONV, 1, -3)
}

#[test]
fn t09_a_cause_waits_for_its_label() {
    let mut home = waits(1, 6, Cause::Memory);
    let first = home.night(1);
    assert!(first.keys.contains(&format!("cause:{}", tk(2))));
    let home = home.sleep(2..=5);
    assert!(home.about(CONV).is_empty(), "a: {:?}", home.about(CONV));
    let home = home.sleep([6]);
    assert_eq!(home.about(CONV), [struck(2), blame(1), blame(2)]);
    dated(&home, &struck(2), 5);
    assert_eq!(home.score(CONV), Some(40_000));

    let home = waits(5, 5, Cause::Memory).sleep(1..=5);
    assert_eq!(home.score(CONV), Some(40_000), "c");
    dated(&home, &struck(2), 4);

    let home = waits(7, 5, Cause::Memory).sleep(1..=7);
    assert_eq!(home.written(&struck(2)), Some(7), "d");
    dated(&home, &struck(2), 6);
    assert_eq!(home.score(CONV), Some(40_000));

    let home = waits(1, 5, Cause::Unclear).sleep(1..=7);
    assert!(home.about(CONV).is_empty(), "e");
}

#[test]
fn t10_a_contradiction_and_strikes_in_any_order() {
    // Labels are final in NIGHT(5), NIGHT(6) and NIGHT(7).
    type Row = (&'static str, usize, i64, i64, [bool; 3], u32);
    let rows: [Row; 5] = [
        ("a", 1, 1, -25_000, [false, true, true], 15_000),
        ("b", 1, 5, -25_000, [false, true, true], 15_000),
        ("c", 2, 5, -25_000, [true, false, true], 15_000),
        ("d", 2, 8, -15_000, [true, true, true], 15_000),
        ("e", 9, 5, -25_000, [true, true, true], 5_000),
    ];
    for (row, task, found, taken, blamed, end) in rows {
        let world = three_failed().against(on(found, WORDS), CONV, task);
        let home = ends(row, world, 60_000, 1..=8, end);
        assert_eq!(delta(&home, &against(&tk(task))), taken, "{row}");
        for (n, is_blamed) in (1..=3).zip(blamed) {
            assert!(home.has(&struck(n)), "{row}: strike {n}");
            assert_eq!(home.has(&blame(n)), is_blamed, "{row}: blame {n}");
        }
    }
}

#[test]
fn t11_a_contradiction_takes_back_what_the_task_gave() {
    let passed = || Task::new(1, 1, Label::PassedFirst).declares(&[CONV]);
    let rows = [
        ("a", 60_000, 6, Some(5_000), -30_000, 35_000),
        ("b", 60_000, 3, None, -25_000, 35_000),
        ("c", 60_000, 5, None, -25_000, 35_000),
        ("d", 10_000, 3, None, -25_000, 0),
        ("e", 98_000, 6, Some(5_000), -30_000, 70_000),
    ];
    for (row, start, typed, gave, taken, end) in rows {
        let world = flat(&[CONV])
            .task(passed())
            .against(on(typed, WORDS), CONV, 1);
        // The words of row c are typed on the day whose points come after them.
        let world = if row == "c" {
            flat(&[CONV]).task(passed()).against_found(
                on(4, WORDS),
                CONV,
                &format!("t:{}", tk(1)),
                5,
            )
        } else {
            world
        };
        let home = ends(row, world, start, 1..=7, end);
        assert_eq!(delta(&home, &against(&tk(1))), taken, "{row}");
        assert_eq!(home.has(&reward(1)), gave.is_some(), "{row}");
    }
    let world = flat(&[CONV])
        .task(passed())
        .act(on(6, COMMIT), CONV, What::Restore)
        .against(on(7, WORDS), CONV, 1);
    let home = ends("f", world, 40_000, 1..=7, 25_000);
    assert_eq!(delta(&home, &against(&tk(1))), -25_000);
    let world = flat(&[CONV])
        .task(passed().shows(&[CONV]))
        .against(on(6, WORDS), CONV, 1);
    let home = ends("g", world, 60_000, 1..=6, 35_000);
    assert_eq!(delta(&home, &against(&tk(1))), -26_000);
}

#[test]
fn t12_when_a_contradiction_counts() {
    let late = Task::new(1, 10, Label::NoSignal).declares(&[CONV]);
    let world = flat(&[CONV])
        .task(late.clone())
        .against(on(10, WORDS), CONV, 1);
    let mut home = Home::after(world.clone(), 8, &[(CONV, 50_000)]).sleep([9]);
    home.night(10);
    assert_eq!(home.score(CONV), Some(25_000), "a");
    dated(&home, &against(&tk(1)), 10);
    let world = world.against(on(12, WORDS), CONV, 1);
    let home = Home::after(world, 8, &[(CONV, 50_000)]).sleep(9..=13);
    assert_eq!(home.score(CONV), Some(25_000), "b");

    let two = flat(&[CONV])
        .against(on(3, WORDS), CONV, 1)
        .against(on(4, WORDS), CONV, 2);
    ends("c", two, 50_000, 1..=4, 0);
    for label in [Label::NoSignal, Label::Discarded, Label::Abandoned] {
        let task = Task::new(1, 1, label);
        let world = flat(&[CONV]).task(task).against(on(1, WORDS), CONV, 1);
        ends("d", world, 50_000, 1..=6, 25_000);
    }
    let item = "l:w0000009";
    let world = flat(&[CONV]).against_found(on(1, WORDS), CONV, item, 1);
    let home = ends("e", world, 50_000, 1..=2, 25_000);
    assert!(home.has(&against("w0000009")));

    let world = flat(&[CONV]).source(on(1, WORDS), CONV, 1, 1, Origin::Pasted);
    ends("f", world, 50_000, 1..=3, 50_000);

    let world = World::new(&[CONV]).against_found(on(10, WORDS), CONV, "t:x", 12);
    let home = Home::after(world, 9, &[(CONV, 50_000)]).sleep(10..=12);
    dated(&home, &against("x"), 11);
    assert_eq!(home.written(&against("x")), Some(12), "g");

    for node in [PIN, OWN] {
        let world = flat(&[node]).against(on(1, WORDS), node, 1);
        let home = Home::after(world, 0, &[(node, 50_000)]).sleep(1..=3);
        assert_eq!(home.score(node), Some(25_000), "h");
        assert_eq!(home.about(node).len(), 1, "h");
        assert_eq!(home.ops(), Vec::<(i64, String)>::new());
    }
    let world = flat(&[CONV, PREF])
        .against(on(1, WORDS), CONV, 1)
        .against(on(1, WORDS), PREF, 1);
    let home = Home::after(world, 0, &[(CONV, 50_000), (PREF, 50_000)]).sleep(1..=2);
    assert_eq!(
        (home.score(CONV), home.score(PREF)),
        (Some(25_000), Some(25_000)),
        "i"
    );

    let world = flat(&[CONV]).against(on(10, LATE), CONV, 1);
    let home = Home::after(world, 9, &[(CONV, 50_000)]).sleep(10..=11);
    assert_eq!(home.written(&against(&tk(1))), Some(11), "j");
    dated(&home, &against(&tk(1)), 10);

    let world = flat(&[PREF])
        .act(on(5, COMMIT), CONV, What::Make(false))
        .against_found(on(3, WORDS), CONV, &format!("t:{}", tk(1)), 6);
    let home = Home::after(world, 0, &[(PREF, 50_000)]).sleep(1..=7);
    assert_eq!(home.score(CONV), Some(50_000), "k");
}

#[test]
fn t13_old_tasks_give_nothing() {
    let passed = |n, ended| Task::new(n, ended, Label::PassedFirst).declares(&[OWN]);
    let mut world = flat(&[OWN]);
    world.start.get_mut(&id(OWN)).expect("it").in_root = false;
    for n in 0..20 {
        let ended = -60 + 3 * i64::try_from(n).expect("small");
        world = world.task(passed(n, ended).final_in(ended.rem_euclid(4)));
    }
    let blamed = |n| {
        let task = Task::new(n, -2, Label::Failed).opens(&[OWN]);
        task.because(0, Cause::Memory, Some(OWN))
    };
    let world = world.task(passed(30, 0)).task(blamed(40)).task(blamed(41));
    let home = Home::new(world.clone()).sleep(0..=6);
    assert_eq!(home.score(OWN), Some(50_000));
    assert!(home.about(OWN).is_empty(), "{:?}", home.about(OWN));
    let labels = home.keys.iter().filter(|key| key.starts_with("label:"));
    assert_eq!(labels.count(), 23);
    let causes = home.keys.iter().filter(|key| key.starts_with("cause:"));
    assert_eq!(causes.count(), 2);
    let home = Home::new(world.task(passed(31, 1))).sleep(0..=5);
    assert_eq!(home.score(OWN), Some(55_000), "c");
    dated(&home, &format!("score:{OWN}:reward:{}", tk(31)), 4);
}

#[test]
fn t13_only_work_after_the_first_day_counts() {
    let passed = |n, ended| Task::new(n, ended, Label::PassedFirst).declares(&[CONV]);
    let world = flat(&[PREF])
        .act(on(5, 8 * 60), CONV, What::Make(false))
        .task(passed(1, 5))
        .task(passed(2, 6));
    let home = Home::after(world, 0, &[(PREF, 50_000)]).sleep(1..=12);
    assert!(!home.has(&reward(1)) && home.has(&reward(2)), "e");

    let world = (5..=8).fold(flat(&[CONV]), |world, ended| {
        world.task(passed(usize::try_from(ended).expect("small"), ended))
    });
    let home = Home::new(world).sleep(7..=13);
    assert_eq!(home.about(CONV), [reward(8)], "f");
    assert_eq!(home.score(CONV), Some(55_000));
}

#[test]
fn t08_every_bad_label_strikes_once() {
    for label in BAD {
        let world = flat(&[CONV]).task(Task::new(1, 1, label).blames(CONV));
        let home = ends("a first strike", world, 60_000, 1..=9, 60_000);
        assert_eq!(home.about(CONV), [struck(1)]);
    }
}
