//! Random nights over a real memory with the user in between (T-D3-52), and writers that break the rules (T-D3-53).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use svapna_dream::{DreamError, NightEnd, Recovery};
use svapna_memory::{Action, MemoryError, PathKind, WriteInputs};

use crate::build::{Files, full, short};
use crate::gen_memory::{some_memory, some_night, the_user};
use crate::lab::*;
use crate::nodes::Rng;
use crate::raw::Look;
use crate::rig::{Place, at};
use crate::user::{Hand, diff, night_of_the_rows};

/// What the user did in one case: the files after the last act.
type Told = Arc<Mutex<Vec<(Action, Files)>>>;

/// One random act of the user on the memory of now.
fn act(rng: &Mutex<Rng>, hand: &Hand, told: &Told) {
    let mut rng = rng.lock().expect("rng");
    let old = hand.files();
    let mut mem = Mem::of(old.clone());
    let Some(action) = the_user(&mut rng, &mut mem) else {
        return;
    };
    let made = hand.try_on(hand.at(), &diff(&old, &mem.files), action);
    made.unwrap_or_else(|e| panic!("the user's {action:?}: {e}"));
    told.lock().expect("told").push((action, mem.files));
}

/// What the user gave last is what memory holds.
fn keeps_the_users(told: &Told, after: &Files) {
    let (told, after) = (told.lock().expect("told"), Look::at(after));
    let Some((_, last)) = told.last() else {
        return;
    };
    let users = Look::at(last);
    for (name, stone) in &users.stones {
        assert_eq!(after.stones.get(name), Some(stone), "{name:?} is back");
        assert!(!after.live.contains_key(name) && !after.bench.contains_key(name));
    }
    for (name, old) in &users.live {
        if name.1 != "root" && (old.is_users() || old.has("pinned", "true")) {
            assert_eq!(
                after.live.get(name).map(crate::raw::Raw::text),
                Some(old.text())
            );
        }
    }
}

fn one(mut rng: Rng) -> usize {
    let mem = some_memory(&mut rng);
    let mut night = some_night(&mut rng, &mem);
    night.refused.clear();
    night.without_memory = false;
    let first = night.just_build();
    let touched: Vec<String> = first.changed();
    let mut place = Place::begun("random", night);
    if !touched.is_empty() && rng.below(3) == 0 {
        let path = at(rng.pick(&touched));
        place.refuse(vec![vec![("scripted", path)]]);
    }
    // A night without files holds memory while its result is placed.
    let is_late = !touched.is_empty() && rng.below(4) == 0;
    let (point, acts) = if is_late {
        ("placed runs/R/result.json", 1)
    } else {
        ("built", rng.below(4))
    };
    let is_lost = rng.below(4) == 0;
    let (told, rng): (Told, _) = (Told::default(), Mutex::new(rng));
    if acts > 0 {
        let (hand, told, left) = (place.hand(), Arc::clone(&told), Mutex::new(acts));
        place.w().seam.on(point, move || {
            let mut left = left.lock().expect("left");
            if *left > 0 {
                *left -= 1;
                act(&rng, &hand, &told);
            }
        });
    }
    if is_lost {
        place.w().seam.refuse("append ledger.jsonl");
    }
    match place.commit() {
        Ok(NightEnd::Applied) => {}
        Ok(NightEnd::Empty) => return 0,
        Err(DreamError::Unapplied { .. }) if is_lost => {
            place.restart();
            let run = place.id().clone();
            assert_eq!(
                place.w().recover().expect("recover"),
                Recovery::Applied { run }
            );
        }
        other => panic!("{other:?}"),
    }
    let out = place.applied("random");
    keeps_the_users(&told, &out.mem.files);
    out.built.files.len()
}

