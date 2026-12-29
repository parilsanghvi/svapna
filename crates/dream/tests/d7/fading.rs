//! Below the line, saved, and deleted (T-D7-33 to 42), without git.

use svapna_dream::BenchState::{self, Deletion};
use svapna_dream::reading::Cause;
use svapna_dream::{Label, Origin};

use crate::house::Home;
use crate::world::*;

const GOOD: [Label; 2] = [Label::PassedFirst, Label::ReviewedClean];
const UNSURE: [Label; 4] = [
    Label::NoSignal,
    Label::PassedAfterRetry,
    Label::Corrected,
    Label::Failed,
];

fn conv() -> World {
    World::new(&[CONV])
}

fn uses(n: usize, ended: i64, label: Label) -> Task {
    Task::new(n, ended, label).declares(&[CONV])
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it is compared with a bench that may be missing"
)]
fn benched(since: i64) -> Option<(BenchState, String, String)> {
    Some((Deletion, day_text(since), day_text(since)))
}

fn by_task(n: usize) -> String {
    format!("scoreSet:{CONV}:rescue:{}", tk(n))
}

fn gone(night: i64) -> Vec<(i64, String)> {
    vec![(night, format!("delete {CONV} faded"))]
}

#[test]
fn t33_the_line() {
    let end_of_day = |node: &str, score: u32| {
        let world = World::new(&[node, IDX]).quiet([10]);
        Home::after(world, 9, &[(node, score)]).sleep([11])
    };
    assert!(end_of_day(CONV, 20_000).about(CONV).is_empty(), "a");
    for (row, score) in [("b", 19_999), ("e", 0)] {
        let home = end_of_day(CONV, score);
        assert_eq!(home.story(CONV), ["deletion"], "{row}");
        assert!(home.ops().is_empty(), "{row}");
    }
    for node in [RCONV, RPREF] {
        let home = end_of_day(node, 19_999);
        assert_eq!(home.story(node), ["deletion"], "c, d");
        assert_eq!(home.ops(), [(11, format!("demote {node}"))], "c, d");
    }
    let home = Home::after(conv(), 9, &[(CONV, 19_000)]).known_bench(CONV, Deletion, 5);
    let home = home.sleep([11]);
    assert_eq!(
        (home.story(CONV), home.bench(CONV)),
        (vec!["decay".to_owned()], benched(5)),
        "f"
    );
}

/// CONV after DAY(15): on the bench since DAY(10), at 17.0 before that day's points, and used on DAY(12).
fn used_on_12(world: World, is_doubted: bool) -> Home {
    let mut home = Home::after(world, 14, &[(CONV, 17_000)]).known_bench(CONV, Deletion, 10);
    if is_doubted {
        let known = home.state.nodes.get_mut(&id(CONV)).expect("it");
        known.against = Some(day(10));
    }
    home.sleep([15, 16])
}

#[test]
fn t34_who_saves_a_fading_memory() {
    let saved = |home: &Home, what: &str| {
        assert_eq!(
            (home.score(CONV), home.bench(CONV)),
            (Some(35_000), None),
            "{what}"
        );
        assert!(home.has(&by_task(1)), "{what}");
        assert!(
            home.has(&format!("bench:{CONV}:none:{}", day_text(15))),
            "{what}"
        );
    };
    let lost = |home: &Home, what: &str| {
        assert_eq!(home.bench(CONV), benched(10), "{what}");
        assert!(
            !home.keys.iter().any(|key| key.contains(":rescue:")),
            "{what}"
        );
    };
    for is_doubted in [false, true] {
        for label in GOOD {
            for task in [uses(1, 12, label), uses(1, 12, label).weakened()] {
                saved(&used_on_12(conv().task(task), is_doubted), label.as_str());
            }
        }
        for label in UNSURE {
            let home = used_on_12(conv().task(uses(1, 12, label)), is_doubted);
            if is_doubted {
                lost(&home, label.as_str());
            } else {
                saved(&home, label.as_str());
                assert_eq!(home.story(CONV), ["decay", "rescue", "none"]);
            }
        }
        for label in [Label::Discarded, Label::Abandoned] {
            lost(
                &used_on_12(conv().task(uses(1, 12, label)), is_doubted),
                label.as_str(),
            );
        }
        let task = uses(1, 12, Label::NoSignal).unread();
        lost(&used_on_12(conv().task(task), is_doubted), "unread");
        let task = uses(1, 12, Label::Failed).because(12, Cause::Memory, Some(CONV));
        lost(&used_on_12(conv().task(task), is_doubted), "it blames it");
    }
}

