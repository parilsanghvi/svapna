//! GEN7: random histories, each night of which must leave what REF leaves (T-D7-26, 27).

use std::collections::BTreeSet;
use std::num::NonZero;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use svapna_dream::reading::Cause;
use svapna_dream::{BenchState, Label, Origin};

use crate::house::Home;
use crate::model::Model;
use crate::nodes::Rng;
use crate::world::*;

const DAYS: i64 = 140;
const LABELS: [Label; 8] = [
    Label::Discarded,
    Label::Abandoned,
    Label::Corrected,
    Label::PassedFirst,
    Label::PassedAfterRetry,
    Label::Failed,
    Label::ReviewedClean,
    Label::NoSignal,
];
/// A memory that the user makes in some histories.
const MADE: &str = "mde00001";

/// What a history may have in it.
#[derive(Clone, Copy, PartialEq)]
enum Has {
    /// Nothing that OD4 names.
    Plain,
    /// Labels, causes and words found late, and looks at code.
    Late,
    /// All of it, and an index and the user's own memories.
    All,
}

fn chance(rng: &mut Rng, percent: usize) -> bool {
    rng.below(100) < percent
}

fn time_of(rng: &mut Rng, late: usize) -> i64 {
    let after = i64::try_from(rng.below(50)).expect("small");
    if chance(rng, late) {
        LATE + after
    } else {
        9 * 60 + after * 10
    }
}

fn some<'a>(rng: &mut Rng, ids: &[&'a str], percent: usize) -> Vec<&'a str> {
    ids.iter()
        .copied()
        .filter(|_| chance(rng, percent))
        .collect()
}

/// One history, and the nights that are missed in its second home.
fn history(seed: u64, has: Has) -> (World, BTreeSet<i64>) {
    let mut rng = Rng::new(seed);
    let rng = &mut rng;
    let mut ids = match rng.below(3) {
        0 => vec![CONV, PREF, RCONV, RPREF],
        1 => vec![CONV, RCONV, UPREF, PTR],
        _ => vec![PREF, RCONV, PTR, PTR2],
    };
    if has == Has::All {
        ids.extend([IDX, PIN, OWN, EDIT]);
    }
    let mut world = World::new(&ids);
    ids.push(MADE);
    let idle = (0..DAYS).filter(|_| chance(rng, 20)).collect::<Vec<_>>();
    world = world.quiet(idle.iter().copied());
    let mut count = 0;
    for day in 0..DAYS {
        let tasks = if idle.contains(&day) {
            0
        } else {
            1 + rng.below(2)
        };
        for _ in 0..tasks {
            count += 1;
            world = world.task(random_task(rng, &ids, (count, day), has));
        }
    }
    acts(rng, &mut world, &ids);
    words(rng, &mut world, &ids, has);
    if has != Has::Plain {
        for node in [PTR, PTR2] {
            let mut answers = vec![(0, Some(false))];
            for night in 1..DAYS {
                if chance(rng, 6) {
                    let answer = *rng.pick(&[Some(true), Some(true), Some(false), None]);
                    answers.push((night, answer));
                }
            }
            world = world.code(node, &answers);
        }
    }
    let mut missed = BTreeSet::new();
    let mut day = 2;
    while day < DAYS - 10 {
        let from = day + i64::try_from(rng.below(25)).expect("small");
        let long = 1 + i64::try_from(rng.below(12)).expect("small");
        missed.extend(from..(from + long).min(DAYS - 5));
        day = from + long + 1;
    }
    (world, missed)
}

