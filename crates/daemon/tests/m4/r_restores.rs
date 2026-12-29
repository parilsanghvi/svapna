//! Restores by the rules alone: T-M4-93 to 96, 98, 116, 118 and 119.

use svapna_daemon_lib::memory_actions::{NoPlan, Plan, is_deleted, restore, sort_links};
use svapna_daemon_lib::memory_graph::Graph;
use svapna_daemon_lib::memory_typed::Draft;
use svapna_memory::{Author, Kind, NodeFile, NodeId, ScopeKind, Timestamp};
use svapna_protocol::MemoryRefusal;

use crate::build::{Files, conflicts, dream, evidence, named_ref, opens, scope_of};
use crate::fixtures::*;
use crate::l_actions::{After, applied, later, problems};
use crate::nodes::{id, stamp};

/// TS as it was before it was deleted, by a dream and longer ago.
fn old() -> NodeFile {
    NodeFile {
        id: id(TS),
        author: dream(),
        evidence: vec![evidence("PA", "NODE-TEXT e")],
        created: stamp("2026-12-01T08:00:00Z"),
        updated: stamp("2026-12-02T08:00:00Z"),
        scope: ScopeKind::Project,
        ..m("Old advice", Kind::ProjectConvention, opens([A1]))
    }
}

fn text_of(node: &NodeFile) -> Draft {
    Draft {
        title: node.title.clone(),
        kind: node.kind,
        summary: node.summary.clone(),
        open_when: node.open_when.clone(),
        links: node.links.clone(),
        code_refs: node.code_refs.clone(),
        pinned: node.pinned,
        body: node.body.clone(),
    }
}

fn act(
    files: &Files,
    scope: &str,
    version: NodeFile,
    draft: Draft,
    parent: Option<&str>,
) -> Result<Plan, NoPlan> {
    let tree = files.view();
    let none = |_| None;
    let graph = Graph::new(&tree, &none);
    let parent = parent.map(|parent| match parent {
        "root" => NodeId::root(),
        parent => id(parent),
    });
    let of = scope_of(scope);
    restore(&graph, &of, version, draft, parent.as_ref(), later())
}

fn assert_restored(files: &Files, plan: &Plan, then: impl FnOnce(&mut After)) {
    let after = applied(files, &plan.changes);
    let mut want = After {
        t: files.clone(),
        new: String::new(),
        now: Timestamp::at(later()),
    };
    then(&mut want);
    assert!(after == want.t, "{:?}", plan.changes);
    assert_eq!(plan.action.as_str(), "restore");
    assert_eq!(problems(files, &after), []);
}

/// T-M4-93, 96, 119: a deleted memory comes back with where it came from, last under its parent, and its tombstone goes.
#[test]
fn t119_a_deleted_one() {
    for parent in ["root", A1] {
        let mut typed = old();
        typed.title = "Newer advice".to_owned();
        let plan = act(&mv(), "PA", old(), text_of(&typed), Some(parent)).expect("a plan");
        assert_eq!(plan.ids, [id(TS)]);
        assert_restored(&mv(), &plan, |after| {
            after.t.gone(&format!("PA/tombstones/{TS}"));
            let back = NodeFile {
                protected: true,
                updated: after.now.clone(),
                ..typed.clone()
            };
            after.t.add(&format!("PA/nodes/{TS}"), back);
            let at = match parent {
                "root" => "PA/root".to_owned(),
                id => format!("PA/nodes/{id}"),
            };
            after.set(&at, |n| n.links.extend(opens([TS])));
        });
    }
}

/// T-M4-95: a deleted memory of a scope with no root brings one, and only the root can be its parent.
#[test]
fn t95_into_a_scope_with_no_root() {
    let bare = mv().with(|t| {
        t.gone("PC/root");
        t.bury(&format!("PC/nodes/{C1}"));
    });
    let version = NodeFile {
        id: id(C1),
        scope: ScopeKind::Project,
        ..m("Left behind", Kind::ProjectConvention, Vec::new())
    };
    let draft = || text_of(&version);
    for parent in [A1, TS, C1] {
        let refused = act(&bare, "PC", version.clone(), draft(), Some(parent));
        assert!(
            matches!(refused, Err(NoPlan::Refused(MemoryRefusal::BadParent))),
            "{parent}: {refused:?}"
        );
    }
    let plan = act(&bare, "PC", version.clone(), draft(), Some("root")).expect("a plan");
    assert_restored(&bare, &plan, |after| {
        after.t.gone(&format!("PC/tombstones/{C1}"));
        let back = NodeFile {
            protected: true,
            updated: after.now.clone(),
            ..version.clone()
        };
        after.t.add(&format!("PC/nodes/{C1}"), back);
        after.new = C1.to_owned();
        after.first_root("PC");
    });
}

