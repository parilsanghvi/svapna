//! Where the children of a memory go when it leaves, and what a deletion leaves behind (T-D3-27, 28, 78).

use svapna_memory::{DeleteReason, Kind, NodeFile, Tombstone};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};
use crate::oracle;

/// PA with these live memories, each a convention by dream with its `open` links.
fn tree(files: &[(&str, &[&str])]) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    for (id, links) in files {
        if *id == "root" {
            mem.files.root("PA", links.iter().copied());
            continue;
        }
        let links = opens(links.iter().copied());
        let node = NodeFile {
            links,
            ..convention(id)
        };
        mem.live(&format!("PA/{id}"), node, 50_000);
    }
    mem
}

/// `d` leaves, by a deletion and then by hiding it; `check` sees each of the two.
fn leaves(row: &str, mem: &Mem, check: impl Fn(&str, &Out)) {
    for op in [fade("PA/d0000000"), hide("PA/d0000000")] {
        let out = mem.night([op]).run();
        assert_eq!(out.applied().len(), 1, "{row}");
        for (path, bytes) in &out.mem.files.0 {
            let text = String::from_utf8_lossy(bytes);
            let own = path.id().as_str() == "d0000000";
            assert!(own || !text.contains("d0000000"), "{row}: {path}");
        }
        check(row, &out);
    }
}

fn opens_are(row: &str, out: &Out, at: &str, want: &[&str]) {
    assert_eq!(out.mem.opens(at), want, "{row}: {at}");
}

const D: &str = "d0000000";
const X: &str = "f0000001";
const Y: &str = "f0000002";
const Z: &str = "f0000003";

/// The next night's first index of PA.
const NX: &str = "PA/nx000001";

#[test]
fn t27_in_its_place() {
    let mem = tree(&[
        ("root", &["a0000001"]),
        ("a0000001", &["b0000001", D, "b0000002"]),
        ("b0000001", &[]),
        ("b0000002", &[]),
        (D, &[X, Y]),
        (X, &[]),
        (Y, &[]),
    ]);
    leaves("a", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &["b0000001", X, Y, "b0000002"]);
        assert_eq!(out.mem.text("PA/root"), mem.text("PA/root"));
    });

    let mem = tree(&[
        ("root", &["a0000001", "a0000002"]),
        ("a0000001", &[D, "b0000001"]),
        ("a0000002", &["b0000002", D]),
        ("b0000001", &[]),
        ("b0000002", &[]),
        (D, &[X]),
        (X, &[]),
    ]);
    leaves("b", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[X, "b0000001"]);
        opens_are(row, out, "PA/a0000002", &["b0000002", X]);
    });
    let mem = tree(&[
        ("root", &[D, "a0000001"]),
        ("a0000001", &[D]),
        (D, &[X]),
        (X, &[]),
    ]);
    leaves("b, and the root", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[X]);
        opens_are(row, out, "PA/root", &["a0000001"]);
    });

    let mem = tree(&[
        ("root", &["a0000001", "a0000002"]),
        ("a0000001", &[D]),
        ("a0000002", &[X]),
        (D, &[X]),
        (X, &[]),
    ]);
    leaves("c", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[]);
        opens_are(row, out, "PA/a0000002", &[X]);
    });

    let mem = tree(&[
        ("root", &["a0000001"]),
        ("a0000001", &[D]),
        (D, &[X]),
        (X, &[Y]),
        (Y, &[X]),
    ]);
    leaves("m", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[X]);
    });

    let mem = tree(&[("root", &["a0000001"]), ("a0000001", &[D]), (D, &[])]);
    leaves("n", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[]);
    });
}

