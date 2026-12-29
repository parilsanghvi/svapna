//! What the user kept, and tombstones of format 2 (T-D3-14, 62).

use svapna_memory::{Action, DeleteReason, Kind, Rel, Source, Tombstone};

use crate::build::*;
use crate::mem::*;

const FADED: &[DeleteReason] = &[DeleteReason::Faded];
const DREAM: Option<Action> = Some(Action::Dream);

/// Fails unless a dream may not make this change, and anyone else may.
#[track_caller]
fn assert_kept(what: &str, base: &Files, next: &Files, at: &str) {
    let want = [format!("{at} dreamTouchedKept")];
    assert_eq!(on(base, next, DREAM), want, "{what}");
    assert_only_a_dream(what, base, next);
}

/// Moves a memory of PA's root under the project's index.
fn out_of_the_root(t: &mut Files, id: &str) {
    t.edit("PA/root", |root| root.links.retain(|l| l.to.as_str() != id));
    let index = "PA/nodes/pxc00001";
    if !t.node(index).links.iter().any(|l| l.to.as_str() == id) {
        t.join(index, opens([id]));
    }
}

#[test]
fn t62_a_pinned_memory() {
    let at = "PA/nodes/pk000001";
    let base = mem_d();
    assert_kept("a, deleted", base, &base.with(|t| delete(t, at, FADED)), at);
    assert_kept("a, benched", base, &base.with(|t| bench(t, at)), at);
    let under = base.with(|t| out_of_the_root(t, "pk000001"));
    assert_kept("a, unlinked", base, &under, at);

    let away = under.with(|t| t.edit(at, |node| node.pinned = false));
    let want = [
        format!("{at} dreamChangedText"),
        format!("{at} dreamTouchedKept"),
    ];
    assert_eq!(on(base, &away, DREAM), want, "h, unpinned and unlinked");
    assert_only_a_dream("h", base, &away);
    let gone = base.with(|t| {
        t.edit(at, |node| node.pinned = false);
        delete(t, at, FADED);
    });
    assert_kept("h, unpinned and deleted", base, &gone, at);
}

#[test]
fn t62_a_pinned_memory_the_root_does_not_open() {
    let base = mem_d().with(|t| t.edit("PA/nodes/pc000007", |node| node.pinned = true));
    let next = base.with(|t| {
        t.unlink("pc000007");
        t.join("PA/nodes/pxc00001", opens(["pc000007"]));
    });
    assert_eq!(on(&base, &next, DREAM), NONE, "b");

    let base = mem_d().with(|t| {
        t.edit("user/nodes/vp000001", |node| node.pinned = true);
        t.join("PA/root", opens(["vp000001"]));
    });
    let next = base.with(|t| {
        t.edit("PA/root", |root| {
            root.links.retain(|link| link.to.as_str() != "vp000001");
        });
    });
    assert!(base != next);
    assert_eq!(on(&base, &next, DREAM), NONE, "c");
}

#[test]
fn t62_a_pinned_memory_on_the_bench() {
    let at = "PA/bench/pc000004";
    let base = mem_d().with(|t| t.edit(at, |node| node.pinned = true));
    let next = base.with(|t| delete(t, at, FADED));
    assert_eq!(on(&base, &next, DREAM), NONE, "n");
}

#[test]
fn t62_what_the_user_wrote_or_changed() {
    let base = mem_d().with(|t| {
        t.edit("PA/bench/pc000004", |node| node.protected = true);
        t.add("PA/bench/pc000009", n("pc9"));
    });
    for at in ["PA/nodes/pc000001", "PA/nodes/pe000001"] {
        assert_kept("d", &base, &base.with(|t| delete(t, at, FADED)), at);
        assert_kept("f", &base, &base.with(|t| bench(t, at)), at);
    }
    for at in ["PA/bench/pc000004", "PA/bench/pc000009"] {
        assert_kept("e", &base, &base.with(|t| delete(t, at, FADED)), at);
    }
    let next = base.with(|t| promote(t, "pc000004"));
    assert_eq!(on(&base, &next, DREAM), NONE, "i, protected");
    let next = base.with(|t| promote(t, "pc000009"));
    assert_kept("i, the user's", &base, &next, "PA/bench/pc000009");
}

#[test]
fn t62_what_the_user_put_in_the_root() {
    let base = mem_d().with(|t| t.join("PA/root", opens(["pe000001"])));
    for id in ["pc000001", "pe000001"] {
        let next = base.with(|t| out_of_the_root(t, id));
        assert_kept("k", &base, &next, &format!("PA/nodes/{id}"));
    }
    let next = base.with(|t| out_of_the_root(t, "pp000001"));
    assert_eq!(on(&base, &next, DREAM), NONE, "g, a dream's own");
}

