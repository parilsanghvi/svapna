//! Whether this run has written memory already, and what is there when it comes (T-D3-73).

use std::collections::BTreeSet;

use svapna_dream::{Change, Earlier, Event, Op, applied};
use svapna_memory::DeleteReason;

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;
use crate::night_d::night_d;

/// Something the user does to the files.
type User = fn(&mut Files);

/// NIGHT-D again on the memory it left, with the ledger it started from.
fn again(earlier: Earlier) -> Night {
    let mut night = night_d();
    night.mem.files = night.run().mem.files;
    night.refs = Some(all_found(&night.mem.files));
    night.earlier = earlier;
    night
}

fn keys_of(night: &Night) -> BTreeSet<svapna_dream::OpKey> {
    night.list.iter().map(|d| d.op.key()).collect()
}

fn own_keys(night: &Night) -> Vec<String> {
    let own = night.list.iter().flat_map(|d| &d.own);
    let own = own.filter_map(|change| match change {
        Change::Event { key, .. } => Some(key.clone()),
        _ => None,
    });
    let mut keys: Vec<String> = own.collect();
    keys.sort();
    keys
}

fn sorted(out: &Out) -> Vec<String> {
    let mut keys: Vec<String> = out.keys().into_iter().map(str::to_owned).collect();
    keys.sort();
    keys
}

#[test]
fn t73_none_and_it_is_there() {
    let learn_it = || learn("PA/pc000002", [typed(1)]);
    let mem = Mem::d().night([learn_it()]).run().mem;
    let out = mem.night([learn_it()]).run();
    assert_eq!((out.changed(), out.keys()), (vec![], vec![]), "evidence");
    let out = Mem::d().night([demote("PA/pc000007")]).run();
    assert_eq!((out.changed(), out.keys()), (vec![], vec![]), "a place");

    for reason in [DeleteReason::Faded, DeleteReason::UserRejected] {
        let mut night = Mem::d().night([fade("PA/pc000003"), promote("PA/pc000004")]);
        crate::mem::delete(&mut night.mem.files, "PA/nodes/pc000003", &[reason]);
        let out = night.run();
        assert_eq!(out.applied(), ["Promote pc000004"], "{reason:?}");
        assert_eq!(out.waits(), NONE, "{reason:?}");
    }
}

#[test]
fn t73_none_and_wr6_comes_first() {
    let mut night = Mem::d().night([promote("PA/pc000004")]);
    let t = &mut night.mem.files;
    crate::mem::move_file(t, "PA/bench/pc000004", "PA/nodes/pc000004");
    t.join("PA/root", opens(["pc000004"]));
    let out = night.just_build();
    assert_eq!((out.changed(), out.keys()), (vec![], vec![]));
    assert_eq!(out.waits(), ["Promote pc000004 changed"]);
    let next = out.mem.night_of(out.mem.kept()).just_build();
    assert_eq!((next.changed(), next.keys()), (vec![], vec![]));
    assert_eq!(next.waits(), NONE, "the user's doing");
    assert_eq!(next.mem.kept(), []);
}

#[test]
fn t73_made_and_memory_is_never_written_again() {
    let mut night = again(Earlier::None);
    night.earlier = Earlier::Made(keys_of(&night));
    night.events = vec![score("pc000004", -125), strike("pc000002")];
    let out = night.just_build();
    assert_eq!((out.changed(), out.waits()), (vec![], vec![]));
    let mut want = own_keys(&night);
    want.extend([
        format!("score:pc000004:{TONIGHT}"),
        format!("strike:pc000002:{TK1}"),
    ]);
    want.sort();
    assert_eq!(sorted(&out), want, "each once");
    let at = |start: &str| {
        let mut keys = out.keys().into_iter();
        keys.position(|key| key.starts_with(start)).expect("a key")
    };
    assert!(at("scoreSet:pc000004") < at("score:pc000004"));
    let score = out.mem.state.ledger.nodes[&crate::nodes::id("pc000004")].score;
    assert_eq!(score, Some(FIFTY - 125));
}

#[test]
fn t73_made_and_the_user_deleted_it_since() {
    let mut night = again(Earlier::None);
    night.earlier = Earlier::Made(keys_of(&night));
    night.events = vec![score("pc000004", -125)];
    let t = &mut night.mem.files;
    t.bury("PA/nodes/pc000004");
    t.unlink("pc000004");
    let out = night.just_build();
    assert_eq!(out.changed(), NONE);
    assert!(out.has_key("scoreSet:pc000004"));
    assert!(out.has_key("bench:pc000004"));
    assert!(out.has_key("score:pc000004"));
}

#[test]
fn t73_made_and_the_rest_waits() {
    let mut night = night_d();
    let mut keys = keys_of(&night);
    let left = [promote("PA/pc000004").key(), fade("PA/pc000003").key()];
    keys.retain(|key| !left.contains(key));
    night.earlier = Earlier::Made(keys);
    let out = night.just_build();
    assert_eq!(out.changed(), NONE, "never again");
    let waits = ["Delete pc000003 noMemory", "Promote pc000004 noMemory"];
    assert_eq!(out.waits(), waits);
    assert!(!out.has_key("scoreSet:pc000004"));
    let kept = out.mem.kept();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].op.key(), left[0]);
}

