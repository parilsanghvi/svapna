//! Days in their order, on time and after missed nights (T-D7-19 to 24, 59 to 61).

use std::ops::RangeInclusive;

use svapna_dream::BenchState::{Deletion, Stale};
use svapna_dream::{Event, Label};

use crate::house::Home;
use crate::world::*;

fn passed(n: usize, ended: i64) -> Task {
    Task::new(n, ended, Label::PassedFirst).declares(&[CONV])
}

fn no_signal(n: usize, ended: i64) -> Task {
    Task::new(n, ended, Label::NoSignal).declares(&[CONV])
}

fn failed(n: usize, ended: i64) -> Task {
    Task::new(n, ended, Label::Failed).blames(CONV)
}

fn conv() -> World {
    World::new(&[CONV])
}

/// The day and the first counted day of a bench, as text.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it is compared with a bench that may be missing"
)]
fn benched(since: i64, from: i64) -> Option<(svapna_dream::BenchState, String, String)> {
    Some((Deletion, day_text(since), day_text(from)))
}

/// NIGHT(11) of a home that is worked through up to DAY(9).
#[track_caller]
fn one_day(row: &str, home: Home, story: &[&str], want: u32) -> Home {
    let home = home.sleep([11]);
    assert_eq!(home.story(CONV), story, "{row}");
    assert_eq!(home.score(CONV), Some(want), "{row}");
    home
}

#[test]
fn t19_inside_one_day() {
    let at = |world: World, score| Home::after(world, 9, &[(CONV, score)]);
    let late_words = || conv().against(on(10, LATE), CONV, 9);
    let world = conv()
        .act(on(10, COMMIT), CONV, What::Restore)
        .task(passed(1, 7));
    one_day(
        "a",
        at(world, 30_000),
        &["cleared", "restore", "reward"],
        55_000,
    );
    let world = conv().task(passed(1, 7));
    one_day("b", at(world, 100_000), &["reward", "decay"], 99_500);
    let world = late_words().task(passed(1, 7));
    let words = ["contradicted", "reward", "decay", "deletion"];
    let home = one_day("c", at(world, 10_000), &words, 4_500);
    assert_eq!(home.bench(CONV), benched(10, 10), "c");
    let world = conv().task(passed(1, 4).final_in(11));
    let low = at(world.clone(), 15_000).known_bench(CONV, Deletion, 5);
    let home = one_day("d", low, &["reward", "decay"], 19_500);
    assert_eq!(home.bench(CONV), benched(5, 5), "d");
    let low = at(world, 15_500).known_bench(CONV, Deletion, 5);
    let home = one_day("e", low, &["reward", "decay", "none"], 20_000);
    assert_eq!(home.bench(CONV), None, "e");
    let world = late_words().act(on(10, COMMIT), CONV, What::Pin);
    let home = one_day("f", at(world, 30_000), &["contradicted"], 5_000);
    assert_eq!(home.bench(CONV), None, "f");
    let world = late_words().act(on(10, COMMIT), CONV, What::Restore);
    let words = ["cleared", "restore", "contradicted"];
    one_day("g", at(world, 30_000), &words, 25_000);
    let world = conv().task(passed(1, 5).final_in(11)).task(failed(2, 7));
    one_day(
        "h",
        at(world, 99_000),
        &["reward", "strike", "decay"],
        99_500,
    );
}

#[test]
fn t19_tasks_of_one_day_go_by_their_end_and_then_by_id() {
    let at = |n, from, to| passed(n, 7).between(on(7, from), on(7, to));
    let bad = |n, from, to| failed(n, 7).between(on(7, from), on(7, to));
    let first = "reward,strike,blame,blame,decay";
    let last = "strike,blame,blame,reward,decay";
    let rows = [
        (at(5, 600, 700), bad(4, 610, 710), first, 79_500),
        (at(4, 610, 710), bad(5, 600, 700), last, 83_500),
        (at(4, 600, 700), bad(5, 600, 700), first, 79_500),
        (at(5, 600, 700), bad(4, 600, 700), last, 83_500),
    ];
    for (good, bad, story, want) in rows {
        let world = conv().task(good).task(bad);
        let home = Home::after(world, 9, &[(CONV, 99_000)]).known_strike(CONV, 1, 3);
        let home = home.sleep([11]);
        assert_eq!(home.story(CONV).join(","), story);
        assert_eq!(home.score(CONV), Some(want), "{story}");
    }
}