#[test]
fn t27_a_child_that_links_back() {
    let files: [(&str, &[&str]); 4] = [
        ("root", &["a0000001"]),
        ("a0000001", &[D]),
        (D, &[X, Y]),
        (X, &[D]),
    ];
    let mem = tree(&[files.as_slice(), &[(Y, &[])]].concat());
    leaves("p", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[X, Y]);
        opens_are(row, out, "PA/f0000001", &[]);
    });
    let mem = tree(&[("root", &[D]), (D, &[X]), (X, &[D])]);
    leaves("p, in the root", &mem, |row, out| {
        opens_are(row, out, "PA/f0000001", &[]);
        opens_are(row, out, NX, &[X]);
    });
}

#[test]
fn t27_under_its_index() {
    let mem = tree(&[
        ("root", &["a0000001", D, "a0000002"]),
        ("a0000001", &[]),
        ("a0000002", &[]),
        (D, &[X]),
        (X, &[]),
    ]);
    leaves("d", &mem, |row, out| {
        let root = ["a0000001", "a0000002", "nx000001"];
        opens_are(row, out, "PA/root", &root);
        opens_are(row, out, NX, &[X]);
    });

    let many: Vec<String> = (0..19).map(|k| nth('b', k)).collect();
    let full: Vec<&str> = [D]
        .into_iter()
        .chain(many.iter().map(String::as_str))
        .collect();
    let mut files: Vec<(&str, &[&str])> = vec![
        ("root", &["a0000001"]),
        ("a0000001", &full),
        (D, &[X, Y]),
        (X, &[]),
        (Y, &[]),
    ];
    files.extend(many.iter().map(|id| (id.as_str(), &[][..])));
    let mem = tree(&files);
    leaves("e", &mem, |row, out| {
        let mut want = full.clone();
        want[0] = X;
        opens_are(row, out, "PA/a0000001", &want);
        opens_are(row, out, NX, &[Y]);
    });

    files[0] = ("root", &["a0000001", "a0000002"]);
    let b = ["c0000001", D, "c0000002", "c0000003", "c0000004"];
    files.push(("a0000002", &b));
    files.extend(b.iter().filter(|id| **id != D).map(|id| (*id, &[][..])));
    let mem = tree(&files);
    leaves("o", &mem, |row, out| {
        let mut want = full.clone();
        want[0] = X;
        opens_are(row, out, "PA/a0000001", &want);
        let want = ["c0000001", X, Y, "c0000002", "c0000003", "c0000004"];
        opens_are(row, out, "PA/a0000002", &want);
        assert!(!out.mem.has(NX, "nodes"), "{row}: no index");
    });

    let mut mem = tree(&[
        ("root", &["a0000001"]),
        ("a0000001", &[D]),
        (D, &[X]),
        (X, &[]),
    ]);
    longer(&mut mem.files, &format!("PA/nodes/{X}"), 100);
    oracle::pad(&mut mem.files, Some("PA"), "PA/nodes/a0000001", 5_950);
    leaves("f", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[]);
        opens_are(row, out, NX, &[X]);
    });
}