/// This many homes, on this many threads.
fn nights(seed: u64, cases: usize, threads: usize) {
    let wrote = AtomicUsize::new(0);
    let run = |first: usize| {
        for case in (first..cases).step_by(threads) {
            let own = Rng::new(seed * 100_000 + case as u64);
            let done = catch_unwind(AssertUnwindSafe(|| one(own)));
            let Ok(files) = done else {
                panic!("seed {seed}, case {case}: see above");
            };
            wrote.fetch_add(usize::from(files > 0), Ordering::Relaxed);
        }
    };
    std::thread::scope(|s| {
        for first in 0..threads {
            let run = &run;
            s.spawn(move || run(first));
        }
    });
    let wrote = wrote.into_inner();
    assert!(wrote * 2 > cases, "{wrote} of {cases} nights wrote memory");
}

#[test]
fn t52_random_nights_with_the_user_between() {
    nights(52, 10, 1);
}

#[test]
#[ignore = "heavy: 1,000 homes with a night each"]
fn t52_many_random_nights() {
    nights(5_252, 1_000, 8);
}

/// One change that breaks a rule, and the file the checker must name.
fn broken(rng: &mut Rng, base: &Files, t: &mut Files) -> Option<String> {
    let live: Vec<String> = base
        .0
        .keys()
        .filter(|path| path.kind() == PathKind::Node && t.0.contains_key(path))
        .map(|path| short(path.as_str()))
        .collect();
    let guarded = |t: &Files, at: &String| {
        let node = t.node(at);
        node.pinned || node.protected || node.author == svapna_memory::Author::User
    };
    let (kept, free): (Vec<_>, Vec<_>) = live.into_iter().partition(|at| guarded(base, at));
    match rng.below(6) {
        0 => {
            let at = rng.pick(&free).clone();
            t.edit(&at, |node| node.title.push('!'));
            Some(at)
        }
        1 => {
            let at = rng.pick(&free).clone();
            t.edit(&at, |node| node.body.push_str("More.\n"));
            Some(at)
        }
        2 => {
            let at = rng.pick(&kept).clone();
            crate::user::take_out(t, &at, svapna_memory::DeleteReason::Faded);
            Some(at)
        }
        3 => {
            let at = rng.pick(&kept).clone();
            crate::mem::bench(t, &at);
            Some(at)
        }
        4 => {
            let at = "PA/tombstones/pg000001".to_owned();
            t.0.remove(&full(&at)).map(|_| at)
        }
        _ => {
            let way = [
                "PA/nodes/pc000004",
                "PA/bench/ph000001",
                "user/nodes/vb000002",
            ];
            let at = (*rng.pick(&way)).to_owned();
            t.edit(&at, |node| node.summary.push('!'));
            Some(at)
        }
    }
}

fn breaks(seed: u64, cases: usize) {
    let night = night_of_the_rows();
    let place = Place::begun("breaking", night.clone());
    let (base, good) = (&night.mem.files, night.run().mem.files);
    let inputs = WriteInputs {
        refs: night.refs.clone(),
        ..WriteInputs::default()
    };
    let mut rng = Rng::new(seed);
    let objects = place.objects();
    let write = |files: &Files| {
        let changes = diff(base, files);
        place
            .w()
            .mem
            .write_run(&changes, place.base, &inputs, place.id())
    };
    for case in 0..cases {
        let mut names = Vec::new();
        let bad = good.with(|t| {
            for _ in 0..=rng.below(3) {
                names.extend(broken(&mut rng, base, t));
            }
        });
        let what = format!("seed {seed}, case {case}: {names:?}");
        let failed = write(&bad).expect_err(&what);
        let MemoryError::CheckFailed { problems } = &failed.error else {
            panic!("{what}: {failed:?}");
        };
        let ids: Vec<&str> = names
            .iter()
            .filter_map(|at| at.rsplit('/').next())
            .collect();
        let has = |id: &&str| problems.iter().any(|problem| problem.path.contains(*id));
        assert!(ids.iter().any(has), "{what}: {problems:?}");
    }
    assert_eq!(place.home.lab.live(), place.base);
    assert_eq!(place.objects(), objects, "no object of a refused write");
    write(&good).expect("the same without the changes");
}

#[test]
fn t53_writers_that_break_the_rules() {
    breaks(53, 30);
}

#[test]
#[ignore = "heavy: 500 refused writes"]
fn t53_many_writers_that_break_the_rules() {
    breaks(5_353, 500);
}
