//! What may leave a tree: roots, ids and tombstones, against a base (T-M2-21 to 27).

use svapna_memory::{Hash, NodeFile, Tombstone};

use crate::build::*;
use crate::judge::*;
use crate::nodes::{sha256, stamp};
use crate::valid::*;

const NONE: [&str; 0] = [];

type Rewrite<'a> = &'a dyn Fn(&mut Tombstone);

#[test]
fn t21_a_root_is_never_removed() {
    let t = base();
    let bury_both = |t: &mut Files| {
        t.bury("PA/nodes/aaaaaaa1");
        t.bury("PA/nodes/aaaaaaa2");
        t.root("PA", []);
    };
    let emptied = t.with(|t| {
        bury_both(t);
        t.gone("PA/root");
    });
    assert_eq!(against(&t, &emptied), ["PA/root rootRemoved"]);
    assert_valid(&emptied);
    let left = t.with(|t| t.gone("PA/root"));
    let want = ["PA/root rootMissing", "PA/root rootRemoved"];
    assert_eq!(against(&t, &left), want);
    assert_eq!(against(&t, &t.with(bury_both)), NONE);
}

#[test]
fn t22_no_id_vanishes() {
    let t = base();
    let rows: [(Edit, &[&str]); 4] = [
        (
            |t| {
                t.gone("PA/nodes/aaaaaaa2");
                t.unlink(A2);
            },
            &["PA/nodes/aaaaaaa2 idVanished"],
        ),
        (
            |t| t.gone("PA/bench/hhhhhhh1"),
            &["PA/bench/hhhhhhh1 idVanished"],
        ),
        (
            |t| t.gone("PA/tombstones/ggggggg1"),
            &["PA/tombstones/ggggggg1 idVanished"],
        ),
        (
            |t| t.0.retain(|path, _| *path.scope() != scope_of("PB")),
            &[
                "PB/bench/hhhhhhh2 idVanished",
                "PB/nodes/bbbbbbb1 idVanished",
                "PB/root rootRemoved",
            ],
        ),
    ];
    for (change, want) in rows {
        assert_eq!(against(&t, &t.with(change)), want);
    }
}

#[test]
fn t23_no_id_changes_scope() {
    let t = base();
    let rows: [(Edit, &str); 5] = [
        (
            |t| {
                let node = t.node("user/nodes/vvvvvvv2");
                t.gone("user/nodes/vvvvvvv2");
                t.unlink(V2);
                t.add("PA/nodes/vvvvvvv2", node);
                t.join("PA/root", opens([V2]));
            },
            "user/nodes/vvvvvvv2",
        ),
        (
            |t| {
                let node = t.node("PA/nodes/aaaaaaa2");
                t.gone("PA/nodes/aaaaaaa2");
                t.unlink(A2);
                t.add("PB/nodes/aaaaaaa2", node);
                t.join("PB/root", opens([A2]));
            },
            "PA/nodes/aaaaaaa2",
        ),
        (
            |t| {
                let node = t.node("PA/nodes/aaaaaaa2");
                t.gone("PA/nodes/aaaaaaa2");
                t.unlink(A2);
                t.add("user/bench/aaaaaaa2", node);
            },
            "PA/nodes/aaaaaaa2",
        ),
        (
            |t| {
                t.gone("user/tombstones/ggggggg2");
                t.old_tomb("PA/tombstones/ggggggg2");
            },
            "user/tombstones/ggggggg2",
        ),
        (
            |t| {
                let node = t.node("PA/nodes/aaaaaaa2");
                t.gone("PA/nodes/aaaaaaa2");
                t.unlink(A2);
                let gone = Tombstone::for_node(&node, deleted());
                t.tomb("PB/tombstones/aaaaaaa2", gone);
            },
            "PA/nodes/aaaaaaa2",
        ),
    ];
    for (change, from) in rows {
        let next = t.with(change);
        assert_valid(&next);
        assert_eq!(against(&t, &next), [format!("{from} idMoved")]);
    }
}

/// A base whose node to delete has escapes, multi-byte text and two evidence items.
fn with_a_rich_node() -> Files {
    base().with(|t| {
        let mut second = evidence("PA", "second");
        second.hash = Hash::of(&[b"second"]);
        let node = NodeFile {
            summary: "says \"x\\y\" \u{6F22}\u{E9}".to_owned(),
            body: "the body\n".to_owned(),
            evidence: vec![evidence("PA", "first"), second],
            ..n("Rich")
        };
        t.add("PA/nodes/k3m9q2xa", node.clone());
        t.join("PA/root", opens([N1]));
        t.add(
            "PA/bench/f8g9h0j1",
            NodeFile {
                title: "Rich benched".to_owned(),
                ..node
            },
        );
    })
}