/// T-M4-93, 94, 118: an older version over a memory that is there keeps its place, and is protected even when its text is the same.
#[test]
fn t118_an_older_version() {
    let at = format!("PA/nodes/{A2}");
    let mut version = mv().node(&at);
    version.author = dream();
    version.evidence = vec![evidence("PA", "NODE-TEXT e")];
    version.created = stamp("2026-12-01T08:00:00Z");
    version.updated = stamp("2026-12-02T08:00:00Z");
    version.summary = "NODE-TEXT older".to_owned();
    version.code_refs = vec![named_ref("src/a.rs", "f", "main")];
    let mut typed = version.clone();
    typed.title = "Typed".to_owned();
    typed.code_refs.clear();
    typed.links = conflicts([U2]);
    typed.pinned = true;
    let plan = act(&mv(), "PA", version.clone(), text_of(&typed), None).expect("a plan");
    assert_restored(&mv(), &plan, |after| {
        after.set(&at, |n| {
            *n = NodeFile {
                protected: true,
                ..typed.clone()
            };
        });
    });
    let same = mv().node(&at);
    let plan = act(&mv(), "PA", same.clone(), text_of(&same), None).expect("a plan");
    assert_restored(&mv(), &plan, |after| {
        after.set(&at, |n| n.protected = true);
    });
    let protected = mv().with(|t| t.edit(&at, |n| n.protected = true));
    let same = protected.node(&at);
    let plan = act(&protected, "PA", same.clone(), text_of(&same), None).expect("a plan");
    assert_eq!(plan.changes, [], "nothing would change");
    assert_eq!(same.author, Author::User);
}

/// T-M4-98, 100, 118, 119: what a restore refuses.
#[test]
fn t98_refusals() {
    let benched = "c5c6c7c8";
    let tree = mv().with(|t| {
        let node = m("Benched", Kind::ProjectConvention, Vec::new());
        t.add(&format!("PA/bench/{benched}"), node);
    });
    let live = tree.node(&format!("PA/nodes/{A2}"));
    let unknown = NodeFile {
        id: id("x1x2x3x4"),
        ..old()
    };
    let of_bench = NodeFile {
        id: id(benched),
        ..old()
    };
    let bad = MemoryRefusal::BadParent;
    for (scope, version, parent, want) in [
        ("PA", old(), None, bad),
        ("PA", old(), Some(TS), bad),
        ("PA", old(), Some(B1), bad),
        ("PA", old(), Some(U1), bad),
        ("PA", old(), Some("x1x2x3x4"), bad),
        ("PA", old(), Some(benched), bad),
        ("PA", live.clone(), Some("root"), bad),
        ("PA", live, Some(A1), bad),
        ("PA", unknown, Some("root"), MemoryRefusal::UnknownMemory),
        ("PA", of_bench, Some("root"), MemoryRefusal::UnknownMemory),
        ("PB", old(), Some("root"), MemoryRefusal::UnknownMemory),
    ] {
        let what = format!("{} of {scope} under {parent:?}", version.id);
        let draft = text_of(&version);
        match act(&tree, scope, version, draft, parent) {
            Err(NoPlan::Refused(reason)) => assert_eq!(reason, want, "{what}"),
            other => panic!("{what}: {other:?}"),
        }
    }
    let other_kind = Draft {
        kind: Kind::Index,
        ..text_of(&old())
    };
    let refused = act(&tree, "PA", old(), other_kind, Some("root"));
    assert!(matches!(refused, Err(NoPlan::InvalidParams)), "{refused:?}");
}

/// T-M4-116: only links to a memory of some scope come back, in their order.
#[test]
fn t116_dropped_links() {
    let tree = mv().with(|t| {
        t.add("PA/bench/c5c6c7c8", m("Benched", Kind::Index, Vec::new()));
        t.bury(&format!("user/nodes/{U3}"));
    });
    let view = tree.view();
    let none = |_| None;
    let graph = Graph::new(&view, &none);
    let mut links = opens([TS, A2, "c5c6c7c8", U1, "x1x2x3x4", U3]);
    links.splice(2..2, conflicts([TS, U2]));
    let (kept, dropped) = sort_links(&graph, links);
    let mut want = opens([A2, U1]);
    want.splice(1..1, conflicts([U2]));
    assert_eq!(kept, want);
    let mut want = opens([TS, "c5c6c7c8", "x1x2x3x4", U3]);
    want.splice(1..1, conflicts([TS]));
    assert_eq!(dropped, want);
    for (id_, want) in [
        (TS, Some(true)),
        (A1, Some(false)),
        ("c5c6c7c8", None),
        ("x1x2x3x4", None),
    ] {
        let got = is_deleted(&graph, &scope_of("PA"), &id(id_)).ok();
        assert_eq!(got, want, "{id_}");
    }
    let root = is_deleted(&graph, &scope_of("PA"), &NodeId::root());
    assert!(
        matches!(root, Err(NoPlan::Refused(MemoryRefusal::UnknownMemory))),
        "{root:?}"
    );
}