/// The same history with every night, and with those that weren't missed; both end the same but for `from`.
#[track_caller]
fn both(what: &str, home: &Home, last: i64, missed: RangeInclusive<i64>) -> [Home; 2] {
    let first = home.begins + 1;
    let all = home.clone().sleep(first..=last);
    let nights = (first..=last).filter(|n| !missed.contains(n));
    let few = home.clone().sleep(nights);
    assert_eq!(all.standings(), few.standings(), "{what}");
    assert_eq!(all.keys, few.keys, "{what}");
    [all, few]
}

#[test]
fn t20_three_missed_nights() {
    let world = World::new(&[CONV, PREF])
        .task(passed(1, 1))
        .task(failed(2, 2))
        .task(Task::new(3, 3, Label::Corrected).blames(CONV))
        .act(on(5, COMMIT), PREF, What::Pin)
        .act(on(6, COMMIT), PREF, What::Unpin);
    let home = Home::after(world, 0, &[(CONV, 34_000), (PREF, 50_000)]);
    let [a, b] = both("t20", &home, 8, 2..=7);
    let rows = [
        (1, 34_000, 49_750),
        (3, 33_000, 49_250),
        (4, 37_500, 49_000),
        (5, 37_000, 49_000),
        (6, 16_500, 48_750),
        (7, 16_000, 48_500),
    ];
    for (n, conv, pref) in rows {
        let then = home.clone().sleep(1..=n + 1);
        let scores = (then.score(CONV), then.score(PREF));
        assert_eq!(scores, (Some(conv), Some(pref)), "DAY({n})");
    }
    assert_eq!(a.bench(CONV), benched(6, 6));
    assert_eq!(b.bench(CONV), benched(6, 7));
    let days = b.nights[&8].events.iter().filter_map(|event| match event {
        svapna_dream::Event::Decay { day, .. } => Some(day.clone()),
        _ => None,
    });
    let days: Vec<_> = days.collect();
    assert_eq!(days, (1..=7).map(day).collect::<Vec<_>>(), "day by day");
}

#[test]
fn t21_the_30_days_start_with_the_night_that_wrote_the_bench() {
    let rows: [(&str, Vec<i64>, i64, i64); 4] = [
        ("a", (1..=50).collect(), 3, 34),
        ("b", [1].into_iter().chain(6..=50).collect(), 5, 36),
        ("c", [1].into_iter().chain(33..=70).collect(), 32, 63),
        ("d", (1..20).chain(41..=50).collect(), 3, 41),
    ];
    for (row, nights, from, deleted) in rows {
        let mut home = Home::after(conv(), 0, &[(CONV, 21_000)]);
        for n in nights {
            home.night(n);
            if n > from && n < deleted {
                assert_eq!(home.bench(CONV), benched(3, from), "{row}");
            }
        }
        let want = [(deleted, format!("delete {CONV} faded"))];
        assert_eq!(home.ops(), want, "{row}");
    }
}

/// RCONV, shown to each day's task until DAY(3), and used on DAY(4).
fn left_the_root() -> World {
    let mut world = World::new(&[RCONV]);
    for one in 1..=9 {
        let mut task = Task::new(
            usize::try_from(one).expect("small") + 50,
            one,
            Label::NoSignal,
        );
        if one <= 3 {
            task = task.shows(&[RCONV]);
        }
        world = world.task(task);
    }
    world.task(Task::new(1, 4, Label::NoSignal).declares(&[RCONV]))
}

#[test]
fn t22_a_fall_and_a_rescue_inside_the_gap() {
    let home = Home::after(left_the_root(), 0, &[(RCONV, 20_500)]);
    let [a, b] = both("t22", &home, 10, 2..=9);
    let scores = [
        20_250, 20_000, 19_750, 19_750, 19_250, 18_750, 35_000, 34_500, 34_000,
    ];
    for (n, want) in (1..).zip(scores) {
        let then = home.clone().sleep(1..=n + 1);
        assert_eq!(then.score(RCONV), Some(want), "DAY({n})");
    }
    assert!(a.has(&format!("bench:{RCONV}:deletion:{}", day_text(3))));
    assert!(a.has(&format!("scoreSet:{RCONV}:rescue:{}", tk(1))));
    assert!(a.has(&format!("bench:{RCONV}:none:{}", day_text(7))));
    assert_eq!(a.ops(), [(4, format!("demote {RCONV}"))]);
    assert_eq!(b.ops(), [(10, format!("demote {RCONV}"))]);
    assert_eq!(a.mem, b.mem, "both stand in the same place");
}

