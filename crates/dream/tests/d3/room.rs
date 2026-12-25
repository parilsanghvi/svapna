//! When there is no room: bytes, links and memories (T-D3-18, 23, 69, 83).

use svapna_memory::{Kind, NodeFile};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};
use crate::oracle;

const WAITS: &str = "Promote zz000001 openOutputTooLarge";

fn size(files: &Files, project: Option<&str>, at: &str) -> usize {
    oracle::open(files, project, &files.node(at)).len()
}

/// The entry line of the next index of conventions, made tonight.
fn next_line() -> usize {
    let next = NodeFile {
        id: crate::nodes::id("nx000001"),
        ..heading(Kind::ProjectConvention, true, vec![])
    };
    oracle::entry(&next).len()
}

/// An index with 18 long conventions whose open output has `size` bytes, and [`NEW`] with this title.
fn padded(title: &str, size_wanted: usize) -> Mem {
    let mut mem = conventions(18, None);
    mem.benched(NEW, convention(title));
    let at = inside(INDEX, "nodes");
    for k in 0..18 {
        let left = size_wanted - size(&mem.files, Some("PA"), &at);
        let child = format!("PA/nodes/{}", nth('k', k));
        longer(&mut mem.files, &child, left.min(LONGER));
    }
    assert_eq!(size(&mem.files, Some("PA"), &at), size_wanted);
    mem
}

#[test]
fn t18_full_by_bytes() {
    assert_eq!(next_line(), 115, "the case's own count");
    for title in ["The new one", "a <b> & <c>"] {
        let node = NodeFile {
            id: crate::nodes::id("zz000001"),
            ..convention(title)
        };
        let line = oracle::entry(&node).len();
        let most = 6_000 - line - next_line();
        let out = padded(title, most).night([promote(NEW)]).run();
        assert_eq!(out.mem.opens(INDEX).len(), 19, "{title}: it fits");
        assert!(!out.mem.has("PA/nx000001", "nodes"));

        let out = padded(title, most + 1).night([promote(NEW)]).run();
        assert_eq!(out.mem.opens(INDEX)[18], "nx000001", "{title}");
        assert_eq!(out.mem.opens("PA/nx000001"), ["zz000001"], "{title}");
        let at = inside(INDEX, "nodes");
        assert!(size(&out.mem.files, Some("PA"), &at) <= 6_000);
    }
    let last = padded("The new one", 6_000 - next_line());
    let out = last.night([promote(NEW)]).run();
    assert_eq!(out.applied(), ["Promote zz000001"], "the next one fits");
    let full = padded("The new one", 6_000 - next_line() + 1);
    let out = full.night([promote(NEW)]).run();
    assert_eq!(out.changed(), NONE);
    assert_eq!(out.waits(), ["Promote zz000001 indexFull"]);
}

/// PA whose root has 20 entries of the user's; `long` makes it full by bytes with fewer.
fn full_root(long: bool) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.root("PA", []);
    let count = if long { 15 } else { 20 };
    for k in 0..count {
        let id = nth('r', k);
        let at = format!("PA/nodes/{id}");
        mem.files.add(&at, n(&id));
        if long {
            longer(&mut mem.files, &at, 180);
        }
        mem.files.join("PA/root", opens([id.as_str()]));
    }
    mem
}

/// Checks that a promotion of [`NEW`] waits for this reason, while `more` of the night is applied.
fn waits_for(row: &str, mem: &Mem, why: &str) -> Out {
    let mut mem = mem.clone();
    if mem.files.0.contains_key(&full("user/nodes/vx000001")) {
        mem.known("vx000001").score = Some(50_000);
    }
    let bench = mem.text(&inside(NEW, "bench"));
    let fresh = bench_new(&mem);
    let out = mem.night([promote(NEW), fresh]).run();
    assert_eq!(out.mem.text(&inside(NEW, "bench")), bench, "{row}");
    assert_eq!(out.waits(), [format!("Promote zz000001 {why}")], "{row}");
    assert_eq!(out.told(), [format!("waits zz000001 {why}")], "{row}");
    assert_eq!(out.applied(), ["Bench yy000001"], "{row}: the rest");
    assert!(!out.has_key("scoreSet:zz000001"), "{row}");
    out
}

fn bench_new(_: &Mem) -> svapna_dream::Op {
    bench("PA/yy000001", convention("Another one"))
}

