//! What days cost (T-D7-14 to 18).

use std::collections::BTreeMap;

use svapna_dream::{BenchState, Event, Label};
use svapna_memory::Kind;

use crate::house::Home;
use crate::world::*;

/// A task for every day that shows these in its root slot.
fn shown_daily(world: World, ids: &[&str], days: std::ops::Range<i64>) -> World {
    days.fold(world, |world, one| {
        let n = usize::try_from(one).expect("small") + 1_000;
        world.task(Task::new(n, one, Label::NoSignal).shows(ids))
    })
}

#[track_caller]
fn fades(node: &str, world: World, days: [i64; 3], last: u32, is_root: bool) {
    let [at_line, below, deleted] = days;
    let mut home = Home::new(world);
    for n in 0..=deleted {
        home.night(n);
        if n == at_line + 1 {
            assert_eq!(home.score(node), Some(20_000), "{node}");
            assert!(home.about(node).is_empty(), "{node}: nothing at 20.0");
        }
        if n == below + 1 {
            assert_eq!(home.score(node), Some(last), "{node}");
        }
    }
    let bench = format!("bench:{node}:deletion:{}", day_text(below));
    assert_eq!(home.about(node), std::slice::from_ref(&bench), "{node}");
    assert_eq!(home.written(&bench), Some(below + 1), "{node}");
    let mut ops = vec![(deleted, format!("delete {node} faded"))];
    if is_root {
        ops.insert(0, (below + 1, format!("demote {node}")));
    }
    assert_eq!(home.ops(), ops, "{node}");
}

#[test]
fn t14_from_50_to_the_line() {
    fades(CONV, World::new(&[CONV]), [60, 61, 92], 19_500, false);
    fades(PREF, World::new(&[PREF]), [120, 121, 152], 19_750, false);
    let world = shown_daily(World::new(&[RCONV]), &[RCONV], 0..160);
    fades(RCONV, world, [120, 121, 152], 19_750, true);
    let world = shown_daily(World::new(&[RPREF]), &[RPREF], 0..280);
    fades(RPREF, world, [240, 241, 272], 19_875, true);
}

#[test]
fn t14_each_kind_and_an_idle_week() {
    for (kind, lost) in [
        (Kind::Behavior, 250),
        (Kind::UserPreference, 250),
        (Kind::ProjectConvention, 500),
        (Kind::ProjectPointer, 500),
        (Kind::AiFailure, 500),
    ] {
        let mut world = World::new(&[CONV]);
        world.start.get_mut(&id(CONV)).expect("it").kind = kind;
        let home = Home::new(world).sleep([0, 1, 2]);
        assert_eq!(home.score(CONV), Some(50_000 - lost), "{kind:?}");
    }
    let world = World::new(&[CONV]).quiet(30..37);
    let home = Home::new(world.clone()).sleep(0..=30);
    let before = home.score(CONV);
    let home = home.sleep(31..=37);
    assert_eq!(home.score(CONV), before, "nothing in the idle week");
    fades(CONV, world, [67, 68, 99], 19_500, false);
    let low = Home::after(World::new(&[OWN]), 0, &[(OWN, 1_000)]).sleep(1..=9);
    assert_eq!(low.score(OWN), Some(0), "it stops at 0");
}

/// CONV after DAY(10) in the home of `world`, which is at 50 at the end of DAY(9).
#[track_caller]
fn costs(row: &str, world: World, start: u32, want: u32) -> Home {
    let home = Home::after(world, 9, &[(CONV, start)]).sleep([11]);
    assert_eq!(
        home.score(CONV),
        Some(want),
        "{row}: {:?}",
        home.about(CONV)
    );
    home
}

#[test]
fn t15_which_days_cost_something() {
    let world = || World::new(&[CONV]);
    let used = |ended, label| world().task(Task::new(1, ended, label).declares(&[CONV]));
    costs("a", world(), 50_000, 49_500);
    for label in [
        Label::NoSignal,
        Label::Discarded,
        Label::Failed,
        Label::PassedFirst,
    ] {
        costs("b", used(10, label), 50_000, 50_000);
    }
    let open = Task::new(1, 10, Label::NoSignal).declares(&[CONV]).open();
    costs("c", world().task(open), 50_000, 49_500);
    costs("d", used(9, Label::NoSignal), 50_000, 49_500);
    costs("d", used(11, Label::NoSignal), 50_000, 49_500);
    let seen = Task::new(1, 10, Label::NoSignal).opens(&[CONV]);
    costs("e", world().task(seen), 50_000, 49_500);
    let home = costs("f", world().quiet([10]), 50_000, 50_000);
    assert!(!home.has(&format!("decay:{PA}:{}", day_text(10))));
    let restored = world().act(on(10, COMMIT), CONV, What::Restore);
    costs("g", restored.clone(), 40_000, 50_000);
    costs(
        "g, at 50 or more it costs as usual",
        restored,
        60_000,
        59_500,
    );
    let mut pinned = world();
    pinned.start.get_mut(&id(CONV)).expect("it").pinned = true;
    costs("h", pinned.clone(), 50_000, 50_000);
    costs(
        "i",
        world().act(on(10, COMMIT), CONV, What::Pin),
        50_000,
        50_000,
    );
    costs(
        "j",
        pinned.act(on(10, COMMIT), CONV, What::Unpin),
        50_000,
        49_500,
    );
    let hidden = Home::after(world(), 9, &[(CONV, 50_000)]);
    let hidden = hidden.known_bench(CONV, BenchState::Stale, 8).sleep([11]);
    assert_eq!(hidden.score(CONV), Some(50_000), "k");
    let words = used(10, Label::NoSignal).against(on(10, WORDS), CONV, 1);
    costs("l", words, 50_000, 25_000);
    let low = Home::after(world(), 9, &[(CONV, 15_000)]);
    let low = low.known_bench(CONV, BenchState::Deletion, 5).sleep([11]);
    assert_eq!(low.score(CONV), Some(14_500), "m");
    let home = Home::after(world(), 9, &[(CONV, 50_000)]).sleep([10]);
    assert_eq!(home.score(CONV), Some(50_000), "n");
}

