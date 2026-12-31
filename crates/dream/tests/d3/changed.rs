//! What the user changed after the decisions were made (T-D3-39, 72, 76, 86).

use svapna_dream::{Change, Decision, Earlier, Op};
use svapna_memory::{DeleteReason, Kind, NodeFile};

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;

type User = fn(&mut Files, &str);

/// D7's lines about the memory, which count whatever happens to the operation.
fn with_events(mut night: Night, id: &str) -> Night {
    night.events = vec![score(id, -125), strike(id)];
    night.mem.known(id).score.get_or_insert(40_000);
    night
}

const CHANGES: [(&str, bool, User); 7] = [
    ("links", true, |t, at| t.join(at, conflicts(["vp000002"]))),
    ("links and `updated`", true, |t, at| {
        t.join(at, conflicts(["vp000002"]));
        t.edit(at, |node| {
            node.updated = crate::nodes::stamp("2026-12-22T21:00:00Z");
        });
    }),
    ("a pin", false, |t, at| {
        t.edit(at, |node| node.pinned = true);
    }),
    ("protected", false, |t, at| {
        t.edit(at, |node| node.protected = true);
    }),
    ("evidence", false, |t, at| {
        t.edit(at, |node| node.evidence.push(typed(77)));
    }),
    ("a body", false, |t, at| {
        t.edit(at, |node| "Mine.\n".clone_into(&mut node.body));
    }),
    ("a body and protected", false, |t, at| {
        t.edit(at, |node| {
            "Mine.\n".clone_into(&mut node.body);
            node.protected = true;
        });
    }),
];

#[test]
fn t39_its_own_file() {
    let ops = [
        (fade("PA/pc000003"), "PA/nodes/pc000003"),
        (hide("PA/pc000007"), "PA/nodes/pc000007"),
        (demote("PA/pp000001"), "PA/nodes/pp000001"),
        (learn("PA/pc000002", [typed(1)]), "PA/nodes/pc000002"),
        (promote("PA/pc000004"), "PA/bench/pc000004"),
        (learn("PA/pc000004", [typed(1)]), "PA/bench/pc000004"),
        (unbench("PA/ph000003"), "PA/bench/ph000003"),
    ];
    let mem = Mem::d();
    for (op, at) in ops {
        for (row, runs, user) in CHANGES {
            let row = format!("{} {row}", said_of(&op.key()));
            let id = op.key().1;
            let mut night = with_events(mem.night([op.clone()]), id.as_str());
            user(&mut night.mem.files, at);
            let out = night.run();
            for start in [format!("score:{id}:"), format!("strike:{id}:")] {
                assert!(out.has_key(&start), "{row}: {start}");
            }
            if runs {
                assert_eq!(out.applied(), [said_of(&op.key())], "{row}");
                continue;
            }
            assert_eq!(out.changed(), NONE, "{row}");
            assert_eq!(out.keys().len(), 2, "{row}: D7's alone");
            let back = matches!(op, Op::AddEvidence { .. }) && row.contains("a body");
            assert_eq!(out.waits().len(), usize::from(!back), "{row}");
        }
    }
}

#[test]
fn t39_links_and_a_place() {
    for op in [demote("PA/pp000001"), hide("PA/pp000001")] {
        let mut night = Mem::d().night([op]);
        night.mem.placed("pp000001");
        night
            .mem
            .files
            .edit("PA/root", |root| root.links.rotate_left(2));
        let out = night.run();
        assert_eq!((out.changed(), out.keys()), (vec![], vec![]));
        assert_eq!(out.told(), ["kept pp000001"]);
    }
}

/// What the user does to `pc000007`, which the decisions were matched against.
const MATCHED: [(&str, bool, User); 5] = [
    ("links", true, |t, at| t.join(at, conflicts(["pc000001"]))),
    ("body", false, |t, at| {
        t.edit(at, |node| "Mine.\n".clone_into(&mut node.body));
    }),
    ("a pin", false, |t, at| {
        t.edit(at, |node| node.pinned = true);
    }),
    ("a tombstone", false, |t, at| {
        t.bury(at);
        t.unlink("pc000007");
    }),
    ("moved to the bench", false, |t, at| {
        crate::mem::move_file(t, at, "PA/bench/pc000007");
        t.unlink("pc000007");
    }),
];

