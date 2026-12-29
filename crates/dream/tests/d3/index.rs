//! The index of a kind: when it is made, found, full and named (T-D3-16, 17, 19, 20).

use svapna_memory::{Kind, NodeFile};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};

const KINDS: [(Kind, char); 5] = [
    (Kind::UserPreference, 'a'),
    (Kind::Behavior, 'b'),
    (Kind::ProjectConvention, 'c'),
    (Kind::ProjectPointer, 'd'),
    (Kind::AiFailure, 'e'),
];

#[test]
fn t16_the_first_memory_of_each_kind() {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    for (kind, letter) in KINDS {
        for n in 1..=2 {
            let id = format!("{letter}000000{n}");
            mem.benched(&format!("PA/{id}"), of_kind(&id, kind));
        }
    }
    for id in ["f0000001", "f0000002"] {
        mem.benched(&format!("user/{id}"), of_kind(id, Kind::Behavior));
    }
    let ops = |n: usize| {
        let of_pa = "abcde".chars().map(move |c| format!("PA/{c}000000{n}"));
        let all = of_pa.chain([format!("user/f000000{n}")]);
        all.map(|at| promote(&at)).collect::<Vec<_>>()
    };
    let night = mem.night(ops(1)).run();
    assert_eq!(night.applied().len(), 6);
    for (at, gold) in [
        ("PA/root", include_str!("gold/first_root.txt")),
        ("PA/nodes/nx000001", include_str!("gold/habits.txt")),
        ("PA/nodes/nx000002", include_str!("gold/conventions.txt")),
        ("PA/nodes/nx000003", include_str!("gold/pointers.txt")),
        ("PA/nodes/nx000004", include_str!("gold/mistakes.txt")),
        ("user/nodes/nv000001", include_str!("gold/user_habits.txt")),
    ] {
        assert_eq!(night.mem.text(at), gold, "{at}");
    }
    assert_eq!(night.mem.opens("user/root"), ["nv000001"]);
    let user_root = night.mem.text("user/root");

    let mut second = ops(2);
    second.push(demote("PA/a0000001"));
    let night = night.mem.night(second).run();
    assert_eq!(night.applied().len(), 7);
    let text = night.mem.text("PA/nodes/nx000005");
    assert_eq!(text, include_str!("gold/preferences.txt"));
    let root = ["nx000001", "nx000002", "nx000003", "nx000004", "nx000005"];
    assert_eq!(
        night.mem.opens("PA/root"),
        [&root[..], &["a0000002"]].concat()
    );
    for (n, letter) in "bcde".chars().enumerate() {
        let index = format!("PA/nx00000{}", n + 1);
        let both = [1, 2].map(|k| format!("{letter}000000{k}"));
        assert_eq!(night.mem.opens(&index), both, "{index}");
    }
    assert_eq!(night.mem.opens("user/nv000001"), ["f0000001", "f0000002"]);
    assert_eq!(night.mem.text("user/root"), user_root);
    assert!(!night.mem.has("PA/nx000006", "nodes"), "a sixth index");
}

#[test]
fn t17_the_19th_20th_and_21st() {
    let kids = |letter, count| (0..count).map(move |k| nth(letter, k));
    for (row, count, more, first, second) in [
        ("a", 17, None, 18, None),
        ("b", 18, None, 19, None),
        ("d", 19, Some(18), 20, Some(19)),
        ("e", 19, Some(19), 20, Some(20)),
    ] {
        let mem = with_new(conventions(count, more));
        let out = mem.night([promote(NEW)]).run();
        assert_eq!(out.applied(), ["Promote zz000001"], "{row}");
        assert_eq!(out.mem.opens(INDEX).len(), first, "{row}");
        let (index, last) = match second {
            Some(size) => {
                assert_eq!(out.mem.opens(MORE).len(), size, "{row}");
                let at = inside(INDEX, "nodes");
                assert_eq!(out.mem.text(&at), mem.text(&at), "{row}");
                (MORE, "m")
            }
            None => (INDEX, "k"),
        };
        let links = out.mem.opens(index);
        assert_eq!(links.last().expect("a link"), "zz000001", "{row}");
        assert!(links[0].starts_with(last), "{row}");
        assert_eq!(out.mem.text("PA/root"), mem.text("PA/root"), "{row}");
    }

    let mem = with_new(conventions(19, None));
    let out = mem.night([promote(NEW)]).run();
    let links: Vec<String> = kids('k', 19).chain(["nx000001".to_owned()]).collect();
    assert_eq!(out.mem.opens(INDEX), links, "c");
    let more = out.mem.text("PA/nodes/nx000001");
    assert_eq!(more, include_str!("gold/more_conventions.txt"), "c");
    assert_eq!(out.mem.text("PA/root"), mem.text("PA/root"), "c");

    let mem = with_new(conventions(19, Some(20)));
    let out = mem.night([promote(NEW)]).run();
    assert_eq!(out.changed(), NONE, "f");
    assert_eq!(out.waits(), ["Promote zz000001 indexFull"], "f");
    assert_eq!(out.told(), ["waits zz000001 indexFull"], "f");
}

