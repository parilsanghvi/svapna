//! What the note is told, how sure svapna is, and why a score is what it is (T-D7-31, 51 to 53).

use std::collections::BTreeSet;

use svapna_dream::scores::{Level, Rests, confidence};
use svapna_dream::{Label, Origin, Source};
use svapna_memory::Date;

use crate::house::Home;
use crate::world::*;

fn conv() -> World {
    World::new(&[CONV])
}

#[test]
fn t31_work_that_began_before_a_rewording() {
    for what in [What::Reword, What::Restore] {
        let bad = |n, from, to| {
            Task::new(n, 1, Label::Failed)
                .blames(CONV)
                .between(from, to)
        };
        let start = |world: World| {
            let mut world = world.act(on(5, COMMIT), CONV, what);
            world.start.get_mut(&id(CONV)).expect("it").pinned = true;
            Home::after(world, 3, &[(CONV, 60_000)]).known_strike(CONV, 1, 1)
        };
        let struck = |n| format!("strike:{CONV}:{}", tk(n));
        let hour = |day: i64, hour: i64| on(day, hour * 60);
        let old = [
            ("a", bad(2, hour(4, 9), hour(4, 11))),
            ("b", bad(2, hour(4, 9), hour(6, 11))),
            ("e", bad(2, hour(5, 9), hour(5, 11))),
        ];
        for (row, task) in old {
            let home = start(conv().task(task)).sleep(4..=12);
            assert_eq!(
                home.about(CONV),
                [format!("cleared:{CONV}:{}", commit(1))],
                "{row}"
            );
            assert_eq!(home.score(CONV), Some(60_000), "{row}");
        }
        for (row, from) in [("c", hour(6, 9)), ("f", hour(5, 15))] {
            let task = bad(3, from, from + 60);
            let home = start(conv().task(task.clone())).sleep(4..=12);
            assert!(home.has(&struck(3)), "{row}");
            assert_eq!(home.score(CONV), Some(60_000), "{row}: the first one again");
            let home = start(conv().task(task).task(bad(4, hour(7, 9), hour(7, 11))));
            let home = home.sleep(4..=12);
            assert_eq!(home.score(CONV), Some(40_000), "d after {row}");
            assert!(!home.has(&format!("score:{CONV}:blame:{}", tk(1))), "d");
        }
        let task = Task::new(2, 4, Label::PassedFirst).declares(&[CONV]);
        for is_missed in [false, true] {
            let world = conv().task(task.clone()).mark(6, CONV, 2, is_missed);
            let home = start(world).sleep(4..=8);
            assert!(
                !home
                    .keys
                    .iter()
                    .any(|key| key.starts_with("notWorking") || key.starts_with("missed")),
                "g"
            );
            assert_eq!(home.score(CONV), Some(65_000), "h");
        }
    }
}

#[test]
fn t51_not_working_and_missed() {
    for is_missed in [false, true] {
        let kind = if is_missed { "missed" } else { "notWorking" };
        let mut world = conv();
        for (n, task) in [1, 1, 2, 3, 4, 5].into_iter().enumerate() {
            world = world.mark(i64::try_from(n).expect("small") + 1, CONV, task, is_missed);
        }
        for n in 1..=7 {
            let ended = if n < 6 { 0 } else { 8 };
            world = world.task(Task::new(n, ended, Label::NoSignal).final_in(90));
        }
        let world = world
            .act(on(7, COMMIT), CONV, What::Reword)
            .mark(9, CONV, 6, is_missed)
            .mark(10, CONV, 7, is_missed);
        let home = Home::after(world, 0, &[(CONV, 60_000)]).sleep(1..=11);
        let line = |n: i64| (n, format!("{kind} {CONV}"));
        assert_eq!(home.told(), [line(3), line(5), line(10)]);
        let marks = home.keys.iter().filter(|key| key.starts_with(kind));
        assert_eq!(marks.count(), 7);
        assert_eq!(home.score(CONV), Some(55_000), "ten days, and nothing else");
        assert!(home.ops().is_empty() && home.bench(CONV).is_none());
    }
}

#[test]
fn t51_two_marks_in_one_night_and_one_of_each() {
    let world = conv().mark(1, CONV, 1, false).mark(1, CONV, 2, false);
    let home = Home::after(world, 0, &[(CONV, 50_000)]).sleep(1..=2);
    assert_eq!(home.told(), [(1, format!("notWorking {CONV}"))]);
    let world = conv().mark(1, CONV, 1, false).mark(1, CONV, 2, true);
    let home = Home::after(world, 0, &[(CONV, 50_000)]).sleep(1..=2);
    assert_eq!(home.told(), Vec::<(i64, String)>::new());
    let home = Home::after(conv().mark(1, CONV, 3, false), 0, &[(CONV, 50_000)]);
    let home = home.known_mark(CONV, 1, false).known_mark(CONV, 2, true);
    let home = home.sleep([1]);
    assert_eq!(
        home.told(),
        [(1, format!("notWorking {CONV}"))],
        "with one of before"
    );
    for node in [PIN, OWN] {
        let world = World::new(&[node]);
        let world = (1..=10).fold(world, |world, n| world.mark(1, node, n, true));
        let home = Home::after(world, 0, &[(node, 50_000)]).sleep([1]);
        assert_eq!(home.told(), [(1, format!("missed {node}"))]);
        assert_eq!((home.score(node), home.ops().len()), (Some(50_000), 0));
    }
}

