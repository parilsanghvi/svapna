//! What a commit did to the memories of each scope, by the files before and after it (V2.5 D8 RE2).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Kind, NodeId, Rel, Scope};

use super::draft::Draft;
use crate::change::Touched;

/// The lists of a commit; each memory is in one of them. `returned` says whether a memory on the bench was live before.
pub(super) fn lists(
    before: &Draft,
    after: &Draft,
    returned: impl Fn(&Scope, &NodeId) -> bool,
) -> BTreeMap<Scope, Touched> {
    let scopes: BTreeSet<&Scope> = before.scopes().chain(after.scopes()).collect();
    let mut all = BTreeMap::new();
    for scope in scopes {
        let (then, now) = (places(before, scope), places(after, scope));
        let mut touched = Touched::default();
        let ids: BTreeSet<&NodeId> = then.keys().chain(now.keys()).copied().collect();
        for id in ids {
            let list = match (then.get(id), now.get(id)) {
                (Some(Place::Live(from, _)), Some(Place::Live(to, _))) if from == to => continue,
                (Some(Place::Live(..)), Some(Place::Live(..))) => &mut touched.moved,
                (None, Some(Place::Live(_, Kind::Index))) => &mut touched.indexed,
                (Some(Place::Bench), Some(Place::Live(..))) if returned(scope, id) => {
                    &mut touched.returned
                }
                (_, Some(Place::Live(..))) => &mut touched.promoted,
                (Some(Place::Live(..)), Some(Place::Bench)) => &mut touched.hidden,
                (None, Some(Place::Bench)) => &mut touched.benched,
                (Some(_), None) => &mut touched.deleted,
                (Some(Place::Bench), Some(Place::Bench)) | (None, None) => continue,
            };
            list.0.insert(id.clone());
        }
        if touched != Touched::default() {
            all.insert(scope.clone(), touched);
        }
    }
    all
}

/// Where a memory is: on the bench, or live under those that open it.
enum Place<'a> {
    Bench,
    Live(BTreeSet<&'a NodeId>, Kind),
}

fn places<'a>(files: &'a Draft, scope: &Scope) -> BTreeMap<&'a NodeId, Place<'a>> {
    let bench = files.bench(scope).map(|node| (&node.id, Place::Bench));
    let mut all: BTreeMap<_, _> = bench.collect();
    let live = files.all_live(scope).filter(|node| !node.id.is_root());
    all.extend(live.map(|node| (&node.id, Place::Live(BTreeSet::new(), node.kind))));
    for node in files.all_live(scope) {
        for to in node.targets(Rel::Open) {
            if let Some(Place::Live(from, _)) = all.get_mut(to) {
                from.insert(&node.id);
            }
        }
    }
    all
}
