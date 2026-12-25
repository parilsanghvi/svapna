//! Hiding a memory whose code has changed, bringing it back, and taking an entry out of the root (T-D3-29, 30).

use svapna_dream::BenchState;
use svapna_memory::{Kind, NodeFile, RefResult, Rel};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};

const IT: &str = "PA/ph000001";

/// MEM-D where `ph000001` has a child and `conflicts` links both ways.
fn linked() -> Mem {
    Mem::d().with(|mem| {
        mem.live("PA/pz000001", convention("a child"), 50_000);
        let links = [opens(["pz000001"]), conflicts(["pc000001"])].concat();
        mem.files.join("PA/nodes/ph000001", links);
        mem.files.join("PA/nodes/pc000002", conflicts(["ph000001"]));
        let old = mem.files.node("PA/bench/ph000003");
        mem.files.gone("PA/bench/ph000003");
        mem.live("PA/ph000003", old, 40_000);
        mem.known("ph000003").bench = None;
        mem.files.join("PA/nodes/pxh00001", opens(["ph000003"]));
    })
}

#[test]
fn t29_stale_and_back() {
    let mem = linked();
    let before = mem.files.node("PA/nodes/ph000001");
    let mut out = mem.night([hide(IT)]).run();
    assert_eq!(out.applied(), ["BenchStale ph000001"]);
    let hidden = out.mem.files.node("PA/bench/ph000001");
    let want = NodeFile {
        links: conflicts(["pc000001"]),
        updated: crate::nodes::stamp(NIGHT),
        ..before.clone()
    };
    assert_eq!(hidden, want);
    assert_eq!(out.mem.opens("PA/pxh00001"), ["pz000001", "ph000003"]);
    let links = out.mem.files.node("PA/nodes/pc000002").links;
    assert!(links.iter().all(|link| link.to.as_str() != "ph000001"));
    let known = out.mem.known("ph000001").clone();
    assert_eq!(known.score, Some(50_000));
    assert_eq!(known.bench.expect("a state").state, BenchState::Stale);

    let back = out.mem.night([unbench(IT)]).run();
    assert_eq!(back.applied(), ["Unbench ph000001"]);
    let node = back.mem.files.node("PA/nodes/ph000001");
    assert_eq!(node.links, conflicts(["pc000001"]));
    assert_eq!(node.code_refs, before.code_refs, "no reference is edited");
    let index = ["pz000001", "ph000003", "ph000001"];
    assert_eq!(back.mem.opens("PA/pxh00001"), index, "its children stay");
    assert_eq!(back.mem.text("PA/root"), mem.text("PA/root"));

    let alone = out.mem.with(|mem| {
        mem.files.bury("PA/nodes/pc000001");
        mem.files.edit("PA/root", |root| {
            root.links.retain(|link| link.to.as_str() != "pc000001");
        });
        mem.files.edit("PA/nodes/pc000002", |node| {
            node.links.retain(|link| link.to.as_str() != "pc000001");
        });
    });
    let back = alone.night([unbench(IT)]).run();
    assert_eq!(back.mem.files.node("PA/nodes/ph000001").links, []);
}

#[test]
fn t29_it_stays_hidden() {
    let hidden = linked().night([hide(IT)]).run().mem;
    let bench = "PA/bench/ph000001";
    for result in [RefResult::CommitMissing, RefResult::PathMissing] {
        let mut night = hidden.night([unbench(IT)]);
        let code = hidden.files.node(bench).code_refs.remove(0);
        let refs = night.refs.as_mut().expect("results");
        refs.insert(project_id("PA"), code, result);
        let out = night.run();
        assert_eq!(out.changed(), NONE);
        assert_eq!(out.waits(), ["Unbench ph000001 codeRefNotFound"]);
        assert_eq!(out.keys(), NONE);
    }
    let full = hidden.with(|mem| {
        let pointer = |mem: &mut Mem, id: &str| {
            mem.live(
                &format!("PA/{id}"),
                of_kind(id, Kind::ProjectPointer),
                50_000,
            );
        };
        let ids = |letter, count| (0..count).map(move |k| nth(letter, k));
        for id in ids('k', 17).chain(ids('m', 20)) {
            pointer(mem, &id);
        }
        let below: Vec<String> = ids('m', 20).collect();
        let next = heading(
            Kind::ProjectPointer,
            true,
            opens(below.iter().map(String::as_str)),
        );
        mem.files.add("PA/nodes/xx000002", next);
        let more: Vec<String> = ids('k', 17).chain(["xx000002".to_owned()]).collect();
        mem.files
            .join("PA/nodes/pxh00001", opens(more.iter().map(String::as_str)));
    });
    let out = full.night([unbench(IT)]).run();
    assert_eq!(out.waits(), ["Unbench ph000001 indexFull"]);
    assert_eq!(out.changed(), NONE);
}