fn source(task: Option<usize>, on_day: i64, origin: Origin) -> Source {
    Source {
        chat: chat(),
        task: task.map(tk),
        message: u64::try_from(on_day).expect("small"),
        day: day(on_day),
        origin,
    }
}

/// A row's name, its sources, the day of the words against it, two marks and the level.
type Row = (&'static str, Vec<Source>, Option<i64>, bool, bool, Level);

#[test]
fn t52_confidence() {
    use Level::{High, Low, Medium};
    use Origin::{Reply, Typed};
    let typed = |task, on_day| source(Some(task), on_day, Typed);
    let three = |last| vec![typed(1, 10), typed(2, 20), typed(3, last)];
    let and = |mut all: Vec<Source>, one| {
        all.push(one);
        all
    };
    let alone = vec![source(None, 60, Typed), typed(1, 70), typed(2, 80)];
    let rows: [Row; 13] = [
        ("a", three(40), None, false, false, High),
        ("b", three(39), None, false, false, Medium),
        (
            "c",
            vec![typed(1, 90), typed(1, 91), typed(2, 92)],
            None,
            false,
            false,
            Medium,
        ),
        (
            "d",
            vec![typed(1, 90), typed(2, 91)],
            None,
            false,
            false,
            Medium,
        ),
        ("e", vec![typed(1, 90)], None, false, false, Low),
        ("f", vec![typed(1, 90)], None, true, false, Medium),
        ("g", three(40), Some(50), false, false, Low),
        (
            "h",
            and(three(40), typed(4, 60)),
            Some(50),
            false,
            false,
            High,
        ),
        (
            "i",
            and(three(40), source(Some(4), 60, Reply)),
            Some(50),
            false,
            false,
            Low,
        ),
        ("j", vec![typed(4, 50)], Some(50), true, false, Low),
        ("k", vec![], Some(50), false, true, Medium),
        ("l", alone, Some(50), true, false, High),
        ("m", vec![], None, false, false, Medium),
    ];
    let worked: BTreeSet<Date> = (0..=100).map(day).collect();
    let today = day(100);
    for (row, sources, against, stated, by_user, want) in rows {
        let against = against.map(day);
        let rests = Rests {
            sources: &sources,
            against: against.as_ref(),
            stated,
            by_user,
        };
        assert_eq!(confidence(rests, &worked, &today), want, "{row}");
        if row == "b" {
            let idle: BTreeSet<Date> = (0..=100)
                .filter(|n| !(41..=70).contains(n))
                .map(day)
                .collect();
            assert_eq!(
                confidence(rests, &idle, &today),
                High,
                "b, with 30 idle days"
            );
        }
    }
    assert_eq!(
        [High, Medium, Low].map(Level::as_str),
        ["high", "medium", "low"]
    );
}

/// The history of T-D7-53.
pub fn the_story() -> World {
    conv()
        .task(Task::new(1, 1, Label::PassedFirst).declares(&[CONV]))
        .task(Task::new(2, 2, Label::Failed).blames(CONV))
        .task(Task::new(3, 6, Label::Corrected).blames(CONV))
        .against(on(12, WORDS), CONV, 4)
        .task(Task::new(5, 15, Label::ReviewedClean).declares(&[CONV]))
}

#[test]
fn t53_why_a_score_is_what_it_is() {
    let blame = |n| format!("score:{CONV}:blame:{}", tk(n));
    let rows: [(i64, Vec<String>, Option<u32>); 8] = [
        (
            5,
            vec![format!("score:{CONV}:reward:{}", tk(1))],
            Some(53_500),
        ),
        (6, vec![format!("strike:{CONV}:{}", tk(2))], Some(53_000)),
        (
            10,
            vec![format!("strike:{CONV}:{}", tk(3)), blame(2), blame(3)],
            Some(31_000),
        ),
        (
            12,
            vec![format!("score:{CONV}:contradicted:{}", tk(4))],
            None,
        ),
        (
            13,
            vec![format!("bench:{CONV}:deletion:{}", day_text(12))],
            Some(4_500),
        ),
        (
            19,
            vec![
                format!("score:{CONV}:reward:{}", tk(5)),
                format!("scoreSet:{CONV}:rescue:{}", tk(5)),
                format!("bench:{CONV}:none:{}", day_text(18)),
            ],
            Some(35_000),
        ),
        (
            50,
            vec![format!("bench:{CONV}:deletion:{}", day_text(49))],
            Some(19_500),
        ),
        (80, vec![], None),
    ];
    let on_time: Vec<i64> = (0..=80).collect();
    let missed: Vec<i64> = (0..20).chain(41..=80).collect();
    for nights in [on_time, missed] {
        let mut home = Home::new(the_story());
        for n in nights {
            let night = home.night(n);
            let own = |key: &&String| {
                key.contains(&format!(":{CONV}:"))
                    && !key.ends_with("first")
                    && !key.starts_with("contradicted:")
            };
            let keys: Vec<_> = night.keys.iter().filter(own).cloned().collect();
            let row = rows.iter().find(|(night, ..)| *night == n);
            let want = row.map_or_default(|(_, keys, _)| keys.clone());
            assert_eq!(keys, want, "NIGHT({n})");
            if let Some((_, _, Some(score))) = row {
                assert_eq!(home.score(CONV), Some(*score), "NIGHT({n})");
            }
        }
        assert_eq!(home.ops(), [(80, format!("delete {CONV} faded"))]);
        assert_eq!(home.score(CONV), None);
    }
}
