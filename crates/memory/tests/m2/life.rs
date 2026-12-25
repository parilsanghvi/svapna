//! Memory with the real hook from end to end (T-M2-111).

use svapna_memory::{
    Action, CommitId, Kind, LiveRef, MemoryError, NodeFile, StateName, Step, UnavailableReason,
};

use crate::build::*;
use crate::judge::*;
use crate::lab::*;
use crate::rows::KNOWN;
use crate::secrets::RV1;
use crate::valid::*;

const X: &str = "x1111111";
const X_AT: &str = "user/nodes/x1111111";
const INDEX_AT: &str = "user/nodes/y1111111";
const A1_AT: &str = "PA/nodes/aaaaaaa1";

/// A home, the tree it holds, and its commit.
struct Life {
    home: Home,
    tree: Files,
    at: CommitId,
}

impl Life {
    fn act(&mut self, action: Action, change: impl FnOnce(&mut Files)) {
        let next = self.tree.with(change);
        let written = self.home.act(&self.tree, &next, &[], action);
        self.at = written.unwrap_or_else(|error| panic!("{action:?}: {error:?}"));
        self.tree = next;
        self.home.assert_ok(action.as_str(), self.at);
    }
}

/// Fails unless each call saw this whole tree alone, as a start check does.
fn assert_start_checks(calls: &[Call], tree: &Files, count: usize) {
    let files: Vec<String> = tree.0.keys().map(|path| short(path.as_str())).collect();
    assert_eq!(calls.len(), count);
    for call in calls {
        assert_eq!(call.files, files);
        assert!(
            !call.has_base && !call.has_refs && call.values == 0,
            "{call:?}"
        );
        assert_eq!(call.action, None, "a start check says no action");
        assert_eq!(call.found, []);
    }
}

#[test]
fn t111_the_life_of_a_node() {
    let home = Home::new("m2-life");
    home.hook.real();
    let at = home.at();
    let tree = Files::default();
    let mut life = Life { home, tree, at };
    life.act(Action::Create, |t| {
        t.root("user", [X]);
        t.add(X_AT, n("The node"));
    });
    life.act(Action::Create, |t| {
        t.root("PA", [A1]);
        t.add(A1_AT, n("PA one"));
        t.join(A1_AT, conflicts([X]));
    });
    life.act(Action::Edit, |t| {
        t.edit(X_AT, |node| node.body = "More.\n".to_owned());
    });
    life.act(Action::Relink, |t| {
        let links = opens([X]);
        t.add(
            INDEX_AT,
            NodeFile {
                kind: Kind::Index,
                links,
                ..n("Index")
            },
        );
        t.root("user", ["y1111111"]);
    });

    let half = life.tree.with(|t| t.bury(X_AT));
    let got = refused(life.home.act(&life.tree, &half, &[], Action::Delete));
    let want = [
        "PA/nodes/aaaaaaa1 linkToTombstone #0 ->x1111111",
        "user/nodes/y1111111 linkToTombstone #0 ->x1111111",
    ];
    assert_eq!(briefs(&got), want);
    let kept = life.tree.node(X_AT);
    life.act(Action::Delete, |t| {
        t.bury(X_AT);
        t.unlink(X);
    });
    life.act(Action::Restore, |t| {
        t.gone("user/tombstones/x1111111");
        t.add(X_AT, kept);
        t.join(INDEX_AT, opens([X]));
    });

    let base = life.at;
    life.home.steps();
    life.act(Action::Edit, |t| {
        t.edit(X_AT, |node| node.body = format!("{RV1}\n"));
    });
    assert!(life.home.steps().contains(&Step::PendingRecorded));
    life.home.cut_last_write(base);
    assert_eq!(life.home.live(), base.to_string());
    life.home.hook.take();
    life.home.restart();
    life.home.assert_ok("the cut write is finished", life.at);
    assert_start_checks(&life.home.hook.take(), &life.tree, 2);

    let orphan = life.tree.with(|t| t.add("PA/nodes/k3m9q2xa", n("Alone")));
    let outside = life.home.outside(life.at, &life.tree, &orphan);
    let (shown, last) = (LiveRef::At(outside), Some(life.at));
    let held = life.home.act(&life.tree, &orphan, &[], Action::Edit);
    assert!(matches!(held, Err(MemoryError::Held { .. })), "{held:?}");
    let got = life.home.repo().acknowledge(shown, last, &inputs(&[]));
    assert_eq!(briefs(&refused(got)), ["PA/nodes/k3m9q2xa orphan"]);
    assert_eq!(life.home.repo().status().state, StateName::Held);
    life.home.repo().revert(shown, last).expect("the revert");
    life.home.assert_ok("the revert", life.at);

    // A variable's value is now what the node's body holds.
    life.home.hook.take();
    life.home.restart();
    life.home.assert_ok("the last start", life.at);
    assert_start_checks(&life.home.hook.take(), &life.tree, 1);
    let again = life
        .tree
        .with(|t| t.edit(X_AT, |node| node.title.push('x')));
    let got = refused(life.home.write(&life.tree, &again, KNOWN));
    assert_eq!(
        briefs(&got),
        ["user/nodes/x1111111 secret body GITHUB_TOKEN"]
    );
    let other = life
        .tree
        .with(|t| t.edit(A1_AT, |node| node.title.push('x')));
    let commit = life.home.write(&life.tree, &other, KNOWN).expect("a write");
    life.home.assert_ok("another node's edit", commit);
}