#[test]
fn t73_made_and_a_matched_memory_was_rejected_since() {
    let night = Mem::d().night([promote("PA/pc000004")]);
    let mut night = night.matching("PA/pc000004", &["pc000007"]);
    night.mem.files.bury("PA/nodes/pc000007");
    night.mem.files.unlink("pc000007");
    night.earlier = Earlier::Made(BTreeSet::new());
    let out = night.just_build();
    assert_eq!(out.changed(), NONE);
    assert_eq!(out.mem.kept(), [], "what the user rejected can't come back");
    let item = out.mem.item("PA/pc000004").expect("an item");
    assert_eq!(item["state"], "again");
}

/// What this run's own commit did to a matched memory is no change of the user's; what the user did since is.
#[test]
fn t73_made_and_our_own_commit_changed_a_matched_memory() {
    let at = "PA/pc000004";
    let seven = "PA/nodes/pc000007";
    let reject: User = |t| {
        t.bury("PA/nodes/pc000007");
        t.unlink("pc000007");
    };
    let reword: User = |t| {
        t.edit("PA/nodes/pc000007", |node| {
            "Mine.\n".clone_into(&mut node.body);
        });
    };
    let nothing: User = |_| {};
    let evidence = || learn("PA/pc000007", [typed(1)]);
    let rows: [(&str, Op, User, bool); 6] = [
        ("evidence", evidence(), nothing, true),
        ("hidden", hide("PA/pc000007"), nothing, true),
        ("deleted", fade("PA/pc000007"), nothing, true),
        ("evidence, then rejected", evidence(), reject, false),
        (
            "another one's commit, reworded",
            hide("PA/ph000001"),
            reword,
            false,
        ),
        (
            "another one's commit, rejected",
            hide("PA/ph000001"),
            reject,
            false,
        ),
    ];
    for (row, own, user, waits) in rows {
        let first = Mem::d().night([own.clone()]).run();
        let ops = [own.clone(), promote(at)];
        let mut night = Mem::d().night(ops).matching(at, &["pc000007"]);
        assert!(night.mem.files.0.contains_key(&full(seven)));
        night.mem.files = first.mem.files;
        user(&mut night.mem.files);
        night.earlier = Earlier::Made(BTreeSet::from([own.key()]));
        let out = night.just_build();
        assert_eq!(out.changed(), NONE, "{row}");
        if !waits {
            assert_eq!((out.waits(), out.mem.kept()), (vec![], vec![]), "{row}");
            let item = out.mem.item(at).expect("an item");
            assert_eq!(item["state"], "again", "{row}");
            continue;
        }
        assert_eq!(out.waits(), ["Promote pc000004 noMemory"], "{row}");
        let next = out.mem.restart();
        let next = next.night_of(next.kept()).run();
        assert_eq!(next.applied(), ["Promote pc000004"], "{row}: next night");
    }
}

#[test]
fn t73_unclear() {
    let night = again(Earlier::Unclear);
    let out = night.just_build();
    assert_eq!((out.changed(), out.waits()), (vec![], vec![]));
    assert_eq!(sorted(&out), own_keys(&night), "what is there is ours");

    let mut scored = again(Earlier::Unclear);
    scored.mem.score("pc000004", 45_000);
    let out = scored.just_build();
    assert_eq!(out.changed(), NONE);
    assert!(!out.has_key("scoreSet:pc000004"), "a score of its own");
    assert!(!out.has_key("bench:pc000004"));
    assert!(out.has_key("scoreSet:vb000002"), "the other one");
    let is_set = |change: &&Change| {
        let Change::Event { event, .. } = change else {
            return false;
        };
        matches!(event, Event::ScoreSet { .. })
    };
    assert_eq!(out.built.changes.iter().filter(is_set).count(), 1);
}

#[test]
fn t73_unclear_and_another_tombstone() {
    for reason in [
        DeleteReason::UserRejected,
        DeleteReason::UserDeleted,
        DeleteReason::Stale,
    ] {
        let dropped = delete("PA/pc000004", DeleteReason::Dropped);
        for (op, at) in [
            (fade("PA/pc000003"), "PA/nodes/pc000003"),
            (dropped, "PA/bench/pc000004"),
        ] {
            let mut night = Mem::d().night([op]);
            crate::mem::delete(&mut night.mem.files, at, &[reason]);
            night.earlier = Earlier::Unclear;
            let out = night.just_build();
            assert_eq!((out.changed(), out.keys()), (vec![], vec![]), "{reason:?}");
            assert_eq!(out.waits(), NONE, "{reason:?}");
        }
    }
}

#[test]
fn t73_what_a_commit_applied() {
    let night = night_d();
    let out = night.run();
    let found = |after: &Mem| {
        let (before, after) = (night.mem.files.view(), after.files.view());
        applied(&night.decisions(), &before, &after).expect("trees")
    };
    assert_eq!(found(&out.mem), keys_of(&night));
    assert_eq!(found(&night.mem), BTreeSet::new());
    let half = night
        .mem
        .night([fade("PA/pc000003"), promote("PA/pc000004")]);
    assert_eq!(found(&half.run().mem), keys_of(&half));
    let same = out.mem.files.view();
    let none = applied(&night.decisions(), &same, &same).expect("trees");
    assert_eq!(none, BTreeSet::new(), "it was there before");
}

#[test]
fn t73_a_line_about_a_memory_that_is_nowhere() {
    let mut night = Mem::d().night([]);
    night.events = vec![
        score("zz000009", -125),
        strike("zz000009"),
        score("pc000002", -125),
        strike("pc000002"),
    ];
    let out = night.run();
    assert!(!out.keys().iter().any(|key| key.contains("zz000009")));
    assert_eq!(out.keys().len(), 2);
}