#[test]
fn t34_words_against_it_before_the_label() {
    for label in GOOD {
        let world = conv()
            .task(uses(1, 12, label))
            .against(on(12, WORDS), CONV, 1);
        let home = Home::after(world, 11, &[(CONV, 45_000)]).known_bench(CONV, Deletion, 10);
        let home = home.sleep(12..=16);
        assert!(!home.has(&by_task(1)), "its own words contradict it");
        assert!(!home.has(&format!("score:{CONV}:reward:{}", tk(1))));
    }
    // Words of another task between this one's end and its label.
    for (label, is_saved) in [(Label::NoSignal, false), (Label::PassedFirst, true)] {
        let world = conv()
            .task(uses(1, 12, label))
            .against(on(13, WORDS), CONV, 9);
        let home = Home::after(world, 11, &[(CONV, 19_000)]).known_bench(CONV, Deletion, 10);
        let home = home.sleep(12..=16);
        assert_eq!(home.has(&by_task(1)), is_saved, "{label:?}");
    }
}

#[test]
fn t34_more_rows() {
    let opened = Task::new(1, 12, Label::PassedFirst).opens(&[CONV]);
    assert_eq!(
        used_on_12(conv().task(opened), false).bench(CONV),
        benched(10)
    );
    let blames = uses(1, 12, Label::Failed).because(12, Cause::Memory, Some(CONV));
    let world = conv().task(blames).task(uses(2, 12, Label::NoSignal));
    assert!(used_on_12(world, false).has(&by_task(2)));
    let three = |world: World, label| (1..=3).fold(world, |w, n| w.task(uses(n, 12, label)));
    let home = used_on_12(three(conv(), Label::PassedFirst), false);
    assert_eq!(home.score(CONV), Some(35_000), "31.5 is raised");
    let home = Home::after(three(conv(), Label::PassedFirst), 14, &[(CONV, 21_500)]);
    let home = home.known_bench(CONV, Deletion, 10).sleep([15, 16]);
    assert_eq!((home.score(CONV), home.bench(CONV)), (Some(36_000), None));
    assert!(
        !home.keys.iter().any(|key| key.contains(":rescue:")),
        "36.0 stays"
    );
    let mut world = World::new(&[RCONV]);
    world
        .tasks
        .push(Task::new(1, 3, Label::NoSignal).declares(&[RCONV]));
    let home = Home::after(world, 0, &[(RCONV, 20_000)]).sleep(1..=7);
    assert_eq!(home.score(RCONV), Some(35_000));
    assert!(
        !home.mem[&id(RCONV)].in_root,
        "it doesn't go back to the root"
    );
}

/// CONV on the bench since DAY(10), and nothing else from then on.
fn waits(world: World) -> Home {
    Home::after(world, 10, &[(CONV, 19_500)]).known_bench(CONV, Deletion, 10)
}

#[test]
fn t35_day_29_30_and_31() {
    let none = waits(conv()).sleep(11..=50);
    assert_eq!(none.ops(), gone(41));
    let rows = [
        ("a", uses(1, 39, Label::NoSignal), Ok(43)),
        ("b", uses(1, 40, Label::NoSignal), Ok(44)),
        ("c", uses(1, 40, Label::Abandoned), Err(44)),
        ("d", uses(1, 41, Label::NoSignal), Ok(45)),
        ("f", uses(1, 10, Label::PassedAfterRetry), Err(41)),
        ("g", uses(1, 9, Label::Failed).final_in(45), Err(45)),
    ];
    for (row, task, want) in rows {
        let home = waits(conv().task(task)).sleep(11..=60);
        match want {
            Ok(night) => {
                assert!(home.ops().is_empty(), "{row}: {:?}", home.ops());
                assert_eq!(home.written(&by_task(1)), Some(night), "{row}");
            }
            Err(night) => assert_eq!(home.ops(), gone(night), "{row}"),
        }
    }
    let open = conv().task(uses(1, 40, Label::NoSignal).open());
    assert!(waits(open).sleep(11..=60).ops().is_empty(), "e");
    let words = conv().again(on(41, WORDS), CONV, 7);
    let home = waits(words).sleep(11..=42);
    assert!(home.ops().is_empty(), "h");
    let key = format!("scoreSet:{CONV}:rescue:{CH1}:7");
    assert_eq!(
        (home.score(CONV), home.written(&key)),
        (Some(35_000), Some(42)),
        "h"
    );
}

