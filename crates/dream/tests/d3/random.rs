//! Random memory and random nights against the test's own parser and walks (T-D3-32, 44, 51).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use svapna_dream::{BenchState, Change, Event, OpKind};

use crate::build::short;
use crate::gen_memory::state_of;
pub use crate::gen_memory::{some_memory, some_night};
use crate::lab::{FIFTY, Night, Out};
use crate::nodes::Rng;
use crate::raw::{Look, Name, Raw};

/// The night, unless it breaks a rule; what the check says goes to the test's output.
fn sound(night: &Night) -> Option<Out> {
    let once = || {
        let out = night.run();
        after(night, &out);
        out
    };
    catch_unwind(AssertUnwindSafe(once)).ok()
}

/// The night after the checker's rounds: of two that go live tonight with one title, it refuses the later one (T-D3-68 e).
fn one_title_each(mut night: Night) -> Night {
    loop {
        let out = night.just_build();
        let after = Look::at(&out.mem.files);
        let mut titles = BTreeSet::new();
        let mut twins = out.built.touched.keys().filter(|(kind, id, _)| {
            let comes = matches!(kind, OpKind::Promote | OpKind::Unbench);
            let mut live = after.live.iter().filter(|_| comes);
            let found = live.find(|((_, known), _)| known == id.as_str());
            found.is_some_and(|((scope, _), raw)| !titles.insert((scope, &raw.fields["title"])))
        });
        let Some(key) = twins.next().cloned() else {
            return night;
        };
        let known = night.refused.insert(key, "duplicateTitle".to_owned());
        assert_eq!(known, None, "refused once a night");
    }
}

/// The smallest night this can find in ten seconds that still breaks a rule.
fn smaller(night: &Night) -> Night {
    let end = Instant::now() + Duration::from_secs(10);
    let mut night = night.clone();
    let mut size = night.list.len();
    while size > 0 {
        let mut at = 0;
        while at < night.list.len() && Instant::now() < end {
            let mut next = night.clone();
            let last = (at + size).min(next.list.len());
            next.list.drain(at..last);
            if sound(&next).is_none() {
                night = next;
            } else {
                at += size;
            }
        }
        size /= 2;
    }
    night
}

fn say(night: &Night) -> String {
    let mut text = String::new();
    for (path, bytes) in &night.mem.files.0 {
        let line = match short(path.as_str()) {
            at if at.contains("/tombstones/") => at,
            at => format!("{at} {:?}", Raw::read(bytes).links),
        };
        writeln!(text, "{line}").expect("a string");
    }
    for decision in &night.list {
        writeln!(text, "{:?}", decision.op).expect("a string");
    }
    text
}

/// What T-D3-51 asks besides what every night must hold to.
fn after(night: &Night, out: &Out) {
    let (before, after) = (Look::at(&night.mem.files), Look::at(&out.mem.files));
    let count = |look: &Look| {
        let mut all: BTreeMap<(String, String), usize> = BTreeMap::new();
        for ((scope, _), raw) in &look.live {
            if let Some(holds) = raw.fields.get("holds") {
                *all.entry((scope.clone(), holds.clone())).or_default() += 1;
            }
        }
        all
    };
    let had = count(&before);
    for (key, now) in count(&after) {
        let most = had.get(&key).copied().unwrap_or(0).max(2);
        assert!(now <= most, "{key:?}: {now} indexes");
    }
    let ids = |look: &Look| -> BTreeSet<Name> {
        look.live.keys().chain(look.bench.keys()).cloned().collect()
    };
    let gone = ids(&before).difference(&ids(&after)).count();
    let stones = after.stones.len() - before.stones.len();
    assert_eq!(gone, stones, "a tombstone for each that left");
    the_ledger_says_the_same(out);
}

/// T-D3-44: the ledger and the tree agree on every memory a dream moved.
fn the_ledger_says_the_same(out: &Out) {
    let sets = |id: &str| -> Vec<u32> {
        let all = out.built.changes.iter().filter_map(|change| match change {
            Change::Event {
                event: Event::ScoreSet { node, value, .. },
                ..
            } if node.as_str() == id => Some(*value),
            _ => None,
        });
        all.collect()
    };
    for (kind, id, _) in out.built.touched.keys() {
        let id = id.as_str();
        let state = state_of(&out.mem, id).map(|bench| bench.state);
        match kind {
            OpKind::Promote => {
                assert_eq!((sets(id), state), (vec![FIFTY], None), "{id}");
            }
            OpKind::Bench => assert_eq!(state, Some(BenchState::Probation), "{id}"),
            OpKind::BenchStale => assert_eq!(state, Some(BenchState::Stale), "{id}"),
            OpKind::Unbench => assert_eq!(state, None, "{id}"),
            OpKind::Demote | OpKind::AddEvidence | OpKind::Delete => {}
        }
    }
    for change in &out.built.changes {
        let Change::Event { event, .. } = change else {
            continue;
        };
        if let Event::Bench { since, from, .. } = event {
            assert!(from.as_str() >= since.as_str(), "{event:?}");
        }
    }
}

fn nights(seed: u64, cases: usize, most: usize) {
    let mut rng = Rng::new(seed);
    let mut applied: BTreeMap<OpKind, usize> = BTreeMap::new();
    let mut waits = 0;
    for case in 0..cases {
        let mut mem = some_memory(&mut rng);
        for round in 0..=rng.below(most) {
            let night = one_title_each(some_night(&mut rng, &mem));
            let Some(out) = sound(&night) else {
                let small = smaller(&night);
                let at = format!("seed {seed}, case {case}, night {round}");
                panic!("{at}: {}\n{}", night.list.len(), say(&small));
            };
            for (kind, ..) in out.built.touched.keys() {
                *applied.entry(*kind).or_default() += 1;
            }
            waits += out.built.waiting.len();
            mem = out.mem;
        }
    }
    assert_eq!(applied.len(), 7, "each operation was applied: {applied:?}");
    assert!(waits > cases / 4, "{waits} waited");
}

#[test]
fn t51_random_nights() {
    nights(51, 24, 3);
}

#[test]
fn t44_nights_in_a_row() {
    nights(44, 3, 10);
}

#[test]
#[ignore = "heavy: 500 trees with up to five nights each"]
fn t51_many_random_nights() {
    nights(5_151, 500, 5);
}

#[test]
#[ignore = "heavy: 20,000 trees, on demand"]
fn t51_all_random_nights() {
    nights(515_151, 20_000, 5);
}