#[test]
fn t17_many_and_the_users_own() {
    let mut mem = with_new(conventions(18, None));
    let others = ["PA/zz000002", "PA/zz000003"];
    for at in others {
        mem.benched(at, convention(at));
    }
    let out = mem.night([NEW, others[0], others[1]].map(promote)).run();
    let links = out.mem.opens(INDEX);
    assert_eq!(links[18..], ["zz000001", "nx000001"], "g");
    assert_eq!(out.mem.opens("PA/nx000001"), ["zz000002", "zz000003"], "g");

    let mem = with_new(conventions(19, Some(3)));
    let out = mem.night([promote(NEW), fade("PA/k0000004")]).run();
    let links = out.mem.opens(INDEX);
    assert_eq!(links[17..], ["k0000018", "zz000001", "xx000002"], "h");
    assert_eq!(links.len(), 20, "h");
    assert_eq!(out.mem.opens(MORE).len(), 3, "h");

    let mem = with_new(conventions(20, None)).with(|mem| {
        mem.files.edit(&inside(INDEX, "nodes"), |node| {
            "Mine".clone_into(&mut node.title);
            node.protected = true;
        });
    });
    let out = mem.night([promote(NEW)]).run();
    assert_eq!(out.changed(), NONE, "i");
    assert_eq!(out.waits(), ["Promote zz000001 indexFull"], "i");
}

/// MEM-D after the user did this to it, and the index that gets `pc000004`.
fn moved(row: &str, index: &str, user: impl FnOnce(&mut Files)) -> Out {
    let mem = Mem::d().with(|mem| user(&mut mem.files));
    let valid = crate::judge::found(&mem.files);
    assert_eq!(valid, NONE, "{row}: the user's tree");
    let out = mem.night([promote("PA/pc000004")]).run();
    assert_eq!(out.applied(), ["Promote pc000004"], "{row}");
    let links = out.mem.opens(index);
    assert!(links.contains(&"pc000004".to_owned()), "{row}: {links:?}");
    let old: Vec<String> = links.into_iter().filter(|id| id != "pc000004").collect();
    if mem.has(index, "nodes") {
        assert_eq!(old, mem.opens(index), "{row}: the user's order");
        let count = |files: &Files| files.0.len();
        assert_eq!(
            count(&out.mem.files),
            count(&mem.files),
            "{row}: a new file"
        );
    }
    out
}

/// Hangs `id` on another live file than the root.
fn hang(t: &mut Files, id: &str, parent: &str) {
    t.edit("PA/root", |node| {
        node.links.retain(|link| link.to.as_str() != id);
    });
    t.join(parent, opens([id]));
}

#[test]
fn t19_finding_the_index_after_the_user_changed_it() {
    const AT: &str = "PA/nodes/pxc00001";
    const IT: &str = "PA/pxc00001";
    let out = moved("a", IT, |t| {
        t.edit(AT, |node| {
            "House rules".clone_into(&mut node.title);
            node.protected = true;
        });
    });
    let node = out.mem.files.node(AT);
    assert_eq!((node.title.as_str(), node.protected), ("House rules", true));

    moved("b", IT, |t| hang(t, "pxc00001", "PA/nodes/pc000001"));
    moved("c", IT, |t| {
        let index = |links| NodeFile {
            kind: Kind::Index,
            links,
            ..n("mine")
        };
        t.add("PA/nodes/r0000001", index(opens(["r0000002"])));
        t.add(
            "PA/nodes/r0000002",
            NodeFile {
                title: "mine too".to_owned(),
                ..index(vec![])
            },
        );
        hang(t, "pxc00001", "PA/nodes/r0000002");
        t.join("PA/root", opens(["r0000001"]));
    });
    moved("d", IT, |t| {
        for id in ["r0000001", "r0000002", "r0000003"] {
            t.add(&format!("PA/nodes/{id}"), n(id));
            t.join(AT, opens([id]));
        }
        t.add("PA/nodes/r0000004", of_kind("another", Kind::AiFailure));
        t.join(AT, opens(["r0000004"]));
    });
    let out = moved("e", IT, |t| t.edit(AT, |node| node.pinned = true));
    assert!(out.mem.files.node(AT).pinned);
    moved("h", IT, |t| {
        t.join("PA/nodes/pc000002", opens(["pxc00001"]));
    });
    let mut mine = String::new();
    let out = moved("i", IT, |t| {
        let kind = Kind::Index;
        t.add(
            "PA/nodes/r0000001",
            NodeFile {
                kind,
                ..n("Conventions")
            },
        );
        t.join("PA/root", opens(["r0000001"]));
        mine = String::from_utf8(t.0[&full("PA/nodes/r0000001")].clone()).expect("utf-8");
    });
    assert_eq!(out.mem.text("PA/nodes/r0000001"), mine);
    moved("j", "PA/xx000002", |t| {
        t.add(
            "PA/nodes/xx000002",
            heading(Kind::ProjectConvention, true, vec![]),
        );
        hang(t, "pxc00001", "PA/nodes/pc000001");
        t.join("PA/root", opens(["xx000002"]));
    });
}