#[test]
fn t62_what_the_user_put_under_a_memory() {
    let holders = ["PA/nodes/pc000001", "PA/nodes/pe000001"];
    let base = mem_d().with(|t| {
        t.unlink("pc000007");
        for at in holders {
            t.join(at, opens(["pc000003", "pc000007", "vp000001"]));
        }
        t.join("PA/nodes/pc000002", opens(["pc000007"]));
    });
    for at in holders {
        for to in ["pc000007", "vp000001"] {
            let next = base.with(|t| {
                t.edit(at, |node| node.links.retain(|l| l.to.as_str() != to));
            });
            assert_kept("l", &base, &next, at);
        }
        let next = base.with(|t| t.join(at, opens(["pp000001"])));
        assert_eq!(on(&base, &next, DREAM), NONE, "m, one more child");
        let next = base.with(|t| t.edit(at, |node| node.links.reverse()));
        assert_eq!(on(&base, &next, DREAM), NONE, "m, another order");
    }
    for (what, next) in [
        (
            "deleted",
            base.with(|t| delete(t, "PA/nodes/pc000003", FADED)),
        ),
        ("benched", base.with(|t| bench(t, "PA/nodes/pc000003"))),
    ] {
        for at in holders {
            let open = next.node(at).links;
            let open = open.iter().filter(|link| link.rel == Rel::Open);
            assert_eq!(open.count(), 2, "{at}");
        }
        assert_eq!(on(&base, &next, DREAM), NONE, "m, a child {what}");
    }
    let next = base.with(|t| {
        t.edit("PA/nodes/pc000002", |node| {
            node.links.retain(|link| link.to.as_str() != "pc000007");
        });
    });
    assert_eq!(on(&base, &next, DREAM), NONE, "m, a dream's own");
}

#[test]
fn t62_what_a_dream_may_take_out() {
    let at = "PA/nodes/pc000003";
    let deleted = mem_d().with(|t| delete(t, at, FADED));
    assert_eq!(night(&deleted), NONE, "g, deleted");
    let benched = mem_d().with(|t| bench(t, at));
    assert_eq!(night(&benched), NONE, "g, benched");
    let next = mem_d().with(|t| out_of_the_root(t, "pp000001"));
    assert_eq!(night(&next), NONE, "g, unlinked from the root");
}

const REASONS: [DeleteReason; 6] = [
    DeleteReason::UserDeleted,
    DeleteReason::UserRejected,
    DeleteReason::Faded,
    DeleteReason::Stale,
    DeleteReason::Dropped,
    DeleteReason::Undone,
];

/// Everyone who may write a tombstone for this reason.
fn who(reason: DeleteReason) -> Vec<Option<Action>> {
    let mut who = vec![None, Some(Action::Delete)];
    if [
        DeleteReason::Faded,
        DeleteReason::Stale,
        DeleteReason::Dropped,
    ]
    .contains(&reason)
    {
        who.push(DREAM);
    }
    who
}

const DELETED: [(&str, &str); 2] = [
    ("PA/nodes/pc000003", "PA/tombstones/pc000003"),
    ("PA/bench/pc000004", "PA/tombstones/pc000004"),
];

#[test]
fn t14_a_tombstone_for_each_reason() {
    for (at, _) in DELETED {
        for reason in REASONS {
            let next = mem_d().with(|t| delete(t, at, &[reason]));
            for action in who(reason) {
                let got = on(mem_d(), &next, action);
                assert_eq!(got, NONE, "a, {at}: {reason:?} by {action:?}");
            }
        }
    }
}

#[test]
fn t14_a_tombstone_that_says_something_else() {
    let user = [None, Some(Action::Delete)];
    for (at, tomb) in DELETED {
        let node = mem_d().node(at);
        let made = |reason| Tombstone::because(&node, deleted(), vec![reason]);
        for (what, told) in [
            ("b", ("NODE-TEXT other".to_owned(), Kind::ProjectConvention)),
            ("c", (node.summary.clone(), Kind::Behavior)),
        ] {
            let wrong = Tombstone {
                told: Some(told),
                ..made(DeleteReason::UserRejected)
            };
            let next = mem_d().with(|t| {
                delete(t, at, FADED);
                t.tomb(tomb, wrong);
            });
            for action in user {
                let want = [format!("{tomb} tombstoneMismatch")];
                assert_eq!(on(mem_d(), &next, action), want, "{what}, {at}");
            }
        }
        let base = mem_d().with(|t| delete(t, at, FADED));
        let next = base.with(|t| t.tomb(tomb, made(DeleteReason::UserDeleted)));
        for action in user.into_iter().chain([DREAM]) {
            let want = [format!("{tomb} tombstoneChanged")];
            assert_eq!(on(&base, &next, action), want, "d, {at}: {action:?}");
        }
    }
}

#[test]
fn t14_t15_a_tombstone_that_goes() {
    let tomb = "PA/tombstones/pg000001";
    let back = dreamt("No tabs", Kind::ProjectConvention, Source::UserTyped);
    let live = mem_d().with(|t| {
        t.gone(tomb);
        t.add("PA/nodes/pg000001", back.clone());
        t.join("PA/nodes/pxc00001", opens(["pg000001"]));
    });
    let benched = mem_d().with(|t| {
        t.gone(tomb);
        t.add("PA/bench/pg000001", back);
    });
    let gone = mem_d().with(|t| t.gone(tomb));
    let changed = [format!("{tomb} tombstoneChanged")];
    let vanished = [format!("{tomb} idVanished")];
    for action in [None, Some(Action::Restore)] {
        assert_eq!(on(mem_d(), &live, action), NONE, "e: {action:?}");
    }
    assert_eq!(night(&live), changed, "e, a dream");
    for action in [None, Some(Action::Restore), DREAM] {
        assert_eq!(on(mem_d(), &benched, action), changed, "f: {action:?}");
        assert_eq!(on(mem_d(), &gone, action), vanished, "{action:?}");
    }
}