#[test]
fn t23_no_room_at_all() {
    let long = full_root(true);
    let entries = long.files.node("PA/root").links;
    let entries: Vec<String> = entries.iter().map(|link| link.to.to_string()).collect();
    let bytes = oracle::entries(&long.files, Some("PA"), &entries).len();
    assert!(bytes <= 3_600 && bytes > 3_600 - 110, "{bytes}");
    waits_for("a", &with_new(full_root(false)), "rootFull");
    waits_for("b", &with_new(long), "rootFull");
    waits_for("c", &with_new(conventions(19, Some(20))), "indexFull");

    let grown = |scope: &str, count| {
        let mut mem = Mem::default();
        mem.files.root("user", []);
        mem.files.grow(scope, 'g', count);
        mem
    };
    waits_for("d", &with_new(grown("PA", 500)), "scopeFull");
    waits_for("f", &with_new(grown("PA", 499)), "scopeFull");
    let mut user = grown("user", 200);
    user.benched("user/zz000001", preference("The new one"));
    let out = user.night([promote("user/zz000001")]).run();
    assert_eq!(out.waits(), ["Promote zz000001 scopeFull"], "e");
    assert_eq!(out.changed(), NONE, "e");
}

/// A project with this many live memories, one of them an index that has room.
fn many_with_an_index(count: usize) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.grow("PA", 'g', count - 1);
    let last = nth('g', 19);
    mem.files.edit("PA/root", |root| {
        root.links.retain(|link| link.to.as_str() != last);
    });
    let below = format!("PA/nodes/{}", nth('g', 24));
    mem.files.join(&below, opens([last.as_str()]));
    let index = heading(Kind::ProjectConvention, false, vec![]);
    mem.files.add(&inside(INDEX, "nodes"), index);
    mem.files.join("PA/root", opens(["xx000001"]));
    mem
}

#[test]
fn t23_the_last_memory_of_a_scope() {
    let mut hidden = with_new(many_with_an_index(500));
    hidden.bench_state("zz000001", svapna_dream::BenchState::Stale);
    let out = hidden.night([unbench(NEW)]).run();
    assert_eq!(out.waits(), ["Unbench zz000001 scopeFull"]);
    assert_eq!(out.changed(), NONE);
    waits_for("g", &with_new(many_with_an_index(500)), "scopeFull");

    let out = with_new(many_with_an_index(499))
        .night([promote(NEW)])
        .run();
    assert_eq!(out.applied(), ["Promote zz000001"], "the 500th");
    assert_eq!(out.mem.opens(INDEX), ["zz000001"]);
}

#[test]
fn t23_after_the_user_grouped_some() {
    let out = waits_for("a", &with_new(full_root(false)), "rootFull");
    let mut mem = out.mem;
    mem.files.edit("PA/root", |root| {
        root.links
            .retain(|link| !["r0000001", "r0000002"].contains(&link.to.as_str()));
    });
    mem.files
        .join("PA/nodes/r0000000", opens(["r0000001", "r0000002"]));
    let kept = mem.kept();
    let ops: Vec<_> = kept.iter().map(|d| d.op.clone()).collect();
    assert_eq!(ops, [promote(NEW)]);
    let out = mem.night_of(kept).run();
    assert_eq!(out.applied(), ["Promote zz000001"]);
    assert_eq!(out.mem.opens("PA/nx000001"), ["zz000001"]);
    assert_eq!(out.mem.kept(), []);
}

/// [`NEW`] whose own open output, once it is live, has this many bytes.
fn own_output(size_wanted: usize) -> Mem {
    let mut mem = conventions(2, None);
    let node = NodeFile {
        links: conflicts(["k0000000"]),
        ..convention("The new one")
    };
    let mut t = mem.files.clone();
    let at = inside(NEW, "nodes");
    t.add(&at, node);
    oracle::pad(&mut t, Some("PA"), &at, size_wanted);
    mem.benched(NEW, t.node(&at));
    mem
}

#[test]
fn t69_its_own_output() {
    let out = own_output(6_000).night([promote(NEW)]).run();
    assert_eq!(out.applied(), ["Promote zz000001"]);
    let mem = own_output(6_001);
    let out = mem.night([promote(NEW)]).run();
    assert_eq!(
        (out.waits(), out.changed()),
        (vec![WAITS.to_owned()], vec![])
    );
    assert_eq!(out.told(), ["waits zz000001 openOutputTooLarge"]);
    let kept = out.mem.kept();
    assert_eq!((kept.len(), kept[0].refusals), (1, 0), "no refusal counted");
}