#[test]
fn t22_what_the_user_keeps_isnt_moved_after_the_gap() {
    for what in [What::Pin, What::Reword] {
        let world = left_the_root().act(on(6, COMMIT), RCONV, what);
        let home = Home::after(world, 0, &[(RCONV, 20_500)]).sleep([1, 10]);
        assert!(home.has(&format!("bench:{RCONV}:deletion:{}", day_text(3))));
        assert!(home.ops().is_empty(), "{what:?}: {:?}", home.ops());
    }
}

#[test]
fn t23_what_missed_nights_dont_change() {
    let world = conv().against(on(10, WORDS), CONV, 1).task(passed(2, 11));
    let home = Home::after(world, 7, &[(CONV, 30_500)]);
    let [a, b] = both("a", &home, 15, 10..=14);
    assert_eq!(home.sleep(8..=11).score(CONV), Some(4_000), "a");
    let rescued = format!("scoreSet:{CONV}:rescue:{}", tk(2));
    let fell = format!("bench:{CONV}:deletion:{}", day_text(10));
    assert!(a.has(&rescued) && a.score(CONV) == Some(35_000), "a");
    let from = |home: &Home| match home.event(&fell) {
        svapna_dream::Event::Bench { from, .. } => from.as_str().to_owned(),
        other => panic!("{other:?}"),
    };
    assert_eq!((from(&a), from(&b)), (day_text(10), day_text(14)));

    let world = conv().again(on(11, WORDS), CONV, 7);
    let home = Home::after(world, 7, &[(CONV, 20_500)]);
    let [a, _] = both("b", &home, 15, 10..=14);
    let then = home.sleep(8..=11);
    assert_eq!(then.score(CONV), Some(19_000), "b");
    assert_eq!(then.bench(CONV), benched(9, 9), "b");
    let key = format!("scoreSet:{CONV}:rescue:{CH1}:7");
    assert_eq!(
        (a.written(&key), a.score(CONV)),
        (Some(12), Some(33_500)),
        "b"
    );

    let world = conv()
        .against(on(10, WORDS), CONV, 1)
        .act(on(10, LATE), CONV, What::Restore);
    let home = Home::after(world, 8, &[(CONV, 40_000)]);
    let [a, _] = both("c", &home, 12, 10..=10);
    assert_eq!(a.score(CONV), Some(49_500), "c");

    let words = format!("t:{}", tk(1));
    let world = World::new(&[PREF])
        .against_found(on(3, WORDS), CONV, &words, 3)
        .act(on(5, COMMIT), CONV, What::Make(false));
    let home = Home::after(world, 2, &[(PREF, 50_000)]);
    for nights in [vec![3, 4, 5, 6], vec![6]] {
        let home = home.clone().sleep(nights);
        assert_eq!(home.score(CONV), Some(50_000), "d");
        assert!(!home.keys.iter().any(|key| key.starts_with("score:")), "d");
    }
}

#[test]
fn t23_what_od4_names() {
    let world = conv()
        .task(failed(1, 2))
        .task(failed(2, 5).final_in(10))
        .task(no_signal(3, 10));
    let home = Home::after(world, 0, &[(CONV, 42_000)]);
    let on_time = home.clone().sleep(1..=14);
    assert_eq!(home.clone().sleep(1..=10).score(CONV), Some(17_500), "e");
    assert_eq!(on_time.score(CONV), Some(35_000), "e");
    let missed = home.sleep((1..10).chain(14..=44));
    assert!(
        missed.has(&format!("bench:{CONV}:deletion:{}", day_text(13))),
        "e"
    );
    assert_eq!(missed.ops(), [(44, format!("delete {CONV} faded"))], "e");

    let words = format!("t:{}", tk(1));
    let world = conv()
        .against_found(on(10, WORDS), CONV, &words, 12)
        .task(passed(2, 12));
    let home = Home::after(world, 7, &[(CONV, 30_500)]);
    assert_eq!(home.clone().sleep(8..=12).score(CONV), Some(3_500), "f");
    assert_eq!(home.clone().sleep(8..=16).score(CONV), Some(35_000), "f");
    let few = home.clone().sleep((8..12).chain([16]));
    assert_eq!(few.score(CONV), Some(7_000), "f");
    let few = home.sleep((8..12).chain(16..=46));
    assert_eq!(few.ops(), [(46, format!("delete {CONV} faded"))], "f");

    let code = [
        (5, Some(true)),
        (6, Some(false)),
        (7, Some(true)),
        (8, Some(false)),
    ];
    let world = World::new(&[PTR]).code(PTR, &code);
    let home = Home::after(world, 0, &[(PTR, 40_000)]);
    let on_time = home.clone().sleep(1..=10);
    assert!(on_time.ops().is_empty(), "g");
    assert_eq!(on_time.score(PTR), Some(35_500), "g");
    let missed = home.sleep((1..=5).chain(7..=10));
    let ops = [
        (7, format!("benchStale {PTR}")),
        (8, format!("unbench {PTR}")),
    ];
    assert_eq!(missed.ops(), ops, "g");
    assert_eq!(missed.score(PTR), Some(36_000), "g");
}

