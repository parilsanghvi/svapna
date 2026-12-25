//! Deletes over random memories, against the test's own walk of the links: T-M4-107 and 113.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use svapna_daemon_lib::memory_actions::{NoPlan, Orphans, delete};
use svapna_daemon_lib::memory_graph::Graph;
use svapna_memory::{CheckHook as _, Kind, Link, MemoryChecker, NodeId, RedactionValues, Rel};

use crate::build::{Files, nth, scope_of, short};
use crate::fixtures::m;
use crate::l_actions::{applied, later, problems};
use crate::nodes::{Rng, id};

#[expect(dead_code, reason = "the daemon's reads and restores use the rest")]
#[path = "../../src/memory/graph.rs"]
mod inside;

/// Each root's and memory's links, by short path.
type Shape = BTreeMap<String, Vec<(String, Rel)>>;

fn at(scope: &str, id: &str) -> String {
    if id == "root" {
        format!("{scope}/root")
    } else {
        format!("{scope}/nodes/{id}")
    }
}

/// Memories of one scope, each with a way from the root, and random links beside.
fn grow(shape: &mut Shape, scope: &str, letter: char, others: &[String], random: &mut Rng) {
    let own: Vec<_> = (0..4 + random.below(10)).map(|k| nth(letter, k)).collect();
    shape.insert(at(scope, "root"), Vec::new());
    for (k, id) in own.iter().enumerate() {
        shape.insert(at(scope, id), Vec::new());
        let parent = match random.below(4) {
            _ if k == 0 => "root",
            0 => "root",
            1 => &own[random.below(k)],
            _ => &own[k - 1],
        };
        let links = shape.get_mut(&at(scope, parent)).expect("a parent");
        links.push((id.clone(), Rel::Open));
    }
    let all: Vec<_> = own.iter().chain(others).collect();
    for from in std::iter::once("root").chain(own.iter().map(String::as_str)) {
        for _ in 0..random.below(3) {
            let to = (*random.pick(&all)).clone();
            let is_open = from == "root" || random.below(3) > 0;
            let rel = if is_open { Rel::Open } else { Rel::Conflicts };
            let links = shape.get_mut(&at(scope, from)).expect("a memory");
            if from != to && !links.contains(&(to.clone(), rel)) {
                links.insert(random.below(links.len() + 1), (to, rel));
            }
        }
    }
}

fn random_shape(random: &mut Rng) -> Shape {
    let mut shape = Shape::new();
    grow(&mut shape, "user", 'a', &[], random);
    let users: Vec<_> = ids_of(&shape, "user").into_iter().collect();
    grow(&mut shape, "PA", 'b', &users, random);
    grow(&mut shape, "PB", 'c', &users, random);
    shape
}

fn files_of(shape: &Shape) -> Files {
    let mut files = Files::default();
    for (path, links) in shape {
        let (scope, _) = path.split_once('/').expect("a scope");
        let links = links.iter().map(|(to, rel)| Link {
            to: id(to),
            rel: *rel,
        });
        if path.ends_with("/root") {
            files.root(scope, []);
            files.join(path, links.collect());
        } else {
            let node = m(&format!("At {path}"), Kind::Index, links.collect());
            files.add(path, node);
        }
    }
    files
}

fn shape_of(files: &Files) -> Shape {
    let paths = files.0.keys().map(|path| short(path.as_str()));
    paths
        .filter(|path| !path.contains("/tombstones/"))
        .map(|path| {
            let links = files.node(&path).links.into_iter();
            let links = links.map(|link| (link.to.to_string(), link.rel)).collect();
            (path, links)
        })
        .collect()
}

fn ids_of(shape: &Shape, scope: &str) -> BTreeSet<String> {
    let nodes = format!("{scope}/nodes/");
    let ids = shape.keys().filter_map(|path| path.strip_prefix(&nodes));
    ids.map(str::to_owned).collect()
}

/// How far each memory of a scope is from its root over `open` links, with one memory left out.
fn walk(shape: &Shape, scope: &str, without: Option<&str>) -> BTreeMap<String, usize> {
    let mut far = BTreeMap::new();
    let mut next = VecDeque::from([("root".to_owned(), 0)]);
    while let Some((from, steps)) = next.pop_front() {
        let Some(links) = shape.get(&at(scope, &from)) else {
            continue;
        };
        if without == Some(&from) || far.contains_key(&from) {
            continue;
        }
        far.insert(from, steps);
        let open = links.iter().filter(|(_, rel)| *rel == Rel::Open);
        next.extend(open.map(|(to, _)| (to.clone(), steps + 1)));
    }
    far
}

fn orphans_of(shape: &Shape, scope: &str, id: &str) -> Vec<String> {
    let reached = walk(shape, scope, Some(id));
    let mut ids = ids_of(shape, scope);
    ids.retain(|other| other != id && !reached.contains_key(other));
    ids.into_iter().collect()
}