/// Where [`NEW`] goes live with a `conflicts` link to `target`, whose output then has this many bytes.
fn target_output(target: &str, size_wanted: usize) -> Mem {
    let mut mem = with_new(conventions(2, None));
    let at = inside(target, "nodes");
    if target.starts_with("user") {
        mem.files.add(&at, convention_of_user());
        mem.files.join("user/root", opens(["vx000001"]));
    }
    let id = target.split_once('/').expect("an id").1;
    let mut live = mem.files.clone();
    let bench = live.node(&inside(NEW, "bench"));
    live.gone(&inside(NEW, "bench"));
    live.add(
        &inside(NEW, "nodes"),
        NodeFile {
            links: conflicts([id]),
            ..bench
        },
    );
    oracle::pad(&mut live, Some("PA"), &at, size_wanted);
    let body = live.node(&at).body;
    mem.files.edit(&at, |node| node.body = body);
    mem
}

fn convention_of_user() -> NodeFile {
    of_kind("A habit", Kind::Behavior)
}

#[test]
fn t69_the_output_of_what_it_conflicts_with() {
    for target in ["PA/k0000000", "user/vx000001"] {
        let id = target.split_once('/').expect("an id").1;
        let night = |size| {
            let mem = target_output(target, size);
            mem.night([promote_against(NEW, &[id])])
        };
        let out = night(6_000).run();
        assert_eq!(out.applied(), ["Promote zz000001"], "{target}");
        let out = night(6_001).run();
        assert_eq!(out.waits(), [WAITS], "{target}");
        assert_eq!(out.changed(), NONE, "{target}");
        assert_eq!(out.told(), ["waits zz000001 openOutputTooLarge"]);
        assert_eq!(out.mem.kept()[0].refusals, 0);
    }
}

#[test]
fn t69_a_user_memory_in_its_largest_view() {
    for (size, fits) in [(5_900, true), (6_000, false)] {
        let mut mem = Mem::default();
        mem.files.root("user", ["vx000001"]);
        mem.live("user/vx000001", of_kind("A habit", Kind::Behavior), 50_000);
        mem.files.root("PB", ["w0000001"]);
        let node = NodeFile {
            links: conflicts(["vx000001"]),
            ..fields("In PB", &"x".repeat(150), "w")
        };
        mem.files.add("PB/nodes/w0000001", node);
        oracle::pad(&mut mem.files, Some("PB"), "user/nodes/vx000001", size);
        mem.benched("user/zz000002", of_kind("Another", Kind::Behavior));
        let op = promote_against("user/zz000002", &["vx000001"]);
        let out = mem.night([op]).run();
        if fits {
            assert_eq!(out.applied(), ["Promote zz000002"], "{size}");
        } else {
            assert_eq!(out.waits(), ["Promote zz000002 openOutputTooLarge"]);
            assert_eq!(out.changed(), NONE, "{size}");
        }
    }
}

#[test]
fn t69_ten_links() {
    let mem = with_new(conventions(12, None));
    let ids: Vec<String> = (0..12).map(|k| nth('k', k)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let out = mem.night([promote_against(NEW, &ids[..10])]).run();
    assert_eq!(out.applied(), ["Promote zz000001"]);
    let out = mem.night([promote_against(NEW, &ids[..11])]).run();
    assert_eq!(out.waits(), [WAITS]);
    let twice = [&ids[..10], &ids[..3]].concat();
    let out = mem.night([promote_against(NEW, &twice)]).run();
    assert_eq!(out.applied(), ["Promote zz000001"], "no link twice");
}

#[test]
fn t69_a_hidden_memory_that_comes_back() {
    for (size, comes) in [(6_000, true), (6_001, false)] {
        let mut mem = target_output("PA/k0000000", size);
        mem.files.edit(&inside(NEW, "bench"), |node| {
            node.links = conflicts(["k0000000"]);
        });
        mem.bench_state("zz000001", svapna_dream::BenchState::Stale);
        let mut out = mem.night([unbench(NEW)]).just_build();
        if comes {
            assert_eq!(out.applied(), ["Unbench zz000001"], "{size}");
            let touched = out.built.touched.values().next().expect("an operation");
            let named = touched.iter().any(|(_, _, id)| id.as_str() == "k0000000");
            assert!(named, "it answers for the memory it conflicts with");
        } else {
            assert_eq!(
                out.waits(),
                ["Unbench zz000001 openOutputTooLarge"],
                "{size}"
            );
            assert_eq!(out.changed(), NONE, "{size}");
        }
        out.built.told.clear();
    }
}