/// A night with a reward, a second strike, decay, a fall in the root, a rescue, a look and a deletion.
fn full_night() -> Home {
    let world = World::new(&[CONV, PREF, RCONV, PTR, EDIT, BCONV])
        .task(Task::new(1, 16, Label::PassedFirst).declares(&[PREF]))
        .task(failed(2, 16))
        .task(Task::new(3, 16, Label::NoSignal).declares(&[EDIT]))
        .worked(PB, &(-40..19).collect::<Vec<_>>())
        .code(PTR, &[(20, Some(true))]);
    let scores = [
        (CONV, 60_000),
        (PREF, 50_000),
        (RCONV, 20_000),
        (PTR, 40_000),
        (EDIT, 10_000),
        (BCONV, 1_000),
    ];
    Home::after(world, 18, &scores)
        .known_strike(CONV, 9, 3)
        .known_bench(EDIT, Deletion, 10)
        .known_bench(BCONV, Deletion, -12)
}

#[test]
fn t24_the_same_night_twice() {
    let mut home = full_night();
    let night = home.night(20);
    let ops = [format!("demote {RCONV}"), format!("delete {BCONV} faded")];
    let mut got = night.ops.clone();
    got.sort_by(|a, b| b.cmp(a));
    assert_eq!(got, ops);
    for key in [
        format!("score:{PREF}:reward:{}", tk(1)),
        format!("score:{CONV}:blame:{}", tk(2)),
        format!("scoreSet:{EDIT}:rescue:{}", tk(3)),
        format!("look:{PA}:{}", day_text(19)),
    ] {
        assert!(night.keys.contains(&key), "{key}");
    }
    for later in [on(20, NIGHT), on(20, NIGHT + 60)] {
        let again = home.run(later);
        assert!(again.keys.is_empty(), "{:?}", again.keys);
        assert!(again.ops.is_empty() && again.told.is_empty());
    }
}

#[test]
fn t24_a_second_run_with_something_new() {
    let mut world = conv();
    world = world.against(on(10, LATE - 5), CONV, 1);
    world.against[0].found = 10;
    let mut home = Home::after(world, 8, &[(CONV, 30_000)]);
    home.night(10);
    let more = home.run(on(10, LATE));
    let taken = format!("score:{CONV}:contradicted:{}", tk(1));
    assert!(more.keys.contains(&taken), "c");
    assert_eq!(
        (home.score(CONV), home.bench(CONV)),
        (Some(4_500), None),
        "c"
    );
    let home = home.sleep([11]);
    assert_eq!(home.bench(CONV), benched(10, 10), "c");
    assert_eq!(home.score(CONV), Some(4_000), "c");

    let world = conv().act(on(10, NIGHT + 10), CONV, What::Pin);
    let mut home = Home::after(world, 8, &[(CONV, 20_000)]);
    home.night(10);
    assert_eq!(home.bench(CONV), benched(9, 9), "d");
    let more = home.run(on(10, LATE));
    assert_eq!(
        more.keys,
        [format!("bench:{CONV}:none:{}", day_text(10))],
        "d"
    );
}

#[test]
fn t24_a_label_that_a_second_run_makes_final() {
    let home = |scored| {
        let home = Home::after(conv(), 8, &[(CONV, scored)]).known_strike(CONV, 9, 3);
        let mut home = home;
        home.night(10);
        home.world.tasks.push(failed(1, 5));
        home
    };
    let mut home = home(38_500);
    assert_eq!(home.score(CONV), Some(38_000), "e");
    let more = home.run(on(10, LATE));
    let blamed = format!("score:{CONV}:blame:{}", tk(1));
    assert!(more.keys.contains(&blamed), "e: {:?}", more.keys);
    assert!(!more.keys.iter().any(|key| key.starts_with("decay")), "e");
    assert_eq!(
        (home.score(CONV), home.bench(CONV)),
        (Some(18_000), benched(9, 9)),
        "e"
    );
}