fn random_task(rng: &mut Rng, ids: &[&str], (count, day): (usize, i64), has: Has) -> Task {
    let start = 8 * 60 + i64::try_from(rng.below(10 * 60)).expect("small");
    let began = if chance(rng, 20) { day - 2 } else { day };
    let end = start + 1 + i64::try_from(rng.below(120)).expect("small");
    let label = *rng.pick(&LABELS);
    let mut task = Task::new(count, day, label)
        .between(on(began, start), on(day, end))
        .declares(&some(rng, ids, 12))
        .opens(&some(rng, ids, 25))
        .shows(&some(rng, &[RCONV, RPREF, UPREF, PIN, OWN], 60));
    if chance(rng, 10) {
        task = task.weakened();
    }
    if label == Label::NoSignal && chance(rng, 20) {
        task = task.unread();
    }
    let is_late = has != Has::Plain;
    if chance(rng, 60) {
        let night = if is_late && chance(rng, 30) {
            day + i64::try_from(rng.below(12)).expect("small")
        } else {
            day
        };
        let cause = if chance(rng, 80) {
            Cause::Memory
        } else {
            Cause::Model
        };
        let had: Vec<&str> = ids.iter().copied().filter(|one| *one != IDX).collect();
        let node = (cause == Cause::Memory).then(|| *rng.pick(&had));
        task = task.because(night, cause, node);
        if let Some(node) = node.filter(|_| chance(rng, 70)) {
            task = task.opens(&[node]);
        }
    }
    if is_late && chance(rng, 15) {
        task = task.final_in(day + 4 + i64::try_from(rng.below(9)).expect("small"));
    }
    task
}

fn acts(rng: &mut Rng, world: &mut World, ids: &[&str]) {
    let mut made = false;
    let mut all: Vec<(i64, &str, What)> = Vec::new();
    for day in 1..DAYS {
        while chance(rng, 7) {
            let at = on(day, time_of(rng, 40));
            let node = *rng.pick(ids);
            let what = *rng.pick(&[
                What::Pin,
                What::Unpin,
                What::Unpin,
                What::Reword,
                What::Restore,
                What::Place(true),
                What::Place(false),
                What::Recode,
            ]);
            all.push((at, node, what));
        }
        if !made && chance(rng, 2) {
            made = true;
            all.push((on(day, time_of(rng, 40)), MADE, What::Make(chance(rng, 50))));
        }
    }
    all.sort_by_key(|(at, ..)| *at);
    // The user can do nothing to a memory before it is there.
    let first = all
        .iter()
        .position(|(_, node, what)| *node == MADE && matches!(what, What::Make(_)));
    for (n, (at, node, what)) in all.into_iter().enumerate() {
        let is_early = node == MADE && first.is_none_or(|first| n < first);
        let is_moved_index = node == IDX && !matches!(what, What::Place(_));
        if !is_early && !is_moved_index {
            *world = std::mem::take(world).act(at, node, what);
        }
    }
}

fn words(rng: &mut Rng, world: &mut World, ids: &[&str], has: Has) {
    let scored: Vec<&str> = ids.iter().copied().filter(|one| *one != IDX).collect();
    let is_late = has != Has::Plain;
    let mut message = 0;
    for day in 0..DAYS {
        let at = on(day, time_of(rng, 25));
        let late = if is_late && chance(rng, 40) {
            i64::try_from(rng.below(9)).expect("small")
        } else {
            0
        };
        let found = first_night(at) + late;
        if chance(rng, 5) {
            let node = *rng.pick(&scored);
            let mut own = world.tasks.iter().filter(|task| task.ended() == day);
            let task = own
                .next_back()
                .map_or_else(|| format!("l:w{day:07}"), |task| format!("t:{}", task.id));
            *world = std::mem::take(world).against_found(at, node, &task, found);
        }
        let at = on(day, time_of(rng, 25) + 1);
        let found = first_night(at) + late;
        if chance(rng, 5) {
            let node = *rng.pick(&scored);
            message += 1;
            let origin = if chance(rng, 80) {
                Origin::Typed
            } else {
                Origin::Reply
            };
            *world = std::mem::take(world).source(at, node, message, found, origin);
            if is_late && chance(rng, 30) {
                let last = world.again.last_mut().expect("it");
                last.written = found + i64::try_from(rng.below(15)).expect("small");
            }
        }
    }
}

/// REF and svapna on the same night.
fn same(what: &str, home: &Home, model: &Model) {
    let there: Vec<_> = home.mem.keys().collect();
    assert_eq!(
        there,
        model.all.keys().collect::<Vec<_>>(),
        "{what}: what is there"
    );
    for (id, own) in &model.all {
        let known = home.state.nodes.get(id);
        let score = known.and_then(|known| known.score).map(i64::from);
        assert_eq!(
            score,
            own.score,
            "{what}: the score of {id}, {:?}",
            home.about(id.as_str())
        );
        let Some(known) = known else { continue };
        let strikes: Vec<_> = known.strikes.iter().map(|one| one.task.clone()).collect();
        assert_eq!(strikes, own.strikes, "{what}: the strikes of {id}");
        let bench = own
            .bench
            .map(|(state, since, from)| (state, day_text(since), day_text(from)));
        assert_eq!(
            home.bench(id.as_str()),
            bench,
            "{what}: the bench of {id}, {:?}",
            home.about(id.as_str())
        );
        let file = &home.mem[id];
        let places = (file.live, file.in_root, file.pinned, file.by_user);
        assert_eq!(
            places,
            (own.live, own.in_root, own.pinned, own.by_user),
            "{what}: {id}"
        );
    }
}