#[test]
fn t24_a_delete_has_the_nodes_own_tombstone() {
    let t = with_a_rich_node();
    let delete = |from: &str, change: &dyn Fn(&mut Tombstone)| {
        t.with(|t| {
            let mut gone = Tombstone::for_node(&t.node(from), deleted());
            let (_, id) = from.rsplit_once('/').expect("an id");
            t.gone(from);
            t.unlink(id);
            change(&mut gone);
            t.tomb(&format!("PA/tombstones/{id}"), gone);
        })
    };
    for from in ["PA/nodes/k3m9q2xa", "PA/bench/f8g9h0j1"] {
        assert_eq!(against(&t, &delete(from, &|_| ())), NONE, "{from}");
        let earlier = delete(from, &|gone| gone.deleted = stamp("2025-12-18T10:00:00Z"));
        assert_eq!(against(&t, &earlier), NONE, "{from}, a year earlier");
    }
    // The digest as M1 T1 gives it, worked out here.
    let node = t.node("PA/nodes/k3m9q2xa");
    let digest = |summary: &str, body: &str| sha256(format!("{summary}\n{body}").as_bytes());
    let own = digest(&node.summary, &node.body);
    assert_eq!(
        against(&t, &delete("PA/nodes/k3m9q2xa", &|gone| gone.digest = own)),
        NONE
    );

    let other = t.node("PA/nodes/aaaaaaa2");
    let one_off = {
        let text = own.to_string();
        let last = if text.ends_with('0') { "1" } else { "0" };
        Hash::parse(&format!("{}{last}", &text[..63])).expect("a hash")
    };
    let escaped = node.summary.replace('\\', "\\\\").replace('"', "\\\"");
    let rows: [(&str, Rewrite<'_>); 8] = [
        ("the title", &|gone| gone.title.push('x')),
        ("one character of the digest", &|gone| gone.digest = one_off),
        ("another node's digest", &|gone| {
            gone.digest = digest(&other.summary, &other.body);
        }),
        ("the summary as the file has it", &|gone| {
            gone.digest = digest(&escaped, &node.body);
        }),
        ("an edited node's digest", &|gone| {
            gone.digest = digest(&node.summary, "edited\n");
        }),
        ("the evidence in another order", &|gone| {
            gone.evidence.reverse();
        }),
        ("one evidence hash missing", &|gone| {
            gone.evidence.pop();
        }),
        ("no evidence", &|gone| gone.evidence.clear()),
    ];
    for (what, change) in rows {
        for from in ["PA/nodes/k3m9q2xa", "PA/bench/f8g9h0j1"] {
            let (_, id) = from.rsplit_once('/').expect("an id");
            let want = [format!("PA/tombstones/{id} tombstoneMismatch")];
            assert_eq!(against(&t, &delete(from, change)), want, "{from}: {what}");
        }
    }
}

#[test]
fn t25_old_tombstones_do_not_change() {
    let t = base();
    let redate = |t: &mut Files| {
        let mut gone = Tombstone::for_node(&n("NODE-TEXT gone"), deleted());
        gone.deleted = stamp("2026-12-19T10:00:00Z");
        t.tomb("PA/tombstones/ggggggg1", gone);
    };
    let want = ["PA/tombstones/ggggggg1 tombstoneChanged"];
    assert_eq!(against(&t, &t.with(redate)), want);
    let beside_a_delete = t.with(|t| {
        redate(t);
        t.bury("PA/nodes/aaaaaaa2");
        t.unlink(A2);
    });
    assert_eq!(against(&t, &beside_a_delete), want);
    let restored = t.with(|t| {
        t.gone("PA/tombstones/ggggggg1");
        t.add("PA/nodes/ggggggg1", n("Back"));
        t.join("PA/root", opens([GA]));
    });
    assert_eq!(against(&t, &restored), NONE);
    let benched = t.with(|t| {
        t.gone("PA/tombstones/ggggggg1");
        t.add("PA/bench/ggggggg1", n("Back"));
    });
    assert_eq!(against(&t, &benched), want);
    let untouched = t.with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.pinned = true));
    assert_eq!(against(&t, &untouched), NONE);
}

#[test]
fn t26_no_tombstone_for_an_id_that_was_not_there() {
    let t = base();
    let invented = t.with(|t| t.old_tomb("PA/tombstones/zzzzzzzz"));
    let want = ["PA/tombstones/zzzzzzzz tombstoneMismatch"];
    assert_eq!(against(&t, &invented), want);
    assert_valid(&invented);
    let elsewhere = t.with(|t| t.old_tomb("PA/tombstones/bbbbbbb1"));
    let want = [
        "PA/tombstones/bbbbbbb1 duplicateId PA/tombstones/bbbbbbb1 PB/nodes/bbbbbbb1",
        "PA/tombstones/bbbbbbb1 tombstoneMismatch",
    ];
    assert_eq!(against(&t, &elsewhere), want);
}

#[test]
fn t27_deletes_and_restores_across_scopes() {
    let t = base().with(|t| {
        t.join("PA/root", opens([V2]));
        t.join("PB/nodes/bbbbbbb1", conflicts([V2]));
    });
    let only = t.with(|t| t.bury("user/nodes/vvvvvvv2"));
    let want = [
        "PA/root linkToTombstone #1 ->vvvvvvv2",
        "PB/nodes/bbbbbbb1 linkToTombstone #0 ->vvvvvvv2",
        "user/nodes/vvvvvvv1 linkToTombstone #0 ->vvvvvvv2",
    ];
    assert_eq!(against(&t, &only), want);
    let clean = only.with(|t| t.unlink(V2));
    assert_eq!(against(&t, &clean), NONE);

    let restore = |title: &str, parent: bool| {
        clean.with(|next| {
            next.gone("user/tombstones/vvvvvvv2");
            next.add("user/nodes/vvvvvvv2", n(title));
            if parent {
                next.join("user/nodes/vvvvvvv1", opens([V2]));
            }
        })
    };
    assert_eq!(against(&clean, &restore("User two", true)), NONE);
    let want = ["user/nodes/vvvvvvv2 orphan"];
    assert_eq!(against(&clean, &restore("User two", false)), want);
    let want = ["user/nodes/vvvvvvv1 duplicateTitle vvvvvvv1 vvvvvvv2"];
    assert_eq!(against(&clean, &restore("User one", true)), want);
}