#[test]
fn t35_ten_idle_days_in_the_middle() {
    let idle = || conv().quiet(20..30);
    assert_eq!(waits(idle()).sleep(11..=60).ops(), gone(51));
    let used = idle().task(uses(1, 50, Label::NoSignal));
    let home = waits(used).sleep(11..=60);
    assert_eq!(home.written(&by_task(1)), Some(54), "b");
    let late = idle().task(uses(1, 50, Label::Abandoned));
    assert_eq!(waits(late).sleep(11..=60).ops(), gone(54), "c");
}

/// CONV at 15.0 at the end of DAY(18), on the bench since DAY(10).
fn at_18(world: World) -> Home {
    Home::after(world, 18, &[(CONV, 15_000)]).known_bench(CONV, Deletion, 10)
}

#[test]
fn t36_the_user_says_it_again() {
    let key = format!("scoreSet:{CONV}:rescue:{CH1}:7");
    let mut home = at_18(conv().again(on(20, WORDS), CONV, 7)).sleep([19]);
    let night = home.night(20);
    assert!(night.keys.contains(&format!("source:{CONV}:{CH1}:7")), "a");
    assert!(!home.has(&key) && home.bench(CONV) == benched(10), "a");
    home.night(21);
    assert!(home.has(&key), "a");
    assert!(
        home.has(&format!("bench:{CONV}:none:{}", day_text(20))),
        "a"
    );
    assert_eq!(home.score(CONV), Some(35_000), "a");
    assert_eq!(home.story(CONV), ["decay", "decay", "rescue", "none"], "a");
    let late = conv().source(on(18, WORDS), CONV, 7, 20, Origin::Typed);
    let home = at_18(late).sleep([19, 20]);
    assert_eq!(home.written(&key), Some(20), "b");
    match home.event(&key) {
        svapna_dream::Event::ScoreSet { day, .. } => assert_eq!(day.as_str(), day_text(19), "b"),
        other => panic!("{other:?}"),
    }
    let reply = conv().source(on(20, WORDS), CONV, 7, 20, Origin::Reply);
    let old = conv().source(on(10, WORDS), CONV, 7, 20, Origin::Typed);
    for (row, world) in [
        ("c", reply),
        ("d", old),
        ("f", conv().mark(20, CONV, 1, false)),
    ] {
        let home = at_18(world).sleep(19..=22);
        assert!(!home.has(&key) && home.bench(CONV) == benched(10), "{row}");
    }
    let pinned = conv()
        .again(on(20, WORDS), CONV, 7)
        .act(on(20, COMMIT), CONV, What::Pin);
    let mut home = at_18(pinned).sleep([19]);
    let night = home.night(20);
    assert!(
        night
            .keys
            .contains(&format!("bench:{CONV}:none:{}", day_text(20))),
        "h"
    );
    let home = home.sleep([21, 22]);
    assert!(!home.has(&key), "h");
}

#[test]
fn t37_points_alone_lift_it_back() {
    let world = conv()
        .task(uses(1, 9, Label::PassedFirst))
        .against(on(10, WORDS), CONV, 9);
    let home = |start| Home::after(world.clone(), 9, &[(CONV, start)]);
    let rows = [
        (10, 16_500),
        (11, 16_000),
        (12, 20_500),
        (13, 20_000),
        (14, 19_500),
    ];
    for (n, want) in rows {
        let then = home(42_000).sleep(10..=n + 1);
        assert_eq!(then.score(CONV), Some(want), "DAY({n})");
        let want = match n {
            10 | 11 => benched(10),
            14 => benched(14),
            _ => None,
        };
        assert_eq!(then.bench(CONV), want, "DAY({n})");
    }
    assert_eq!(home(42_000).sleep(10..=60).ops(), gone(45), "30 new days");
    for (n, want) in [(10, 13_500), (11, 13_000), (12, 17_500)] {
        let then = home(39_000).sleep(10..=n + 1);
        assert_eq!(
            (then.score(CONV), then.bench(CONV)),
            (Some(want), benched(10)),
            "DAY({n})"
        );
    }
}