/// What RCONV loses on DAY(1), and whether it stands in the root tonight.
#[track_caller]
fn root_day(row: &str, tasks: Vec<Task>, in_root: bool, want: u32) {
    let mut world = tasks.into_iter().fold(World::new(&[RCONV]), World::task);
    world.start.get_mut(&id(RCONV)).expect("it").in_root = in_root;
    let home = Home::after(world, 0, &[(RCONV, 50_000)]).sleep([1, 2]);
    assert_eq!(home.score(RCONV), Some(50_000 - want), "{row}");
}

#[test]
fn t16_in_the_root_by_what_tasks_were_shown() {
    let task = |n, label| Task::new(n, 1, label);
    let quiet = |n| task(n, Label::NoSignal);
    root_day(
        "a",
        vec![quiet(1), quiet(2).shows(&[RCONV]), quiet(3)],
        false,
        250,
    );
    root_day("b, d and e", vec![quiet(1), quiet(2)], true, 500);
    root_day("c", vec![quiet(1).shows(&[RCONV])], false, 250);
    root_day("f", vec![quiet(1).without_records()], true, 250);
    root_day("g", vec![quiet(1).without_records()], false, 500);
    root_day(
        "h",
        vec![task(1, Label::Discarded).shows(&[RCONV])],
        false,
        250,
    );
}

#[test]
fn t17_days_of_a_project_and_of_the_user() {
    let world = World::new(&[CONV, BCONV, UPREF])
        .worked(PA, &[1, 4])
        .worked(PB, &[1, 2])
        .task(Task::new(1, 2, Label::NoSignal).of(PB).shows(&[UPREF]));
    let scores = [CONV, BCONV, UPREF].map(|node| (node, 50_000));
    let nights: [&[i64]; 2] = [&[1, 2, 3, 4, 5], &[5]];
    for nights in nights {
        let home = Home::after(world.clone(), 0, &scores).sleep(nights.iter().copied());
        assert_eq!(home.score(CONV), Some(49_000));
        assert_eq!(home.score(BCONV), Some(49_000));
        assert_eq!(home.score(UPREF), Some(49_375));
        let lines = home.lines.iter().filter(|line| line.night > 0);
        let keys = lines.map(|line| line.key.clone());
        let decays: Vec<_> = keys.filter(|key| key.starts_with("decay:")).collect();
        let want = [
            (PA, 1),
            (PB, 1),
            ("user", 1),
            (PB, 2),
            ("user", 2),
            (PA, 4),
            ("user", 4),
        ];
        assert_eq!(
            decays,
            want.map(|(of, n)| format!("decay:{of}:{}", day_text(n)))
        );
    }
}

#[test]
fn t18_one_line_for_each_scope_and_day() {
    let ids = [CONV, PREF, RCONV, RPREF, OWN, PIN];
    let shown = [RCONV, RPREF, OWN, PIN];
    let world = shown_daily(World::new(&ids), &shown, 10..11);
    let home = Home::after(world, 9, &ids.map(|node| (node, 50_000))).sleep([11]);
    let event = home.event(&format!("decay:{PA}:{}", day_text(10)));
    let want = format!(
        r#"{{"kind":"decay","scope":"{PA}","day":"2027-01-01","amounts":{{"125":["rpf00001"],"250":["prf00001","rcn00001","wnn00001"],"500":["cnv00001"]}}}}"#
    );
    assert_eq!(serde_json::to_string(event).expect("json"), want);
}

#[test]
fn t18_an_empty_line_and_a_long_one() {
    let used = Task::new(1, 10, Label::NoSignal).declares(&[CONV]);
    let world = World::new(&[CONV]).task(used).worked(PB, &[10]);
    let home = Home::after(world, 9, &[(CONV, 50_000)]).sleep([11]);
    let event = home.event(&format!("decay:{PA}:{}", day_text(10)));
    assert!(matches!(event, Event::Decay { amounts, .. } if *amounts == BTreeMap::new()));
    let ends = r#""amounts":{}}"#;
    assert!(serde_json::to_string(event).expect("json").ends_with(ends));
    assert!(
        !home.has(&format!("decay:{PB}:{}", day_text(10))),
        "PB has no memory"
    );
    let home = home.sleep([12]);
    assert_eq!(home.score(CONV), Some(49_500), "the day after it");

    let ids: Vec<String> = (0..250).map(|n| format!("cn{n:06}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let home = Home::new(World::new(&ids)).sleep([0, 1, 2]);
    let event = home.event(&format!("decay:{PA}:{}", day_text(1)));
    let line = serde_json::to_string(event).expect("json");
    assert!(line.contains(ids[249]) && line.len() < 256 * 1024 - 1_000);
}
