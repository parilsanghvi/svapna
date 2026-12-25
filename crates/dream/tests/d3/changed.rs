//! What the user changed after the decisions were made (T-D3-39, 72, 76).

use svapna_dream::Op;
use svapna_memory::{Kind, NodeFile};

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