#[test]
fn t39_pinned_and_the_users_own_at_0_for_100_days() {
    let mut world = World::new(&[PIN, OWN, EDIT, PLACED]);
    for node in [PIN, OWN, EDIT, PLACED] {
        world = world.against(on(1, LATE), node, 90);
    }
    let scores = [PIN, OWN, EDIT, PLACED].map(|node| (node, 20_000));
    let home = Home::after(world, 0, &scores).sleep(1..=101);
    assert!(home.ops().is_empty(), "{:?}", home.ops());
    assert_eq!(home.story(PIN), ["contradicted"]);
    for node in [OWN, EDIT, PLACED] {
        assert_eq!(home.score(node), Some(0));
        let (state, since, _) = home.bench(node).expect("a bench");
        assert_eq!((state, since), (Deletion, day_text(1)), "{node}");
        let lines: Vec<_> = home
            .about(node)
            .into_iter()
            .filter(|key| key.starts_with("bench"))
            .collect();
        assert_eq!(lines.len(), 1, "{node}: {lines:?}");
    }
    let mut told = home.told();
    told.sort();
    let mut want = vec![(2, format!("belowLine {PIN}"))];
    want.extend([PLACED, EDIT, OWN].map(|node| (32, format!("belowLine {node}"))));
    want.sort();
    assert_eq!(told, want);
}

#[test]
fn t39_what_saves_the_users_own() {
    let own = |n, ended, label| Task::new(n, ended, label).declares(&[OWN]);
    let world = World::new(&[OWN])
        .against(on(1, LATE), OWN, 90)
        .task(own(1, 101, Label::NoSignal))
        .task(own(2, 111, Label::PassedFirst));
    let home = Home::after(world, 0, &[(OWN, 20_000)]).sleep(1..=114);
    assert_eq!(home.score(OWN), Some(0), "the user contradicted it");
    let home = home.sleep(115..=300);
    assert!(home.has(&format!("scoreSet:{OWN}:rescue:{}", tk(2))));
    let benches: Vec<_> = home
        .about(OWN)
        .into_iter()
        .filter(|key| key.starts_with("bench"))
        .collect();
    // 35.0 at the end of DAY(114), and a quarter of a point a day in the root from then on.
    let fell = 114 + 61;
    let want = [
        format!("bench:{OWN}:deletion:{}", day_text(1)),
        format!("bench:{OWN}:none:{}", day_text(114)),
        format!("bench:{OWN}:deletion:{}", day_text(fell)),
    ];
    assert_eq!(benches, want);
    let below = format!("belowLine {OWN}");
    assert_eq!(home.told(), [(32, below.clone()), (fell + 31, below)]);
    assert_eq!(home.ops(), Vec::<(i64, String)>::new());

    let world = World::new(&[PIN])
        .task(
            Task::new(1, 1, Label::PassedFirst)
                .declares(&[PIN])
                .shows(&[PIN]),
        )
        .against(on(6, WORDS), PIN, 90)
        .act(on(20, COMMIT), PIN, What::Unpin);
    let home = Home::after(world, 0, &[(PIN, 0)]).sleep(1..=5);
    assert_eq!(home.score(PIN), Some(1_000));
    let home = home.sleep(6..=21);
    assert_eq!((home.score(PIN), home.bench(PIN)), (Some(0), benched(20)));
    assert_eq!(home.ops(), [(21, format!("demote {PIN}"))]);
}

#[test]
fn t39_one_the_user_put_under_another_entry() {
    let world = World::new(&[CONV, IDX]).act(on(1, COMMIT), CONV, What::Place(false));
    let home = Home::after(world, 0, &[(CONV, 20_000)]).sleep(1..=60);
    assert_eq!(home.bench(CONV), benched(1));
    assert_eq!(home.ops(), Vec::<(i64, String)>::new());
}

#[test]
fn t40_pinned_on_day_29_and_unpinned_on_day_60() {
    let world = conv()
        .act(on(39, COMMIT), CONV, What::Pin)
        .act(on(60, COMMIT), CONV, What::Unpin);
    let home = Home::after(world, 9, &[(CONV, 20_000)]);
    let mut on_time = home.clone();
    for n in 10..=100 {
        on_time.night(n);
        match n {
            39 => {
                assert_eq!(on_time.score(CONV), Some(5_500));
                assert!(on_time.has(&format!("bench:{CONV}:none:{}", day_text(39))));
            }
            40..=60 => assert_eq!(
                (on_time.score(CONV), on_time.bench(CONV)),
                (Some(5_500), None)
            ),
            61 => assert_eq!(
                (on_time.score(CONV), on_time.bench(CONV)),
                (Some(5_000), benched(60))
            ),
            _ => {}
        }
    }
    assert_eq!(on_time.ops(), gone(91));
    let mut missed = home.sleep(10..=39);
    missed.night(71);
    let bench = Some((Deletion, day_text(60), day_text(70)));
    assert_eq!((missed.score(CONV), missed.bench(CONV)), (Some(0), bench));
    assert_eq!(missed.sleep(72..=110).ops(), gone(101));
}