#[test]
fn t29_never_one_of_the_users() {
    let rows: [fn(&mut Mem); 3] = [
        |mem| {
            mem.files.edit("PA/nodes/ph000001", |node| {
                *node = NodeFile {
                    links: node.links.clone(),
                    code_refs: node.code_refs.clone(),
                    scope: node.scope,
                    ..n("mine")
                };
            });
        },
        |mem| {
            mem.files
                .edit("PA/nodes/ph000001", |node| node.protected = true);
        },
        |mem| mem.placed("ph000001"),
    ];
    for change in rows {
        let mem = linked().with(change);
        let out = mem.night([hide(IT)]).run();
        assert_eq!(out.changed(), NONE);
        assert_eq!(out.keys(), NONE);
        assert_eq!(out.told(), ["kept ph000001"]);
    }
}

fn relations(mem: &Mem, at: &str, rel: Rel) -> usize {
    let links = mem.files.node(at).links;
    links.iter().filter(|link| link.rel == rel).count()
}

#[test]
fn t30_out_of_the_root() {
    let mem = Mem::d();
    let out = mem.night([demote("PA/pp000001")]).run();
    let root = ["pc000001", "pxc00001", "pxh00001", "pk000001", "nx000001"];
    assert_eq!(out.mem.opens("PA/root"), root, "a");
    assert_eq!(out.mem.opens("PA/nx000001"), ["pp000001"], "a");
    let at = "PA/nodes/pp000001";
    assert_eq!(out.mem.text(at), mem.text(at), "a");

    let crowded = mem.with(|mem| {
        for k in 0..15 {
            let id = nth('r', k);
            mem.files.add(&format!("PA/nodes/{id}"), n(&id));
            mem.files.join("PA/root", opens([id.as_str()]));
        }
    });
    let out = crowded.night([demote("PA/pp000001")]).run();
    let root = out.mem.opens("PA/root");
    assert_eq!((root.len(), root[19].as_str()), (20, "nx000001"), "b");

    let at = "PA/nodes/pc000008";
    let own = mem.with(|mem| {
        mem.live("PA/pc000008", convention("in the root"), 10_000);
        mem.files.join("PA/root", opens(["pc000008"]));
    });
    let out = own.night([demote("PA/pc000008")]).run();
    let index = ["pc000002", "pe000001", "pc000008"];
    assert_eq!(out.mem.opens("PA/pxc00001"), index, "c");
    assert_eq!(out.mem.text("PA/root"), {
        let was = own.files.with(|t| {
            t.edit("PA/root", |root| {
                root.updated = crate::nodes::stamp(NIGHT);
                root.links.pop();
            });
        });
        String::from_utf8(was.0[&crate::build::full("PA/root")].clone()).expect("utf-8")
    });
    assert_eq!(out.mem.text(at), own.text(at), "c");

    let twice = own.with(|mem| mem.files.join("PA/nodes/pxc00001", opens(["pc000008"])));
    let out = twice.night([demote("PA/pc000008")]).run();
    assert_eq!(out.changed(), ["PA/root"], "d");
    assert_eq!(relations(&out.mem, "PA/nodes/pxc00001", Rel::Open), 3, "d");
}

#[test]
fn t30_no_room_under_its_index() {
    let mem = conventions(19, Some(20)).with(|mem| {
        mem.live("PA/zz000009", convention("in the root"), 1_000);
        mem.files.join("PA/root", opens(["zz000009"]));
    });
    let out = mem.night([demote("PA/zz000009")]).run();
    assert_eq!(out.changed(), NONE, "e");
    assert_eq!(out.waits(), ["Demote zz000009 indexFull"], "e");
    assert_eq!(out.mem.kept(), [], "D7 finds it again");
}

#[test]
fn t30_what_the_user_placed_stays_for_thirty_nights() {
    let mut mem = Mem::d().with(|mem| {
        mem.score("pp000001", 0);
        mem.placed("pp000001");
        for k in 0..15 {
            let id = nth('r', k);
            mem.files.add(&format!("PA/nodes/{id}"), n(&id));
            mem.files.join("PA/root", opens([id.as_str()]));
        }
        mem.benched(NEW, preference("a new one"));
        mem.files.add(
            "PA/nodes/jx000001",
            heading(Kind::UserPreference, false, vec![]),
        );
        mem.files.join("PA/nodes/pxc00001", opens(["jx000001"]));
    });
    let out = mem.night([demote("PA/pp000001"), promote(NEW)]).run();
    assert_eq!(out.told(), ["kept pp000001"], "f");
    assert_eq!(out.mem.opens("PA/jx000001"), ["zz000001"], "g: no swap");
    mem = out.mem;
    for night in 0..30 {
        let ops = [
            demote("PA/pp000001"),
            hide("PA/pp000001"),
            learn("PA/pp000001", [typed(night)]),
        ];
        let out = mem.night(ops).run();
        assert_eq!(out.applied(), ["AddEvidence pp000001"], "g");
        assert_eq!(out.mem.text("PA/root"), mem.text("PA/root"), "g");
        mem = out.mem;
    }

    let under = Mem::d().with(|mem| {
        mem.files.edit("PA/root", |root| {
            root.links.retain(|link| link.to.as_str() != "pp000001");
        });
        mem.files.join("PA/nodes/pc000001", opens(["pp000001"]));
        mem.placed("pp000001");
    });
    let out = under.night([demote("PA/pp000001")]).run();
    assert_eq!(out.changed(), NONE, "h");
}
