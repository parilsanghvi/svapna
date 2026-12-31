//! What must be so after any night: SAME, REACH, MINE and ONCE of the cases, and what waits is kept.

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::{BenchState, Change, Decision, Earlier, Event, OpKey, OpKind, Told, kept};
use svapna_memory::{Action, Change as Edit, PathKind, Tombstone};

use crate::build::*;
use crate::judge::{briefs, check_as};
use crate::lab::{NIGHT, Night, Out, all_found, said_of};
use crate::mem::NONE;
use crate::raw::{Look, Name, Raw};

const FOLDERS: [PathKind; 3] = [PathKind::Root, PathKind::Node, PathKind::Bench];

/// Fails unless the night kept to every rule that doesn't depend on its case.
#[track_caller]
pub fn hold(night: &Night, out: &Out) {
    let (before, after) = (Look::at(&night.mem.files), Look::at(&out.mem.files));
    the_checker_takes_it(night, out);
    the_files(night, out);
    texts_are_the_same(&before, &after);
    what_the_user_keeps(night, &before, &after);
    assert_eq!(after.orphans(), Vec::<&Name>::new(), "orphans");
    every_operation_ends_one_way(night, out);
    what_waits_is_kept(night, out);
    the_ledger_fits(night, out, &after);
}

#[track_caller]
fn the_checker_takes_it(night: &Night, out: &Out) {
    let (base, next) = (&night.mem.files, &out.mem.files);
    if base == next {
        return;
    }
    let dream = Some(Action::Dream);
    let refs = night.refs.clone().unwrap_or_else(|| all_found(base));
    let found = check_as(next, Some(base), &[], Some(&refs), dream);
    assert_eq!(briefs(&found), NONE, "a dream's write");
    let found = check_as(next, None, &[], None, None);
    assert_eq!(briefs(&found), NONE, "as at a start");
}

/// Each file listed once, by path, with tonight's time and something else that changed too (WR2).
#[track_caller]
fn the_files(night: &Night, out: &Out) {
    let paths: Vec<_> = out
        .built
        .files
        .iter()
        .map(|edit| edit.path().as_str())
        .collect();
    assert!(paths.windows(2).all(|two| two[0] < two[1]), "{paths:?}");
    assert!(paths.len() <= 1_000, "{} files", paths.len());
    for edit in &out.built.files {
        let old = night.mem.files.0.get(edit.path());
        let at = short(edit.path().as_str());
        let Edit::Put { path, bytes } = edit else {
            assert!(old.is_some(), "{at}: a file that wasn't there goes");
            continue;
        };
        if !FOLDERS.contains(&path.kind()) {
            let stone = Tombstone::parse(path, bytes).expect("a tombstone");
            assert_eq!(stone.deleted.as_str(), NIGHT, "{at}");
            continue;
        }
        let new = Raw::read(bytes);
        assert!(
            new.has("updated", &format!("\"{NIGHT}\"")),
            "{at}: its time"
        );
        if let Some(old) = old {
            let old = Raw::read(old);
            let rest = |raw: &Raw| {
                let v = raw.fields["v"].clone();
                let (fields, body) = raw.text();
                (
                    v,
                    fields,
                    body.to_owned(),
                    raw.links.clone(),
                    raw.evidence.clone(),
                )
            };
            assert_ne!(rest(&old), rest(&new), "{at}: only its time changed");
        }
    }
}

/// SAME: no text differs, in `nodes/`, in `bench/` or on the way between them.
#[track_caller]
fn texts_are_the_same(before: &Look, after: &Look) {
    for (name, old) in before.live.iter().chain(&before.bench) {
        let new = after.live.get(name).or_else(|| after.bench.get(name));
        let Some(new) = new else {
            assert!(
                after.stones.contains_key(name),
                "{name:?}: gone, no tombstone"
            );
            continue;
        };
        assert_eq!(new.text(), old.text(), "{name:?}: its text");
        assert!(new.fields["v"] >= old.fields["v"], "{name:?}: `v` fell");
        let is_new = new.fields["v"] != old.fields["v"];
        assert!(
            !is_new || new.evidence != old.evidence,
            "{name:?}: `v` alone"
        );
        let stays = before.live.contains_key(name) && after.live.contains_key(name);
        if stays && old.is_users() && name.1 != "root" {
            let there = |to: &&str| {
                let own = (name.0.clone(), (*to).to_owned());
                let users = ("user".to_owned(), (*to).to_owned());
                after.live.contains_key(&own) || after.live.contains_key(&users)
            };
            for to in old.to("open").into_iter().filter(there) {
                assert!(new.to("open").contains(&to), "{name:?} lost {to}");
            }
        }
    }
}