#[test]
fn t59_a_rescue_on_a_quiet_day_after_missed_nights() {
    let world = || conv().task(no_signal(1, 4));
    let also = Task::new(2, 7, Label::Discarded).declares(&[CONV]);
    let words = conv().quiet([7]).again(on(7, WORDS), CONV, 7);
    let by_task = format!("scoreSet:{CONV}:rescue:{}", tk(1));
    let by_words = format!("scoreSet:{CONV}:rescue:{CH1}:7");
    let rows = [
        ("a", world().quiet([7]), &by_task),
        ("b", world().task(also), &by_task),
        ("c", words, &by_words),
    ];
    for (row, world, key) in rows {
        let home = Home::after(world, 0, &[(CONV, 20_000)]);
        for home in both(row, &home, 10, 2..=9) {
            assert_eq!(home.score(CONV), Some(34_000), "{row}");
            assert!(home.has(key), "{row}: {:?}", home.about(CONV));
            assert!(
                home.has(&format!("bench:{CONV}:none:{}", day_text(7))),
                "{row}"
            );
            let decay = format!("decay:{PA}:{}", day_text(7));
            assert_eq!(home.has(&decay), row == "b", "{row}");
            let home = home.sleep(11..=45);
            assert!(home.ops().is_empty(), "{row}");
        }
    }
}

#[test]
fn t60_words_whose_evidence_waits() {
    let mut world = conv().again(on(20, WORDS), CONV, 7);
    world.again[0].written = 30;
    let start = |world| Home::after(world, 18, &[(CONV, 15_000)]).known_bench(CONV, Deletion, 10);
    let home = start(world.clone()).sleep(19..=32);
    let rescues = home.keys.iter().filter(|key| key.contains(":rescue:"));
    assert_eq!(rescues.count(), 1, "a");
    let key = format!("scoreSet:{CONV}:rescue:{CH1}:7");
    assert_eq!(home.written(&key), Some(21), "a");

    let world = world.against(on(24, WORDS), CONV, 1);
    let home = start(world).sleep(19..=32);
    assert_eq!(home.bench(CONV), benched(24, 24), "b");
    let rescues = home.keys.iter().filter(|key| key.contains(":rescue:"));
    assert_eq!(rescues.count(), 1, "b");

    let mut world = World::new(&[PTR])
        .code(PTR, &[(1, Some(true))])
        .again(on(20, WORDS), PTR, 7);
    world.again[0].written = 30;
    let home = Home::after(world, 3, &[(PTR, 40_000)]).known_bench(PTR, Stale, 3);
    let home = home.sleep(4..=51);
    let again: Vec<_> = home
        .about(PTR)
        .into_iter()
        .filter(|key| key.contains(":stale:"))
        .collect();
    assert_eq!(again, [format!("bench:{PTR}:stale:{}", day_text(20))], "c");
    assert_eq!(home.written(&again[0]), Some(20), "c");
    assert_eq!(home.told(), [(20, format!("codeGone {PTR}"))], "c");
    assert_eq!(home.ops(), [(51, format!("delete {PTR} stale"))], "c");

    let mut world = conv().again(on(41, WORDS), CONV, 7);
    world.again[0].written = 50;
    let home = Home::after(world, 10, &[(CONV, 19_500)]).known_bench(CONV, Deletion, 10);
    let home = home.sleep(11..=42);
    assert!(home.ops().is_empty(), "d");
    assert_eq!(home.score(CONV), Some(35_000), "d");
}