#[test]
fn t27_a_child_that_is_an_index() {
    let index = |mem: &mut Mem, id: &str, kind| {
        let at = format!("PA/nodes/{id}");
        let title = format!("Index {id}");
        let node = NodeFile {
            title,
            ..heading(kind, false, vec![])
        };
        mem.files.add(&at, node);
        mem.known(id).score = None;
    };
    let mut mem = tree(&[
        ("root", &["a0000001", D, "a0000002"]),
        ("a0000001", &[]),
        ("a0000002", &[]),
        (D, &[X]),
        (X, &[]),
    ]);
    index(&mut mem, X, Kind::AiFailure);
    leaves("g", &mem, |row, out| {
        opens_are(row, out, "PA/root", &["a0000001", X, "a0000002"]);
    });

    let many: Vec<String> = (0..19).map(|k| nth('b', k)).collect();
    let full: Vec<&str> = [D]
        .into_iter()
        .chain(many.iter().map(String::as_str))
        .collect();
    let mut files: Vec<(&str, &[&str])> = vec![
        ("root", &["a0000001"]),
        ("a0000001", &full),
        (D, &[X, Y]),
        (X, &[]),
        (Y, &[]),
    ];
    files.extend(many.iter().map(|id| (id.as_str(), &[][..])));
    let mut mem = tree(&files);
    index(&mut mem, X, Kind::AiFailure);
    index(&mut mem, Y, Kind::Behavior);
    leaves("h", &mem, |row, out| {
        assert_eq!(out.mem.opens("PA/a0000001")[0], X, "{row}");
        opens_are(row, out, "PA/root", &["a0000001", Y]);
    });

    let more: Vec<String> = (0..19).map(|k| nth('c', k)).collect();
    for id in &more {
        mem.live(&format!("PA/{id}"), convention(id), 50_000);
    }
    mem.files
        .join("PA/root", opens(more.iter().map(String::as_str)));
    let out = mem.night([fade("PA/d0000000")]).run();
    assert_eq!(out.changed(), NONE, "h, and a full root");
    assert_eq!(out.waits(), ["Delete d0000000 rootFull"], "h, a full root");
}

#[test]
fn t27_no_place_for_a_child() {
    let many: Vec<String> = (0..19).map(|k| nth('b', k)).collect();
    let root: Vec<&str> = [D]
        .into_iter()
        .chain(many.iter().map(String::as_str))
        .collect();
    let mut files: Vec<(&str, &[&str])> = vec![("root", &root), (D, &[X, Y]), (X, &[]), (Y, &[])];
    files.extend(many.iter().map(|id| (id.as_str(), &[][..])));
    let mut mem = tree(&files);
    // The place `d` leaves takes the index `x` needs; one more index finds none.
    mem.files
        .add(&format!("PA/nodes/{Y}"), of_kind("y", Kind::AiFailure));
    for (op, word) in [
        (fade("PA/d0000000"), "Delete"),
        (hide("PA/d0000000"), "BenchStale"),
    ] {
        let out = mem.night([op]).run();
        assert_eq!(out.changed(), NONE, "i");
        assert_eq!(out.waits(), [format!("{word} d0000000 rootFull")], "i");
        assert_eq!(out.told(), ["waits d0000000 rootFull"], "i");
    }
}

#[test]
fn t27_a_child_that_leaves_too() {
    let mem = tree(&[
        ("root", &["a0000001"]),
        ("a0000001", &["b0000001", D]),
        ("b0000001", &[]),
        (D, &[X]),
        (X, &[Z]),
        (Z, &[]),
    ]);
    let [d, x] = ["PA/d0000000", "PA/f0000001"];
    for ops in [
        [fade(d), fade(x)],
        [fade(x), fade(d)],
        [hide(d), hide(x)],
        [hide(x), fade(d)],
        [hide(d), fade(x)],
    ] {
        let out = mem.night(ops).run();
        opens_are("j", &out, "PA/a0000001", &["b0000001", Z]);
        assert_eq!(out.applied().len(), 2, "j");
    }
}

#[test]
fn t27_a_child_of_the_users() {
    let mem = tree(&[
        ("root", &["a0000001"]),
        ("a0000001", &[D]),
        (D, &[X]),
        (X, &[]),
    ]);
    let at = format!("PA/nodes/{X}");
    let rows: [fn(&mut Mem, &str); 4] = [
        |mem, at| mem.files.edit(at, |node| node.pinned = true),
        |mem, at| mem.files.edit(at, |node| node.protected = true),
        |mem, _| mem.placed(X),
        |mem, at| mem.files.add(at, by_user("mine")),
    ];
    for change in rows {
        let mem = mem.with(|mem| change(mem, &at));
        leaves("k", &mem, |row, out| {
            opens_are(row, out, "PA/a0000001", &[X]);
            assert_eq!(out.mem.text(&at), mem.text(&at), "{row}");
        });
    }

    let mut mem = tree(&[("root", &["a0000001"]), ("a0000001", &[D]), (D, &[])]);
    mem.files.add("user/nodes/vp000001", by_user("the user's"));
    mem.files.join("user/root", opens(["vp000001"]));
    mem.files.join("PA/nodes/d0000000", opens(["vp000001"]));
    leaves("l", &mem, |row, out| {
        opens_are(row, out, "PA/a0000001", &[]);
        opens_are(row, out, "PA/root", &["a0000001"]);
    });
}