fn names(ids: &[NodeId]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

/// T-M4-107 [P]: the orphans are those the test's own walk finds, and `keepUnder` is the nearest `open` parent.
#[test]
fn t107_random_previews() {
    let mut random = Rng::new(107);
    let (mut stranding, mut ties) = (0, 0);
    for round in 0..400 {
        let shape = random_shape(&mut random);
        let files = files_of(&shape);
        let tree = files.view();
        let checker = MemoryChecker::new();
        let found = checker.check(&tree, None, &RedactionValues::default(), None, None);
        assert_eq!(found, [], "round {round}");
        tree.take();
        let kept = |blob| (round % 2 == 0).then(|| checker.header(blob)).flatten();
        let graph = inside::Graph::new(&tree, &kept);
        for scope in ["user", "PA", "PB"] {
            for gone in ids_of(&shape, scope) {
                let what = format!("round {round}, {gone} of {scope}: {shape:?}");
                let (of, node) = (scope_of(scope), id(&gone));
                let orphans = graph.orphans(&of, &node).expect("orphans");
                assert_eq!(names(&orphans), orphans_of(&shape, scope, &gone), "{what}");
                let parents = graph.open_parents(&of, &node).expect("parents");
                let parents = graph.nearest_first(&of, parents).expect("parents");
                let far = walk(&shape, scope, None);
                let mut want: Vec<_> = far
                    .iter()
                    .filter(|(from, _)| {
                        shape[&at(scope, from)].contains(&(gone.clone(), Rel::Open))
                    })
                    .map(|(from, steps)| (*steps, from.clone()))
                    .collect();
                want.sort();
                ties += usize::from(want.len() > 1 && want[0].0 == want[1].0);
                let want: Vec<_> = want.into_iter().map(|(_, from)| from).collect();
                assert_eq!(names(&parents), want, "{what}");
                stranding += usize::from(!orphans.is_empty());
                assert!(!orphans.contains(&parents[0]), "{what}");
            }
        }
        assert_eq!(tree.take().is_empty(), round % 2 == 0, "headers at hand");
    }
    assert!(stranding > 500 && ties > 20, "{stranding} {ties}");
}

/// T-M4-113 [P]: after any delete everything left is reachable, and only what was said is gone.
#[test]
fn t113_random_deletes() {
    let mut random = Rng::new(113);
    let (mut kept_some, mut deleted_some) = (0, 0);
    for round in 0..3_000 {
        let shape = random_shape(&mut random);
        let scope = *random.pick(&["user", "PA", "PB"]);
        let own: Vec<_> = ids_of(&shape, scope).into_iter().collect();
        let gone = random.pick(&own).clone();
        let orphans = orphans_of(&shape, scope, &gone);
        let is_keep = random.flag();
        let allowed: Vec<_> = std::iter::once("root".to_owned())
            .chain(own.iter().cloned())
            .filter(|under| *under != gone && !orphans.contains(under))
            .collect();
        let under = random.pick(&allowed).clone();
        let choice = if is_keep {
            Orphans::Keep(if under == "root" {
                NodeId::root()
            } else {
                id(&under)
            })
        } else {
            Orphans::Delete(orphans.len())
        };
        let what = format!("round {round}: {gone} of {scope}, {choice:?} in {shape:?}");
        let files = files_of(&shape);
        let tree = files.view();
        let unnamed = |_| None;
        let graph = Graph::new(&tree, &unnamed);
        let (of, node) = (scope_of(scope), id(&gone));
        for wrong in [None, Some(Orphans::Delete(orphans.len() + 1))] {
            match delete(&graph, &of, &node, wrong, later()) {
                Err(NoPlan::WouldOrphan(n)) => assert_eq!(n, orphans.len(), "{what}"),
                Ok(_) if orphans.is_empty() => {}
                other => panic!("{what}: {other:?}"),
            }
        }
        let plan = delete(&graph, &of, &node, Some(choice), later()).expect(&what);
        let after = applied(&files, &plan.changes);
        assert_eq!(problems(&files, &after), [], "{what}");
        let mut lost = BTreeSet::from([gone.clone()]);
        if !is_keep {
            lost.extend(orphans.iter().cloned());
        }
        let ids: Vec<_> = lost.iter().cloned().collect();
        assert_eq!(names(&plan.ids), ids, "{what}");
        let now = shape_of(&after);
        for of in ["user", "PA", "PB"] {
            let mut want = ids_of(&shape, of);
            if of == scope {
                want.retain(|id| !lost.contains(id));
            }
            assert_eq!(ids_of(&now, of), want, "{what}");
        }
        for (path, links) in &now {
            let mut want: Vec<_> = shape[path].clone();
            if is_keep && *path == at(scope, &under) && !orphans.is_empty() {
                let children = shape[&at(scope, &gone)].iter();
                let children =
                    children.filter(|(to, rel)| *rel == Rel::Open && orphans.contains(to));
                let place = want
                    .iter()
                    .position(|link| *link == (gone.clone(), Rel::Open));
                let place = place.unwrap_or(want.len());
                want.splice(place..place, children.cloned());
            }
            want.retain(|(to, _)| !lost.contains(to));
            assert_eq!(*links, want, "{path}, {what}");
        }
        let some = usize::from(!orphans.is_empty());
        *(if is_keep {
            &mut kept_some
        } else {
            &mut deleted_some
        }) += some;
    }
    assert!(
        kept_some > 200 && deleted_some > 200,
        "{kept_some} {deleted_some}"
    );
}
