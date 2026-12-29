//! What a dream may never do, whoever asks (T-D3-25, 64, 70).

use svapna_dream::Op;
use svapna_memory::{DeleteReason, Kind};

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;

/// One forbidden operation beside one that works; gives what became of it.
#[track_caller]
fn refused(row: &str, mem: &Mem, op: Op) -> Out {
    let key = op.key();
    let out = mem.night([op, hide("PA/ph000001")]).run();
    assert_eq!(out.applied(), ["BenchStale ph000001"], "{row}: the rest");
    assert_eq!(out.keys().len(), 1, "{row}: no line of its own");
    let own = |edit: &svapna_memory::Change| *edit.path().id() == key.1;
    assert!(!out.built.files.iter().any(own), "{row}: a changed file");
    assert_eq!(out.waits(), NONE, "{row}");
    out
}

#[track_caller]
fn kept(row: &str, mem: &Mem, op: Op) {
    let id = op.key().1;
    let out = refused(row, mem, op);
    assert_eq!(out.told(), [format!("kept {id}")], "{row}");
    assert_eq!(out.faults(), NONE, "{row}");
}

#[test]
fn t25_the_users_memories() {
    let mem = Mem::d();
    for op in [fade, hide, demote] {
        kept("pinned", &mem, op("PA/pk000001"));
    }
    for op in [fade, hide] {
        kept("by the user", &mem, op("PA/pc000001"));
        kept("edited", &mem, op("PA/pe000001"));
        let renamed = mem.with(|mem| {
            mem.files.edit("PA/nodes/pxc00001", |node| {
                "House rules".clone_into(&mut node.title);
                node.protected = true;
            });
        });
        kept("a renamed index", &renamed, op("PA/pxc00001"));
        let placed = mem.with(|mem| mem.placed("pc000007"));
        kept("placed", &placed, op("PA/pc000007"));
    }
    let hidden = mem.with(|mem| {
        mem.files.edit("PA/root", |root| {
            root.links.retain(|link| link.to.as_str() != "pk000001");
        });
        mem.files.join("PA/nodes/pxc00001", opens(["pk000001"]));
    });
    refused("pinned, not in the root", &hidden, demote("PA/pk000001"));
}

#[test]
fn t70_no_demote_of_the_users() {
    let mem = Mem::d();
    kept("by the user", &mem, demote("PA/pc000001"));
    let own = mem.with(|mem| {
        mem.files
            .edit("PA/nodes/pp000001", |node| node.protected = true);
    });
    kept("edited", &own, demote("PA/pp000001"));
    refused("edited, under an index", &mem, demote("PA/pe000001"));
    let under = mem.with(|mem| {
        mem.files.add("PA/nodes/pc000009", n("mine"));
        mem.files.join("PA/nodes/pxc00001", opens(["pc000009"]));
    });
    refused("by the user, under an index", &under, demote("PA/pc000009"));
}

#[test]
fn t25_the_callers_own_errors() {
    let mem = Mem::d();
    let rows = [
        (
            "userDeleted",
            delete("PA/pc000003", DeleteReason::UserDeleted),
        ),
        (
            "userRejected",
            delete("PA/pc000003", DeleteReason::UserRejected),
        ),
        ("undone", delete("PA/pc000003", DeleteReason::Undone)),
        ("the root", fade("PA/root")),
        ("the root's place", demote("PA/root")),
        ("the user's root", hide("user/root")),
        ("another scope, deleted", fade("PA/vp000002")),
        ("another scope, hidden", hide("PB/pc000003")),
        ("another scope, evidence", learn("PB/pc000003", [typed(1)])),
        ("another scope, promoted", promote("user/pc000004")),
        (
            "a live one dropped",
            delete("PA/pc000003", DeleteReason::Dropped),
        ),
        (
            "an open link",
            bench(
                "PA/pc000005",
                svapna_memory::NodeFile {
                    links: opens(["pc000001"]),
                    ..convention("new")
                },
            ),
        ),
    ];
    for (row, op) in rows {
        let key = op.key();
        let out = refused(row, &mem, op);
        let faults: Vec<_> = out.built.faults.iter().map(|(key, _)| key).collect();
        assert_eq!(faults, [&key], "{row}");
        assert_eq!(out.told(), NONE, "{row}");
    }
    let out = refused("a tombstone", &mem, promote("PA/pg000001"));
    assert_eq!(out.told(), NONE);
    let out = refused("nowhere", &mem, fade("PA/zz000009"));
    assert_eq!(out.told(), NONE);
}

