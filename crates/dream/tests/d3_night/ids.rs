//! The ids of new indexes come from the run alone, so that a night played again gives the same bytes (T-D3-88).

use std::collections::BTreeSet;

use svapna_dream::NightEnd;
use svapna_memory::{NodeId, Scope};
use svapna_store::RunId;

use crate::build::{Files, opens};
use crate::home::pa;
use crate::lab::*;
use crate::rig::{Place, files_at};

const ONE: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
const OTHER: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e02";

type Ids = BTreeSet<String>;

/// A night that needs an index of preferences in PA, which MEM-D has none of, and changes the user scope.
fn night_on(mem: &Mem) -> Night {
    mem.night([demote("PA/pp000001"), promote("user/vb000002")])
}

fn ten(what: &str, ids: Vec<String>) -> Ids {
    let count = ids.len();
    let ids: Ids = ids.into_iter().collect();
    assert_eq!((count, ids.len()), (10, 10), "{what}: {ids:?}");
    assert!(ids.iter().all(|id| NodeId::parse(id).is_some()), "{ids:?}");
    ids
}

/// The ids of the new indexes in PA.
fn new_indexes(before: &Files, after: &Files) -> Vec<String> {
    let new = after.0.keys().filter(|path| !before.0.contains_key(path));
    let new = new.filter(|path| path.as_str().contains("/nodes/") && *path.scope() == pa());
    new.map(|path| path.id().to_string()).collect()
}

/// Tries the night on a full disk, gives the ids that the run stored, since they go with its end, and then commits it.
fn stored_then_done(what: &str, place: &Place) -> [Vec<String>; 2] {
    let seam = &place.w().seam;
    seam.refuse("write runs/R/result.json");
    place.commit().expect_err("a full disk");
    let ids = [pa(), Scope::User].map(|scope| place.index_ids(&scope));
    seam.calm();
    assert_eq!(place.commit().expect(what), NightEnd::Applied, "{what}");
    ids
}

/// The night under this run id in a home of its own: the ids of PA and of the user scope, and memory afterwards.
fn play(label: &str, run: &str, mem: &Mem) -> ([Ids; 2], Files) {
    let mut place = Place::new(label, night_on(mem));
    place.reopen_for(&RunId::parse(run).expect("a run id"));
    place.begin_plain();
    assert_eq!(place.id().as_str(), run, "{label}");
    let ids = stored_then_done(label, &place).map(|ids| ten(label, ids));
    let after = files_at(&place.home.lab, place.home.lab.live());
    let [new] = &new_indexes(&mem.files, &after)[..] else {
        panic!("{label}: one new index");
    };
    assert!(ids[0].contains(new), "{label}: {new} isn't one of the ten");
    (ids, after)
}

#[test]
fn t88_the_same_night_in_two_homes() {
    let mem = Mem::d();
    let (ids, files) = play("ids-one", ONE, &mem);
    let (again, same) = play("ids-in-a-home-with-a-longer-name", ONE, &mem);
    assert_eq!(again, ids);
    assert!(same == files, "the same night gave other bytes");
    let (others, _) = play("ids-other-run", OTHER, &mem);
    let [project, user] = &ids;
    assert!(project.is_disjoint(user), "two scopes: {ids:?}");
    for own in &ids {
        for other in &others {
            assert!(own.is_disjoint(other), "two runs: {own:?} {other:?}");
        }
    }
}

#[test]
fn t88_a_taken_id_is_skipped() {
    let mem = Mem::d();
    let ([free, _], _) = play("ids-free", ONE, &mem);
    let all: Vec<&String> = free.iter().collect();
    let taken = mem.with(|mem| {
        for (at, scope) in ["PA", "PB"].into_iter().enumerate() {
            let [live, benched, buried] = [0, 2, 4].map(|n| all[n + at]);
            let title = |what: &str| convention(&format!("{what} in {scope}"));
            mem.live(&format!("{scope}/{live}"), title("Live"), 50_000);
            let link = opens([live.as_str()]);
            mem.files.join(&format!("{scope}/root"), link);
            mem.benched(&format!("{scope}/{benched}"), title("Benched"));
            mem.files.old_tomb(&format!("{scope}/tombstones/{buried}"));
        }
    });
    let ([ids, _], _) = play("ids-six-taken", ONE, &taken);
    for (n, id) in all.iter().enumerate() {
        assert_eq!(ids.contains(*id), n >= 6, "number {n}, {id}: {ids:?}");
    }
    let taken = mem.with(|mem| {
        for id in &all {
            mem.files.old_tomb(&format!("PB/tombstones/{id}"));
        }
    });
    let ([ids, _], _) = play("ids-all-taken", ONE, &taken);
    assert!(ids.is_disjoint(&free), "{ids:?}");
}

#[test]
fn t88_a_resumed_run_keeps_what_it_stored() {
    let mem = Mem::d();
    let mut place = Place::begun("ids-stored", night_on(&mem));
    let stored = place.index_ids(&pa());
    place.restart();
    place.begin_plain();
    assert!(place.run().resumed());
    let [again, _] = stored_then_done("the night", &place);
    assert_eq!(again, stored);
    let after = files_at(&place.home.lab, place.home.lab.live());
    assert_eq!(new_indexes(&mem.files, &after), stored[..1]);
}