#[test]
fn t111_an_acknowledge_with_a_broken_file() {
    let base = base();
    let home = Home::holding("m2-broken", &base);
    let last = home.at();
    let next = base.with(|t| {
        t.raw("PA/nodes/aaaaaaa2", "+++\nbroken\n");
        t.edit("PB/nodes/bbbbbbb1", |node| node.immune = true);
    });
    let outside = home.outside(last, &base, &next);
    home.hook.take();
    let shown = LiveRef::At(outside);
    let got = refused(home.repo().acknowledge(shown, Some(last), &inputs(KNOWN)));
    let got = briefs(&got);
    assert_eq!(codes(&got), ["notCanonical", "reservedField"], "{got:?}");
    let calls = home.hook.take();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].broken, ["PA/nodes/aaaaaaa2"]);
    assert!(calls[0].files.iter().any(|at| at == "PA/nodes/aaaaaaa2"));
    assert!(calls[0].has_base && calls[0].values == 1);
    assert_eq!(
        briefs(&calls[0].found),
        ["PB/nodes/bbbbbbb1 reservedField immune"]
    );
}

#[test]
fn t111_an_acknowledge_that_passes() {
    let base = base();
    let home = Home::holding("m2-outside", &base);
    let last = home.at();
    let next = base.with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.title.push('x')));
    let outside = home.outside(last, &base, &next);
    let shown = LiveRef::At(outside);
    let commit = home.repo().acknowledge(shown, Some(last), &inputs(KNOWN));
    home.assert_ok("the acknowledge", commit.expect("an acknowledge"));
}

#[test]
fn t111_a_refused_cut_write_is_not_finished() {
    let good = base();
    let mut home = Home::holding("m2-probe", &good);
    let base = home.at();
    home.hook.off();
    let orphan = good.with(|t| t.add("PA/nodes/k3m9q2xa", n("Alone")));
    home.write(&good, &orphan, &[])
        .expect("a write no checker saw");
    home.cut_last_write(base);
    home.hook.real();
    home.hook.take();
    home.restart();
    home.assert_ok("the cut write is dropped", base);
    let calls = home.hook.take();
    assert_eq!(calls.len(), 2, "the probe and the start check");
    assert_eq!(briefs(&calls[0].found), ["PA/nodes/k3m9q2xa orphan"]);
    assert_eq!(calls[1].found, []);
}

#[test]
fn t111_a_tree_no_checker_would_accept() {
    let mut home = Home::new("m2-refused");
    let t = base().with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.immune = true));
    home.write(&Files::default(), &t, &[]).expect("the seed");
    home.hook.real();
    home.restart();
    let status = home.repo().status();
    let Some(UnavailableReason::StartCheckFailed { problems }) = status.reason else {
        panic!("expected startCheckFailed, got {status:?}");
    };
    assert_eq!(
        briefs(&problems),
        ["PA/nodes/aaaaaaa2 reservedField immune"]
    );
}