const SEVEN: &str = "PA/nodes/pc000007";

fn matched_ops() -> [(Op, &'static str); 4] {
    [
        (promote("PA/pc000004"), "PA/pc000004"),
        (learn("PA/pc000002", [typed(1)]), "PA/pc000002"),
        (learn("PA/pc000004", [typed(1)]), "PA/pc000004"),
        (bench("PA/pc000005", convention("new")), "PA/pc000005"),
    ]
}

/// The operation doesn't run, and its item is back without its verdict.
fn is_back(row: &str, night: &Night, at: &str) {
    let out = night.run();
    let id = crate::nodes::id(at.split_once('/').expect("an id").1);
    let own = |edit: &svapna_memory::Change| *edit.path().id() == id;
    assert!(!out.built.files.iter().any(own), "{row}");
    assert_eq!((out.waits(), out.applied()), (vec![], vec![]), "{row}");
    let item = out.mem.item(at).expect("an item");
    assert_eq!(item["state"], "again", "{row}");
    assert!(!item.contains_key("waiting"), "{row}");
    assert_eq!(out.mem.kept(), [], "{row}: nothing to apply from store");
}

#[test]
fn t39_a_matched_memory() {
    for (op, at) in matched_ops() {
        for (row, runs, user) in MATCHED {
            let row = format!("{} {row}", said_of(&op.key()));
            let all = ["pc000006", "pc000007", "vp000001"];
            let mut night = Mem::d().night([op.clone()]).matching(at, &all);
            user(&mut night.mem.files, SEVEN);
            if runs {
                assert_eq!(night.run().applied().len(), 1, "{row}");
            } else {
                is_back(&row, &night, at);
            }
        }
        let mut night = Mem::d().night([op.clone()]).matching(at, &["pg000001"]);
        night.mem.files.gone("PA/tombstones/pg000001");
        night.mem.files.add("PA/nodes/pg000001", n("restored"));
        night.mem.files.join("PA/root", opens(["pg000001"]));
        is_back("restored", &night, at);
        let mut night = Mem::d().night([op]).matching(at, &["vp000001"]);
        night.mem.files.edit("user/nodes/vp000001", |node| {
            "Mine".clone_into(&mut node.summary);
        });
        is_back("one of the user scope", &night, at);
    }
}

/// What waits is stored with the hashes of the tree this night leaves, so the night's own work isn't a change.
#[test]
fn t39_what_the_night_itself_changed() {
    let at = "PA/pc000004";
    let others = ["PA/pc000007", at].map(|at| learn(at, [typed(1)]));
    for own in others.into_iter().chain([hide("PA/pc000007")]) {
        let ops = [promote(at), own];
        let mut night = Mem::d().night(ops).matching(at, &["pc000007"]);
        let key = promote(at).key();
        night.refused.insert(key, "secret".to_owned());
        let out = night.run();
        assert_eq!((out.applied().len(), out.waits().len()), (1, 1));
        let mem = out.mem.restart();
        let next = mem.night_of(mem.kept()).run();
        assert_eq!(next.applied(), ["Promote pc000004"]);
    }
}

#[test]
fn t72_both_changed() {
    let ops = [
        (promote("PA/pc000004"), "PA/pc000004", "PA/bench/pc000004"),
        (
            learn("PA/pc000002", [typed(1)]),
            "PA/pc000002",
            "PA/nodes/pc000002",
        ),
        (
            learn("PA/pc000004", [typed(1)]),
            "PA/pc000004",
            "PA/bench/pc000004",
        ),
    ];
    for (op, at, file) in ops {
        for (row, _, user) in CHANGES {
            let mut night = Mem::d().night([op.clone()]).matching(at, &["pc000007"]);
            user(&mut night.mem.files, file);
            night.mem.files.edit(SEVEN, |node| node.pinned = true);
            is_back(row, &night, at);
        }
    }
}

#[test]
fn t76_an_id_that_left_earlier_tonight() {
    let drop_it = delete("PA/pc000004", svapna_memory::DeleteReason::Dropped);
    let more = [typed(1)];
    let rows = [
        (drop_it.clone(), promote("PA/pc000004")),
        (drop_it, learn("PA/pc000004", more.clone())),
        (fade("PA/pc000003"), learn("PA/pc000003", more.clone())),
        (fade("PA/pc000003"), hide("PA/pc000003")),
        (fade("PA/pp000001"), demote("PA/pp000001")),
    ];
    for (first, second) in rows {
        let (first_key, second_key) = (said_of(&first.key()), said_of(&second.key()));
        for ops in [[first.clone(), second.clone()], [second.clone(), first]] {
            let out = Mem::d().night(ops).run();
            assert_eq!(out.applied(), [first_key.as_str()], "{second_key}");
            assert_eq!(out.waits(), NONE, "{second_key}");
            assert_eq!(out.told(), NONE, "{second_key}");
            assert_eq!(out.mem.kept(), [], "{second_key}");
            assert!(!out.has_key("source"), "{second_key}");
        }
    }
    // A deletion that waits takes nothing away: the root is full, and the child needs an index.
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.root("PA", ["d0000000", "r0000000"]);
    let child = |title| of_kind(title, Kind::AiFailure);
    let node = NodeFile {
        links: opens(["f0000001", "f0000002"]),
        ..convention("d")
    };
    mem.live("PA/d0000000", node, 1_000);
    mem.live("PA/f0000001", child("one"), 1_000);
    mem.live("PA/f0000002", convention("two"), 1_000);
    mem.files.add("PA/nodes/r0000000", n("u"));
    for k in 1..19 {
        let id = nth('r', k);
        mem.files.add(&format!("PA/nodes/{id}"), n(&id));
        mem.files.join("PA/root", opens([id.as_str()]));
    }
    let ops = [fade("PA/d0000000"), learn("PA/d0000000", more)];
    let out = mem.night(ops).run();
    assert_eq!(out.waits(), ["Delete d0000000 rootFull"]);
    assert_eq!(out.applied(), ["AddEvidence d0000000"]);
}

// T-D3-86: tonight's words for a memory that leaves the bench in the same build

const FOUR: &str = "PA/pc000004";
const AGAIN: &str = "ag000001";

fn drops() -> Op {
    delete(FOUR, DeleteReason::Dropped)
}

fn claim() -> Change {
    put(&scope_of("PA"), AGAIN, item(AGAIN, "open"))
}

/// Evidence for `pc000004` as tonight gives it, with the claim that takes its place when the memory is gone.
fn said_tonight(mem: &Mem, tie: Option<Change>) -> Decision {
    let mut decision = mem.decide(learn(FOUR, [typed(1)]));
    decision.back = vec![claim()];
    decision.ties.again = Some(tie.into_iter().collect());
    decision
}

/// A change that goes with the claim, as that of an instruction does.
fn tie() -> Change {
    put(&scope_of("PA"), "tk000001", item("tk000001", "open"))
}

#[track_caller]
fn is_said_again(row: &str, out: &Out, want: bool) {
    for at in ["PA/ag000001", "PA/tk000001"] {
        assert_eq!(out.mem.item(at).is_some(), want, "{row}: {at}");
    }
    assert!(!out.has_key("source"), "{row}: no source for what is gone");
    assert_eq!(out.waits(), NONE, "{row}");
    assert_eq!(out.mem.kept(), [], "{row}");
}

#[test]
fn t86_a_dropped_tonight() {
    let mem = Mem::d();
    let words = said_tonight(&mem, Some(tie()));
    for list in [
        vec![mem.decide(drops()), words.clone()],
        vec![words.clone(), mem.decide(drops())],
    ] {
        let out = mem.night_of(list).run();
        assert_eq!(out.applied(), ["Delete pc000004"]);
        is_said_again("a", &out, true);
        assert_eq!(out.mem.item(FOUR), None, "its record goes");
    }
    // Words of an earlier night were its evidence already.
    let mut old = words;
    old.ties.again = None;
    let out = mem.night_of(vec![mem.decide(drops()), old]).run();
    is_said_again("an earlier night", &out, false);
}

/// Words of two projects are one piece of evidence for the memory, but each has its claim and its instruction.
#[test]
fn t86_a_of_two_projects() {
    let mem = Mem::d();
    let mut other = mem.decide(learn(FOUR, [typed(2)]));
    let own = |id| put(&scope_of("PB"), id, item(id, "open"));
    other.back = vec![own("ag000002")];
    other.ties.again = Some(vec![own("tk000002")]);
    let words = said_tonight(&mem, Some(tie()));
    let out = mem.night_of(vec![mem.decide(drops()), words, other]).run();
    is_said_again("PA", &out, true);
    for at in ["PB/ag000002", "PB/tk000002"] {
        assert!(out.mem.item(at).is_some(), "{at}");
    }
}

#[test]
fn t86_b_to_e_how_it_went() {
    let bench = "PA/bench/pc000004";
    let mem = Mem::d();
    let words = said_tonight(&mem, Some(tie()));
    let mut night = mem.night_of(vec![words.clone()]);
    night.mem.files.gone(bench);
    is_said_again("b", &night.just_build(), true);
    for why in [
        DeleteReason::UserRejected,
        DeleteReason::Undone,
        DeleteReason::UserDeleted,
        DeleteReason::Faded,
    ] {
        let mut night = mem.night_of(vec![words.clone()]);
        crate::mem::delete(&mut night.mem.files, bench, &[why]);
        is_said_again(&format!("{why:?}"), &night.just_build(), false);
    }
}

#[test]
fn t86_f_the_drop_waits() {
    let mem = Mem::d();
    let mut dropped = mem.decide(drops());
    dropped.keep = mem.decide(promote(FOUR)).keep;
    let mut night = mem.night_of(vec![dropped, said_tonight(&mem, Some(tie()))]);
    night.refused.insert(drops().key(), "secret".to_owned());
    let out = night.run();
    assert_eq!(out.changed(), NONE, "no evidence for what is to go");
    assert_eq!(out.waits(), ["Delete pc000004 secret"]);
    for at in ["PA/ag000001", "PA/tk000001"] {
        assert!(out.mem.item(at).is_some(), "a claim at once: {at}");
    }
    assert!(!out.has_key("source"));
    let kept = out.mem.kept();
    assert_eq!(kept.len(), 1, "the words don't wait beside their claim");
    let next = out.mem.restart().night_of(kept).run();
    assert_eq!(next.applied(), ["Delete pc000004"]);
    assert!(next.mem.item("PA/ag000001").is_some());

    // The user's yes stops the drop, so there is nothing to wait for and the words are evidence.
    let mut dropped = mem.decide(drops());
    dropped.ties.for_want_of_yes = true;
    let mut night = mem.night_of(vec![dropped, said_tonight(&mem, Some(tie()))]);
    night.mem.known("pc000004").accepted = true;
    let out = night.run();
    assert_eq!(out.applied(), ["AddEvidence pc000004"]);
    assert_eq!(out.mem.item("PA/ag000001"), None);
}

/// The run finds its own commit after a cut, and that commit dropped the memory.
#[test]
fn t86_h_i_found_again() {
    let mem = Mem::d();
    let list = vec![mem.decide(drops()), said_tonight(&mem, Some(tie()))];
    let done = mem.night_of(list.clone()).run();
    let mut night = mem.night_of(list.clone());
    night.mem.files = done.mem.files.clone();
    night.earlier = Earlier::Made([drops().key()].into());
    let out = night.just_build();
    assert_eq!(out.changed(), NONE, "memory isn't written again");
    is_said_again("h", &out, true);
    assert_eq!(out.mem.item(FOUR), None);

    // A commit that didn't touch it.
    let mut night = mem.night_of(vec![list[1].clone()]);
    night.earlier = Earlier::Made(std::collections::BTreeSet::new());
    let out = night.just_build();
    assert_eq!(out.waits(), ["AddEvidence pc000004 noMemory"], "i");
    assert_eq!(out.mem.item("PA/ag000001"), None, "i");

    // Dropped by hand since, or by another run: this one's commit doesn't say so.
    let mut night = mem.night_of(vec![list[1].clone()]);
    crate::mem::delete(
        &mut night.mem.files,
        "PA/bench/pc000004",
        &[DeleteReason::UserRejected],
    );
    night.earlier = Earlier::Made([drops().key()].into());
    assert_eq!(night.just_build().mem.item("PA/ag000001"), None);
}