/// MINE: what is pinned, the user's or placed by the user is where it was.
#[track_caller]
fn what_the_user_keeps(night: &Night, before: &Look, after: &Look) {
    let nodes = &night.mem.state.ledger.nodes;
    let placed = |name: &Name| {
        let known = nodes.iter().find(|(id, _)| id.as_str() == name.1);
        known.is_some_and(|(_, known)| known.placed.is_some())
    };
    for (name, old) in before.live.iter().filter(|(name, _)| name.1 != "root") {
        let pinned = old.has("pinned", "true");
        if !(pinned || old.is_users() || placed(name)) {
            continue;
        }
        assert!(after.live.contains_key(name), "{name:?} left `nodes/`");
        let (had, has) = (before.parents(name), after.parents(name));
        assert!(
            !had.contains("root") || has.contains("root"),
            "{name:?} left the root"
        );
        let left = |id: &&str| !after.live.contains_key(&(name.0.clone(), (*id).to_owned()));
        for parent in had.difference(&has) {
            assert!(left(parent), "{name:?} lost {parent}, which is there");
        }
        if !had.iter().any(left) {
            assert_eq!(has, had, "{name:?} was moved");
        }
    }
    for (name, _) in before.bench.iter().filter(|(_, old)| old.is_users()) {
        let there = after.bench.contains_key(name) || after.live.contains_key(name);
        assert!(there, "{name:?} left `bench/`");
    }
    for (name, stone) in &before.stones {
        assert_eq!(after.stones.get(name), Some(stone), "{name:?}: a tombstone");
    }
}

/// What became of each operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Applied,
    Waits,
    Fault,
    Kept,
    /// Left out for good, or back without its verdict.
    Out,
}

/// How the operation with this key ended; one way only.
#[track_caller]
pub fn end_of(out: &Out, key: &OpKey) -> End {
    let built = &out.built;
    let (_, id, scope) = key;
    let kept = Told::Kept(scope.clone(), id.clone());
    let guarded = [OpKind::Delete, OpKind::BenchStale, OpKind::Demote];
    let ends = [
        (End::Applied, built.touched.contains_key(key)),
        (
            End::Waits,
            built.waiting.iter().any(|(other, _)| other == key),
        ),
        (
            End::Fault,
            built.faults.iter().any(|(other, _)| other == key),
        ),
        (
            End::Kept,
            guarded.contains(&key.0) && built.told.contains(&kept),
        ),
    ];
    let mut ends = ends.into_iter().filter(|(_, is)| *is).map(|(end, _)| end);
    let end = ends.next().unwrap_or(End::Out);
    // Two operations of one memory may differ: the note's line names only the memory.
    let more: Vec<_> = ends.filter(|end| *end != End::Kept).collect();
    assert!(more.is_empty(), "{}: {end:?} and {more:?}", said_of(key));
    end
}

fn events_of(changes: &[Change]) -> impl Iterator<Item = &str> {
    changes.iter().filter_map(|change| match change {
        Change::Event { key, .. } => Some(key.as_str()),
        _ => None,
    })
}

/// ONCE: an operation has its own events when it was applied, once each, and none of them otherwise.
#[track_caller]
fn every_operation_ends_one_way(night: &Night, out: &Out) {
    let mut decisions: BTreeMap<OpKey, Vec<&Decision>> = BTreeMap::new();
    for decision in &night.list {
        decisions
            .entry(decision.op.key())
            .or_default()
            .push(decision);
    }
    let mut memories = 0;
    // Two operations of one memory may share a line: each line's key, and whether one of them counts.
    let mut lines: BTreeMap<&str, (bool, String)> = BTreeMap::new();
    for (key, list) in &decisions {
        let end = end_of(out, key);
        memories += usize::from(end == End::Applied && key.0 != OpKind::AddEvidence);
        if list.len() > 1 && key.0 != OpKind::AddEvidence {
            continue;
        }
        let counts = match &night.earlier {
            Earlier::None => end == End::Applied,
            Earlier::Made(keys) => keys.contains(key),
            Earlier::Unclear => continue,
        };
        for own in list.iter().flat_map(|decision| events_of(&decision.own)) {
            let line = lines.entry(own).or_insert((false, said_of(key)));
            line.0 |= counts;
        }
    }
    let keys = out.keys();
    for (own, (counts, op)) in lines {
        let count = keys.iter().filter(|key| **key == own).count();
        assert_eq!(count, usize::from(counts), "{op}: {own}");
    }
    assert!(memories <= 50, "{memories} memories");
}

