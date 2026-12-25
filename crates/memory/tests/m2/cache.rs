//! What the checker keeps between checks, and what it never does (T-M2-11).

use std::collections::BTreeSet;

use svapna_memory::{CheckHook, Hash, MemoryChecker, NodeFile, RedactionValues};

use crate::build::*;
use crate::judge::briefs;
use crate::oracle::pad;
use crate::valid::*;

const NONE: [&str; 0] = [];

fn run(checker: &MemoryChecker, tree: &Tv, base: Option<&Tv>) -> Vec<String> {
    let base = base.map(|tree| tree as &dyn svapna_memory::TreeView);
    briefs(&checker.check(tree, base, &RedactionValues::default(), None, None))
}

#[test]
fn t11_only_changed_files_are_read_again() {
    let mut t = base();
    t.grow("PC", 'c', 500);
    let checker = MemoryChecker::new();
    let first = t.view();
    assert_eq!(run(&checker, &first, None), NONE);
    let read: BTreeSet<String> = first.take().into_iter().collect();
    let all: BTreeSet<String> = t.0.keys().map(|path| short(path.as_str())).collect();
    assert_eq!(read, all, "a start check reads every file");

    let at = format!("PC/nodes/{}", nth('c', 77));
    let next = t.with(|t| t.edit(&at, |node| node.summary = "new".to_owned()));
    let (tree, before) = (next.view(), t.view());
    assert_eq!(run(&checker, &tree, Some(&before)), NONE);
    let read: BTreeSet<String> = tree.take().into_iter().collect();
    assert_eq!(read, BTreeSet::from([at]));
    assert_eq!(before.take(), NONE);
}

#[test]
fn t11_a_child_is_measured_as_it_is_now() {
    let t = base().with(|t| pad(t, Some("PA"), "PA/nodes/aaaaaaa1", 6_000));
    let checker = MemoryChecker::new();
    let first = t.view();
    assert_eq!(run(&checker, &first, None), NONE);
    let longer = t.with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.title.push('x')));
    let want = ["PA/nodes/aaaaaaa1 openOutputTooLarge in PA 6001>6000"];
    assert_eq!(run(&checker, &longer.view(), Some(&first)), want);
    let pinned = t.with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.pinned = true));
    assert_eq!(run(&checker, &pinned.view(), Some(&first)), NONE);
    assert_eq!(run(&checker, &first, None), NONE);
}

#[test]
fn t11_old_blobs_are_dropped_and_live_ones_kept() {
    let checker = MemoryChecker::new();
    let at = "PA/nodes/aaaaaaa2";
    let mut t = base();
    assert_eq!(run(&checker, &t.view(), None), NONE);
    let mut old: Vec<Hash> = Vec::new();
    for k in 0..20 {
        let next = t.with(|t| t.edit(at, |node| node.summary = format!("edit {k}")));
        let before = t.view();
        old.push(before.blob(at));
        assert_eq!(run(&checker, &next.view(), Some(&before)), NONE);
        // Refused, so the tree before it stays the accepted one.
        let refused = next.with(|t| t.edit(at, |node| node.immune = true));
        assert_eq!(run(&checker, &refused.view(), Some(&next.view())).len(), 1);
        old.push(refused.view().blob(at));
        t = next;
    }
    let (now, last) = (t.view(), old.pop().expect("a refused blob"));
    for blob in old {
        assert!(checker.header(blob).is_none());
    }
    assert!(checker.header(last).is_some(), "the last candidate's");
    for path in t.0.keys() {
        let at = short(path.as_str());
        let kept = checker.header(now.blob(&at)).is_some();
        assert_eq!(kept, !at.contains("/tombstones/"), "{at}");
    }
    assert_eq!(now.take(), NONE);
}

#[test]
fn t11_a_header_that_was_read() {
    let checker = MemoryChecker::new();
    let t = vt();
    let tree = t.view();
    assert_eq!(run(&checker, &tree, None), NONE);
    let blobs: Vec<(String, Hash)> =
        t.0.keys()
            .map(|path| short(path.as_str()))
            .filter(|at| !at.contains("/tombstones/"))
            .map(|at| (at.clone(), tree.blob(&at)))
            .collect();
    drop(tree);
    for (at, blob) in blobs {
        let header = checker.header(blob).expect("a hit");
        let node = t.node(&at);
        assert_eq!(header.body_len, node.body.len(), "{at}");
        let bare = NodeFile {
            body: String::new(),
            ..node
        };
        assert_eq!(header.node, bare, "{at}");
    }
}

#[test]
fn t11_a_header_that_was_not_read() {
    let checker = MemoryChecker::new();
    let t = base().with(|t| t.raw("PA/nodes/k3m9q2xa", "+++\nbroken\n"));
    let tree = t.view();
    assert!(checker.header(tree.blob("PA/nodes/aaaaaaa1")).is_none());
    assert_eq!(run(&checker, &tree, None), NONE);
    tree.take();
    let nowhere = Hash::of(&[b"no such blob"]);
    let next = base().with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.pinned = true));
    let (next, before) = (next.view(), base().view());
    let fresh = next.blob("PA/nodes/aaaaaaa2");
    for _ in 0..2 {
        assert!(checker.header(nowhere).is_none());
        assert!(checker.header(tree.blob("PA/nodes/k3m9q2xa")).is_none());
        assert!(checker.header(fresh).is_none());
        assert!(checker.header(tree.blob("PA/nodes/aaaaaaa1")).is_some());
    }
    assert_eq!((tree.take(), next.take()), (Vec::new(), Vec::new()));
    assert_eq!(run(&checker, &next, Some(&before)), NONE);
    assert_eq!(next.take(), ["PA/nodes/aaaaaaa2"]);
    assert!(checker.header(fresh).is_some());
}