#[test]
fn t27_conflicts_from_every_scope() {
    let mut mem = tree(&[("root", &["a0000001"]), ("a0000001", &[])]);
    let habit = of_kind("A habit", Kind::Behavior);
    mem.live("user/d0000000", habit, 5_000);
    let other = NodeFile {
        links: conflicts([D]),
        ..of_kind("Another", Kind::Behavior)
    };
    mem.live("user/e0000000", other, 50_000);
    mem.files.join("user/root", opens([D, "e0000000"]));
    mem.files.root("PB", ["b0000001"]);
    let links = [opens([D]), conflicts([D])].concat();
    mem.files
        .add("PB/nodes/b0000001", NodeFile { links, ..n("b1") });
    mem.files.join("PA/nodes/a0000001", conflicts([D]));
    let bench = NodeFile {
        links: conflicts([D]),
        ..convention("benched")
    };
    mem.benched(NEW, bench);
    let at = inside(NEW, "bench");
    let out = mem.night([fade("user/d0000000")]).run();
    assert_eq!(out.applied(), ["Delete d0000000"]);
    for at in [
        "PA/nodes/a0000001",
        "PB/nodes/b0000001",
        "user/nodes/e0000000",
    ] {
        assert_eq!(out.mem.files.node(at).links, [], "{at}");
    }
    assert_eq!(out.mem.text(&at), mem.text(&at), "the bench file");
}

/// A user memory with a child leaves; files of PB link to it.
fn in_two_scopes() -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", ["a0000001"]);
    let habit = |title: &str, links: &[&str]| NodeFile {
        links: opens(links.iter().copied()),
        ..of_kind(title, Kind::Behavior)
    };
    mem.live("user/a0000001", habit("a", &[D]), 50_000);
    mem.live("user/d0000000", habit("d", &[X]), 5_000);
    mem.live("user/f0000001", habit("x", &[]), 50_000);
    mem.files.root("PB", ["b0000001"]);
    let links = opens(["c0000001", D]);
    mem.files
        .add("PB/nodes/b0000001", NodeFile { links, ..n("b") });
    mem.files.add("PB/nodes/c0000001", n("c"));
    mem
}

#[test]
fn t78_a_project_file_gets_the_child_too() {
    let mem = in_two_scopes();
    for op in [fade("user/d0000000"), hide("user/d0000000")] {
        let out = mem.night([op]).run();
        assert_eq!(out.mem.opens("user/a0000001"), [X]);
        assert_eq!(out.mem.opens("PB/b0000001"), ["c0000001", X]);
    }

    let already = mem.with(|mem| mem.files.join("PB/nodes/b0000001", opens([X])));
    let out = already.night([fade("user/d0000000")]).run();
    assert_eq!(
        out.mem.opens("PB/b0000001"),
        ["c0000001", X],
        "no link twice"
    );

    let full = mem.with(|mem| {
        longer(&mut mem.files, "user/nodes/f0000001", 100);
        oracle::pad(&mut mem.files, Some("PB"), "PB/nodes/b0000001", 5_990);
    });
    let out = full.night([fade("user/d0000000")]).run();
    assert_eq!(out.applied(), ["Delete d0000000"], "no room in PB");
    assert_eq!(out.mem.opens("PB/b0000001"), ["c0000001"]);
    assert_eq!(out.mem.opens("user/a0000001"), [X]);
}