#[test]
fn t61_pin_unpin_and_contradiction_on_a_quiet_day() {
    let quiet = || conv().quiet([10, 11]);
    let words = || quiet().against(on(10, COMMIT), CONV, 1);
    let mut unpinned = quiet().act(on(10, COMMIT), CONV, What::Unpin);
    unpinned.start.get_mut(&id(CONV)).expect("it").pinned = true;
    let rows = [
        (
            "a",
            quiet().act(on(10, COMMIT), CONV, What::Pin),
            15_000,
            15_000,
            false,
        ),
        ("b", unpinned, 15_000, 14_500, true),
        ("c", words(), 30_000, 4_500, true),
        (
            "d",
            words().act(on(10, 13 * 60), CONV, What::Pin),
            30_000,
            5_000,
            false,
        ),
    ];
    for (row, world, start, end, is_benched) in rows {
        let mut home = Home::after(world, 8, &[(CONV, start + 500)]);
        if row == "a" {
            home = home.known_bench(CONV, Deletion, 5);
        }
        if row == "b" {
            home = Home::after(home.world, 8, &[(CONV, start)]);
        }
        let [a, b] = both(row, &home, 14, 10..=13);
        for (home, from) in [(&a, 10), (&b, 13)] {
            // DAY(13) costs a last half point when nothing stops the clock.
            let last = if is_benched { 500 } else { 0 };
            assert_eq!(home.score(CONV), Some(end - last), "{row}");
            let want = if is_benched { benched(10, from) } else { None };
            assert_eq!(home.bench(CONV), want, "{row}");
            for quiet in [10, 11] {
                assert!(
                    !home.has(&format!("decay:{PA}:{}", day_text(quiet))),
                    "{row}"
                );
            }
        }
        if row == "a" {
            assert!(a.has(&format!("bench:{CONV}:none:{}", day_text(10))), "a");
        }
    }
}

#[test]
fn t61_nights_are_missed_after_the_one_of_the_quiet_day() {
    let words = conv().quiet([10, 11]).against(on(10, COMMIT), CONV, 1);
    let home = Home::after(words, 8, &[(CONV, 30_500)]).sleep([9, 10, 14]);
    assert_eq!(home.bench(CONV), benched(10, 13), "words");

    // The night of the quiet day changes memory, so the next one doesn't read the unpin again.
    let mut world = World::new(&[CONV, RCONV]).quiet([10, 11]);
    world.start.get_mut(&id(CONV)).expect("it").pinned = true;
    let world = world.act(on(10, COMMIT), CONV, What::Unpin);
    let scores = [(CONV, 15_000), (RCONV, 20_000)];
    let home = Home::after(world, 8, &scores).sleep([9, 10, 14]);
    assert_eq!(home.ops(), [(10, format!("demote {RCONV}"))]);
    assert_eq!(home.bench(CONV), benched(10, 13), "unpin");
}

#[test]
fn t61_a_second_run_on_a_quiet_day_writes_nothing() {
    let world = conv().quiet([10, 11]).against(on(10, COMMIT), CONV, 1);
    let mut home = Home::after(world, 8, &[(CONV, 30_500)]).sleep([9, 10]);
    for n in [10, 11] {
        home.night(n);
        let again = home.run(on(n, LATE));
        assert!(again.keys.is_empty(), "NIGHT({n}): {:?}", again.keys);
    }
}

/// The night of DAY(11) comes to its commit at 00:30 of DAY(12).
fn past_midnight(home: &mut Home) {
    home.run_until(on(11, NIGHT), on(12, 30));
}

#[test]
fn t63_an_act_after_midnight() {
    let ten_past = on(12, 10);
    let root = || World::new(&[RCONV]);
    let mut placed = Home::after(
        root().act(ten_past, RCONV, What::Place(true)),
        9,
        &[(RCONV, 20_000)],
    );
    past_midnight(&mut placed);
    assert!(placed.ops().is_empty(), "a");
    let key = format!("placedByUser:{RCONV}:{}", commit(1));
    assert_eq!(placed.written(&key), Some(11), "a");
    assert!(
        matches!(placed.event(&key), Event::PlacedByUser { day: own, .. } if *own == day(12)),
        "a"
    );
    assert!(
        placed.has(&format!("bench:{RCONV}:deletion:{}", day_text(10))),
        "a"
    );
    placed.night(12);
    assert!(placed.ops().is_empty(), "a");

    let pin = conv().act(ten_past, CONV, What::Pin);
    let mut pinned = Home::after(pin, 9, &[(CONV, 15_000)]).known_bench(CONV, Deletion, 5);
    past_midnight(&mut pinned);
    assert_eq!(pinned.bench(CONV), None, "b");
    pinned.night(13);
    assert_eq!(
        pinned.score(CONV),
        Some(14_000),
        "b: DAY(10) and DAY(11), and none since the pin"
    );

    let reword = conv().act(ten_past, CONV, What::Reword);
    let mut reworded = Home::after(reword, 9, &[(CONV, 60_000)]).known_strike(CONV, 1, 1);
    past_midnight(&mut reworded);
    assert_eq!(
        reworded.written(&format!("cleared:{CONV}:{}", commit(1))),
        Some(11),
        "c"
    );
    assert!(
        reworded
            .night(12)
            .keys
            .iter()
            .all(|key| !key.starts_with("cleared")),
        "c"
    );
}