/// Never on the deletion bench at the end of a day with a pin, and no such day in a decay line.
fn pinned_rests(what: &str, home: &Home) {
    for (id, one) in &home.mem {
        if one.pinned {
            let bench = home.bench(id.as_str()).map(|bench| bench.0);
            assert_ne!(bench, Some(BenchState::Deletion), "{what}: {id} is pinned");
        }
    }
}

#[derive(Default)]
struct Counts {
    differ: usize,
    deleted: usize,
}

/// Names the seed of a history that fails.
struct Named(u64);

impl Drop for Named {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("GEN7 failed with the seed {}", self.0);
        }
    }
}

fn run(seed: u64, has: Has, counts: &mut Counts) {
    let _named = Named(seed);
    let (world, missed) = history(seed, has);
    let mut homes = [Home::new(world.clone()), Home::new(world.clone())];
    let mut models = [Model::new(world.clone()), Model::new(world)];
    let mut parted = BTreeSet::new();
    for n in 0..DAYS {
        let is_missed = missed.contains(&n);
        for (which, (home, model)) in homes.iter_mut().zip(&mut models).enumerate() {
            if which == 1 && is_missed {
                continue;
            }
            home.night(n);
            model.night(n);
            let what = format!("seed {seed}, home {which}, NIGHT({n})");
            same(&what, home, model);
            pinned_rests(&what, home);
        }
        if is_missed {
            continue;
        }
        let [all, few] = &homes;
        parted.extend(all.gone.keys().chain(few.gone.keys()).cloned());
        for (id, standing) in all.standings() {
            if parted.contains(&id) || few.standings().get(&id) == Some(&standing) {
                continue;
            }
            let what = format!("seed {seed}, NIGHT({n}), {id}");
            assert!(
                has != Has::Plain,
                "{what}: {standing:?}, {:?}",
                few.standings().get(&id)
            );
            counts.differ += 1;
            parted.insert(id);
        }
        if has == Has::Plain {
            for (id, (night, _)) in &few.gone {
                let on_time = all.gone.get(id).map(|gone| gone.0);
                assert!(
                    on_time.is_some_and(|on_time| on_time <= *night),
                    "seed {seed}: {id}"
                );
            }
        }
    }
    counts.deleted += homes[0].gone.len() + homes[1].gone.len();
}

fn histories(has: Has, seeds: Range<u64>) {
    println!("GEN7 with the seeds {seeds:?}");
    let cores = std::thread::available_parallelism().map_or(2, NonZero::get);
    let next = AtomicU64::new(seeds.start);
    let work = || {
        let mut counts = Counts::default();
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= seeds.end {
                return counts;
            }
            run(seed, has, &mut counts);
        }
    };
    let all: Vec<Counts> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        let ended = threads.into_iter().map(std::thread::ScopedJoinHandle::join);
        ended.map(|one| one.expect("every history holds")).collect()
    });
    let sum = |of: fn(&Counts) -> usize| all.iter().map(of).sum::<usize>();
    let (differ, deleted) = (sum(|one| one.differ), sum(|one| one.deleted));
    println!("{differ} memories differed, {deleted} were deleted");
    assert!(deleted > 0, "the histories reach deletions");
}

#[test]
fn t26_missed_nights_change_nothing() {
    histories(Has::Plain, 0..40);
}

#[test]
fn t26_missed_nights_and_what_od4_names() {
    histories(Has::Late, 10_000..10_040);
}

#[test]
fn t27_what_never_happens() {
    histories(Has::All, 20_000..20_040);
}

#[test]
fn t26_t27_many_random_histories() {
    histories(Has::Plain, 0..700);
    histories(Has::Late, 10_000..10_700);
    histories(Has::All, 20_000..20_700);
}