/// WR12: what waits is in its item with the count it had, and nothing else is.
#[track_caller]
fn what_waits_is_kept(night: &Night, out: &Out) {
    let (stored, bad) = kept(&out.mem.state);
    assert_eq!(bad, 0, "every stored decision can be read");
    let had: BTreeSet<OpKey> = night.list.iter().map(|d| d.op.key()).collect();
    let stored: BTreeMap<OpKey, u8> = stored
        .iter()
        .map(|decision| (decision.op.key(), decision.refusals))
        .collect();
    for decision in night.list.iter().filter(|d| d.keep.is_some()) {
        let key = decision.op.key();
        let waits = end_of(out, &key) == End::Waits;
        assert_eq!(
            stored.contains_key(&key),
            waits,
            "{} is kept",
            said_of(&key)
        );
        if waits && !night.refused.contains_key(&key) {
            let most = night.list.iter().filter(|other| other.op.key() == key);
            let most = most.map(|other| other.refusals).max();
            assert_eq!(
                stored.get(&key).copied(),
                most,
                "{}: its count",
                said_of(&key)
            );
        }
    }
    for key in stored.keys().filter(|key| !had.contains(key)) {
        let was_there = kept(&night.mem.state).0.iter().any(|d| d.op.key() == *key);
        let dropped = key.0 == OpKind::Delete;
        assert!(was_there || dropped, "{} came from nowhere", said_of(key));
    }
}

/// WR10, WR13: memory and ledger agree, and no line names a memory that is nowhere.
#[track_caller]
fn the_ledger_fits(night: &Night, out: &Out, after: &Look) {
    let mut scored: BTreeSet<&str> = BTreeSet::new();
    let known = &night.mem.state.ledger.nodes;
    scored.extend(
        known
            .iter()
            .filter(|(_, n)| n.score.is_some())
            .map(|(id, _)| id.as_str()),
    );
    let before = Look::at(&night.mem.files);
    let is_in = |look: &Look, id: &str| {
        let mut names = look.live.keys().chain(look.bench.keys());
        names.any(|(_, other)| other == id)
    };
    let keys = out.keys();
    if night.earlier == Earlier::None {
        for change in &night.events {
            let Change::Event { key, event } = change else {
                continue;
            };
            let id = event.node().expect("a memory").as_str();
            let takes = !matches!(event, Event::Score { .. }) || scored.contains(id);
            let counts = is_in(&before, id) && takes;
            if counts && matches!(event, Event::ScoreSet { .. }) {
                scored.insert(id);
            }
            let count = keys.iter().filter(|other| **other == key.as_str()).count();
            assert_eq!(count, usize::from(counts), "{key}: D7's own");
        }
        for change in &out.built.changes {
            let Change::Event { key, event } = change else {
                continue;
            };
            assert!(key.starts_with(&format!("{}:", event.kind())), "{key}");
            // The mark of the first night after a fresh start is about no memory.
            if matches!(event, Event::PlacesRead { .. }) {
                continue;
            }
            let id = event.node().expect("a memory").as_str();
            assert!(
                is_in(&before, id) || is_in(after, id),
                "{key}: a memory nowhere"
            );
        }
    }
    let nodes = &out.mem.state.ledger.nodes;
    let state = |id: &str| {
        let known = nodes.iter().find(|(node, _)| node.as_str() == id);
        known
            .and_then(|(_, known)| known.bench.as_ref())
            .map(|bench| bench.state)
    };
    for (_, id) in after.live.keys() {
        let hidden = matches!(state(id), Some(BenchState::Probation | BenchState::Stale));
        assert!(
            !hidden || is_benched(&before, id),
            "{id} is live, and {:?}",
            state(id)
        );
    }
    for (_, id) in after.bench.keys() {
        let known = nodes.iter().find(|(node, _)| node.as_str() == id);
        let approved = known.is_some_and(|(_, known)| known.approved.is_some());
        assert!(!approved || state(id).is_some(), "{id} waits with no state");
    }
}

/// A memory the ledger called benched before the night, wherever its file was.
fn is_benched(before: &Look, id: &str) -> bool {
    before.live.keys().any(|(_, other)| other == id)
}