#[test]
fn t25_evidence_for_an_index() {
    // An index has none (M1 F4), so this is the caller's own error; it never ends the night.
    let out = refused("an index", &Mem::d(), learn("PA/pxc00001", [typed(1)]));
    assert_eq!(out.faults(), ["AddEvidence pxc00001"]);
}

#[test]
fn t25_what_works() {
    let mem = Mem::d().with(|mem| mem.placed("pc000007"));
    let ids = ["pk000001", "pc000001", "pe000001", "pc000007"];
    let ops = ids.map(|id| learn(&format!("PA/{id}"), [typed(1)]));
    let out = mem.night(ops).run();
    assert_eq!(out.applied().len(), 4);
    for id in ids {
        let at = format!("PA/nodes/{id}");
        let evidence = out.mem.files.node(&at).evidence;
        assert_eq!(evidence.last(), Some(&typed(1)), "{id}");
    }
}

const FOUR: &str = "PA/pc000004";

fn drop_it() -> Op {
    delete(FOUR, DeleteReason::Dropped)
}

#[test]
fn t64_a_bench_file_that_is_dropped() {
    let mem = Mem::d().with(|mem| {
        let other = svapna_memory::NodeFile {
            links: conflicts(["pc000004"]),
            ..convention("other")
        };
        mem.benched("PA/pc000009", other);
    });
    let out = mem.night([drop_it()]).run();
    let changed = ["PA/bench/pc000004", "PA/tombstones/pc000004"];
    assert_eq!(out.changed(), changed, "a to c");
    let stone = out.mem.text("PA/tombstones/pc000004");
    assert_eq!(stone, crate::gold::T5, "a to c");
    let items = &out.mem.state.candidates[&scope_of("PA")];
    assert!(!items.contains_key(&crate::nodes::id("pc000004")), "a to c");

    let mut later = out.mem;
    for _ in 0..30 {
        let out = later.night([promote(FOUR), drop_it()]).run();
        assert_eq!((out.changed(), out.keys().len()), (vec![], 0));
        assert_eq!(out.waits(), NONE);
        later = out.mem;
    }

    for change in [
        |node: &mut svapna_memory::NodeFile| node.protected = true,
        |node: &mut svapna_memory::NodeFile| node.pinned = true,
    ] {
        let users = mem.with(|mem| mem.files.edit("PA/bench/pc000004", change));
        let out = users.night([drop_it()]).run();
        assert_eq!((out.changed(), out.keys().len()), (vec![], 0), "d");
        assert_eq!(out.told(), ["kept pc000004"], "d");
    }

    let restored = mem.with(|mem| {
        let node = mem.files.node("PA/bench/pc000004");
        mem.files.gone("PA/bench/pc000004");
        let protected = true;
        let node = svapna_memory::NodeFile { protected, ..node };
        mem.files.add("PA/nodes/pc000004", node);
        mem.files.join("PA/root", opens(["pc000004"]));
        mem.known("pc000004").bench = None;
    });
    for op in [drop_it(), fade(FOUR), hide(FOUR), demote(FOUR)] {
        let out = restored.night([op]).run();
        assert_eq!((out.changed(), out.keys().len()), (vec![], 0), "g");
    }
}

#[test]
fn t64_it_counts_toward_the_fifty() {
    let mut mem = Mem::d();
    let ids: Vec<String> = (0..50).map(|k| nth('q', k)).collect();
    for id in &ids {
        mem.benched(&format!("PA/{id}"), convention(id));
    }
    let ops = ids
        .iter()
        .map(|id| delete(&format!("PA/{id}"), DeleteReason::Dropped));
    let ops: Vec<Op> = ops.chain([hide("PA/ph000001")]).collect();
    let out = mem.night(ops).run();
    assert_eq!(out.applied().len(), 50);
    assert_eq!(out.waits(), ["BenchStale ph000001 tooMany"]);
}

#[test]
fn t25_a_hidden_memory_of_another_kind() {
    let mem = Mem::d();
    let out = mem.night([unbench(FOUR)]).run();
    assert_eq!(out.changed(), NONE, "on probation, not hidden");
    let index = mem.night([demote("PA/pxh00001")]).run();
    assert_eq!(index.changed(), NONE, "an index has no index");
    assert_eq!(mem.files.node("PA/nodes/pxh00001").kind, Kind::Index);
}