#[test]
fn t41_a_convention_used_every_fifth_day() {
    let world = (1..=82).fold(conv(), |world, n| {
        let ended = 5 * i64::try_from(n).expect("small");
        world.task(uses(n, ended, Label::NoSignal))
    });
    let home = Home::new(world).sleep(0..=400);
    let fell = |n| format!("bench:{CONV}:deletion:{}", day_text(n));
    for n in [76, 122, 167, 212, 257, 302, 347, 392] {
        assert!(home.has(&fell(n)), "DAY({n}): {:?}", home.about(CONV));
    }
    assert!(home.has(&by_task(16)), "the task of DAY(80)");
    assert!(home.has(&format!("bench:{CONV}:none:{}", day_text(83))));
    assert!(home.is_live(CONV) && home.ops().is_empty());
}

#[test]
fn t42_contradicted_then_used() {
    let start = |task| {
        let world = conv().against(on(2, WORDS), CONV, 1).task(task);
        Home::after(world, 0, &[(CONV, 30_500)])
    };
    let first = start(uses(2, 4, Label::NoSignal)).sleep(1..=3);
    assert_eq!(
        (first.score(CONV), first.bench(CONV)),
        (Some(4_500), benched(2))
    );
    for label in UNSURE {
        let home = start(uses(2, 4, label)).sleep(1..=8);
        assert_eq!(home.score(CONV), Some(2_500), "{label:?}");
        assert_eq!(home.sleep(9..=40).ops(), gone(33), "{label:?}");
    }
    for (label, points) in [(Label::PassedFirst, 5_000), (Label::ReviewedClean, 2_000)] {
        let home = start(uses(2, 4, label)).sleep(1..=8);
        assert_eq!(home.score(CONV), Some(35_000), "{label:?}");
        let story = home.story(CONV);
        let last: Vec<_> = story.iter().rev().take(4).rev().cloned().collect();
        assert_eq!(last, ["reward", "decay", "rescue", "none"], "{label:?}");
        let event = home.event(&format!("score:{CONV}:reward:{}", tk(2)));
        assert!(matches!(event, svapna_dream::Event::Score { delta, .. } if *delta == points));
    }
    let world = conv()
        .against(on(2, WORDS), CONV, 1)
        .task(uses(2, 4, Label::NoSignal))
        .again(on(5, WORDS), CONV, 7)
        .task(uses(3, 40, Label::NoSignal));
    let home = Home::after(world, 0, &[(CONV, 30_500)]).sleep(1..=44);
    assert!(home.has(&format!("bench:{CONV}:none:{}", day_text(5))));
    assert!(
        home.has(&format!("bench:{CONV}:deletion:{}", day_text(36))),
        "{:?}",
        home.about(CONV)
    );
    assert_eq!(home.written(&by_task(3)), Some(44));
}

#[test]
fn t26_falls_again_within_one_run() {
    let world = conv()
        .task(uses(1, 7, Label::PassedFirst))
        .task(Task::new(2, 8, Label::Failed).blames(CONV))
        .task(uses(3, 12, Label::NoSignal));
    let home = Home::after(world, 8, &[(CONV, 20_000)]).known_strike(CONV, 9, 1);
    let mut on_time = home.clone();
    for n in 9..=16 {
        on_time.night(n);
    }
    let missed = home.sleep([13]);
    assert_eq!(
        (on_time.score(CONV), on_time.bench(CONV)),
        (Some(35_000), None)
    );
    let fell = |home: &Home| home.bench(CONV).map(|bench| (bench.0, bench.1));
    assert_eq!(
        fell(&missed),
        Some((Deletion, day_text(11))),
        "{:?}",
        missed.about(CONV)
    );
    let missed = missed.sleep(14..=45);
    assert!(
        missed.has(&by_task(3)),
        "used after it fell: {:?}",
        missed.ops()
    );
}

#[test]
fn t38_placed_in_the_root_on_the_day_of_the_night() {
    let world = World::new(&[RCONV]).act(on(11, COMMIT), RCONV, What::Place(true));
    let home = Home::after(world, 9, &[(RCONV, 20_000)]).sleep([11]);
    assert!(home.has(&format!("bench:{RCONV}:deletion:{}", day_text(10))));
    assert!(home.ops().is_empty() && home.mem[&id(RCONV)].in_root);
}