#[test]
fn t78_a_project_never_counts_as_a_place() {
    let mem = in_two_scopes().with(|mem| {
        mem.files
            .edit("user/root", |root| root.links = opens(["a0000001", D]));
        mem.files
            .edit("user/nodes/a0000001", |node| node.links.clear());
    });
    let out = mem.night([fade("user/d0000000")]).run();
    assert_eq!(out.mem.opens("PB/b0000001"), ["c0000001", X]);
    assert_eq!(out.mem.opens("user/nv000001"), [X], "its own index too");
}

#[test]
fn t78_no_root_of_another_scope_takes_a_child() {
    let mem = in_two_scopes().with(|mem| {
        mem.files
            .edit("PB/root", |root| root.links = opens(["b0000001", D]));
    });
    let out = mem.night([fade("user/d0000000")]).run();
    assert_eq!(out.mem.opens("PB/root"), ["b0000001"]);
    let index = mem.with(|mem| {
        let node = heading(Kind::Behavior, false, vec![]);
        mem.files.add("user/nodes/f0000001", node);
        mem.known(X).score = None;
        mem.files.edit("user/root", |root| root.links = opens([D]));
        mem.files.edit(&format!("user/nodes/{D}"), |node| {
            node.links = opens(["a0000001", X]);
        });
        mem.files
            .edit("user/nodes/a0000001", |node| node.links.clear());
    });
    let out = index.night([fade("user/d0000000")]).run();
    assert_eq!(out.mem.opens("PB/root"), ["b0000001"], "an index neither");
    assert!(out.mem.opens("user/root").contains(&X.to_owned()));
}

#[test]
fn t28_deleting() {
    for reason in [DeleteReason::Faded, DeleteReason::Stale] {
        let mut mem = Mem::d();
        mem.files.join("PA/nodes/pc000007", opens(["pc000003"]));
        mem.files.join("PA/nodes/pc000001", conflicts(["pc000003"]));
        mem.files.join("PA/bench/pc000004", conflicts(["pc000003"]));
        let bench = mem.text("PA/bench/pc000004");
        let out = mem.night([delete("PA/pc000003", reason)]).run();
        let gone = out.mem.text("PA/tombstones/pc000003");
        let gold = crate::gold::T3.replace("faded", reason.as_str());
        assert_eq!(gone, gold);
        assert!(!gone.contains("summary") && !gone.contains("kind"));
        assert_eq!(out.mem.text("PA/bench/pc000004"), bench);
        for at in ["PA/nodes/pc000007", "PA/nodes/pc000001"] {
            let links = out.mem.files.node(at).links;
            assert!(links.iter().all(|link| link.to.as_str() != "pc000003"));
        }
    }
}

#[test]
fn t28_an_empty_index_and_a_text_with_an_escape() {
    let mem = Mem::d().with(|mem| {
        let index = heading(Kind::AiFailure, false, vec![]);
        mem.files.add("PA/nodes/jx000001", index);
        mem.files.join("PA/root", opens(["jx000001"]));
        let odd = NodeFile {
            summary: "A \"quoted\" \\ summary".to_owned(),
            body: "Its body.\n".to_owned(),
            ..convention("odd")
        };
        mem.live("PA/jx000002", odd, 1_000);
        mem.files.join("PA/root", opens(["jx000002"]));
    });
    let out = mem.night([fade("PA/jx000001"), fade("PA/jx000002")]).run();
    assert_eq!(out.applied(), ["Delete jx000001", "Delete jx000002"]);
    let path = full("PA/tombstones/jx000002");
    let stone = Tombstone::parse(&path, &out.mem.files.0[&path]).expect("a tombstone");
    let text = "A \"quoted\" \\ summary\nIts body.\n";
    assert_eq!(stone.digest, crate::nodes::sha256(text.as_bytes()));
    let of = mem.files.node("PA/nodes/jx000002").evidence;
    assert_eq!(stone.evidence, [of[0].hash]);
}