#[test]
fn t19_the_user_deleted_the_index() {
    let away = |t: &mut Files| {
        t.bury("PA/nodes/pxc00001");
        t.unlink("pxc00001");
        t.join("PA/root", opens(["pc000002", "pe000001"]));
    };
    let out = moved("f", "PA/nx000001", away);
    let node = out.mem.files.node("PA/nodes/nx000001");
    assert_eq!(node.title, "Project conventions");
    let last = out.mem.opens("PA/root").pop();
    assert_eq!(last.as_deref(), Some("nx000001"));

    let out = moved("g", "PA/nx000001", |t| {
        away(t);
        t.add("PA/nodes/r0000001", n("Project conventions"));
        t.join("PA/root", opens(["r0000001"]));
    });
    let node = out.mem.files.node("PA/nodes/nx000001");
    assert_eq!(node.title, "Project conventions 2");
}

#[test]
fn t20_a_taken_title() {
    let first = |titles: &[&str]| {
        let mut mem = Mem::default();
        mem.files.root("user", []);
        mem.files.root("PA", []);
        for (k, title) in titles.iter().enumerate() {
            let id = nth('r', k);
            mem.files.add(&format!("PA/nodes/{id}"), n(title));
            mem.files.join("PA/root", opens([id.as_str()]));
        }
        mem
    };
    let made = |mut mem: Mem| {
        mem.live("PA/pp000009", preference("one"), 10_000);
        mem.files.join("PA/root", opens(["pp000009"]));
        let out = mem.night([demote("PA/pp000009")]).run();
        let node = out.mem.files.node("PA/nodes/nx000001");
        let texts = (node.summary.as_str(), node.open_when.as_str());
        let when = "choosing how to do something the user may have a view on";
        assert_eq!(texts, ("How the user wants things done.", when));
        node.title
    };
    assert_eq!(made(first(&["Preferences"])), "Preferences 2", "a");
    assert_eq!(made(first(&["  preferences "])), "Preferences 2", "b");
    assert_eq!(
        made(first(&["Preferences", "Preferences 2"])),
        "Preferences 3",
        "c"
    );
    let elsewhere = first(&[]).with(|mem| {
        mem.files.add("user/nodes/r0000001", n("Preferences"));
        mem.files.join("user/root", opens(["r0000001"]));
        mem.files
            .add("PA/bench/r0000002", preference("Preferences"));
        mem.files.add("PA/nodes/r0000003", n("Preferences"));
        mem.files.bury("PA/nodes/r0000003");
    });
    assert_eq!(made(elsewhere), "Preferences", "e");
}

#[test]
fn t20_the_titles_of_the_next_index() {
    for (kind, letter) in KINDS {
        for taken in [false, true] {
            let mut mem = Mem::default();
            mem.files.root("user", []);
            mem.files.root("PA", ["xx000001"]);
            let ids: Vec<String> = (0..19).map(|k| nth(letter, k)).collect();
            for id in &ids {
                mem.live(&format!("PA/{id}"), of_kind(id, kind), 50_000);
            }
            let links = opens(ids.iter().map(String::as_str));
            mem.files
                .add("PA/nodes/xx000001", heading(kind, false, links));
            let title = heading(kind, true, vec![]).title;
            if taken {
                mem.files.add("PA/nodes/r0000001", n(&title));
                mem.files.join("PA/root", opens(["r0000001"]));
            }
            mem.live("PA/zz000001", of_kind("one more", kind), 10_000);
            mem.files.join("PA/root", opens(["zz000001"]));
            let out = mem.night([demote("PA/zz000001")]).run();
            let want = heading(kind, true, opens(["zz000001"]));
            let node = out.mem.files.node("PA/nodes/nx000001");
            let end = if taken { " 2" } else { "" };
            assert_eq!(node.title, format!("{title}{end}"));
            assert_eq!((node.summary, node.links), (want.summary, want.links));
        }
    }
}
