//! Links, ids and structure in one tree (T-M2-14 to 20, 28).

use svapna_memory::{CheckHook, MemoryChecker, NodeFile, RedactionValues, Rel};

use crate::build::*;
use crate::judge::*;
use crate::nodes::Rng;
use crate::oracle;
use crate::secrets::key_line;
use crate::valid::*;

/// Puts a file with the id `k3m9q2xa` in this folder, linked when it is a node.
fn place(t: &mut Files, folder: &str) {
    let at = format!("{folder}/{N1}");
    if folder.ends_with("tombstones") {
        t.old_tomb(&at);
        return;
    }
    t.add(&at, n(&format!("In {folder}")));
    if let Some(scope) = folder.strip_suffix("/nodes") {
        t.join(&format!("{scope}/root"), opens([N1]));
    }
}

type To<'a> = (&'a str, Rel);

#[test]
fn t14_ids_are_unique_across_the_repo() {
    for [one, other] in [
        ["PA/nodes", "PB/nodes"],
        ["PA/nodes", "user/nodes"],
        ["PA/bench", "PA/nodes"],
        ["PA/nodes", "PA/tombstones"],
        ["PA/bench", "PB/tombstones"],
        ["PA/tombstones", "user/tombstones"],
    ] {
        let t = base().with(|t| {
            place(t, one);
            place(t, other);
        });
        let want = format!("{one}/{N1} duplicateId {one}/{N1} {other}/{N1}");
        assert_eq!(found(&t), [want]);
        for only in [one, other] {
            assert_valid(&base().with(|t| place(t, only)));
        }
    }
}

#[test]
fn t15_where_a_link_may_point() {
    let t = base();
    for (from, to) in [
        ("user/nodes/vvvvvvv2", V1),
        ("user/root", V2),
        ("PA/nodes/aaaaaaa2", A1),
        ("PA/nodes/aaaaaaa2", V2),
        ("PA/root", A2),
        ("PA/root", V1),
    ] {
        assert_valid(&t.with(|t| t.join(from, opens([to]))));
        if !from.ends_with("root") {
            assert_valid(&t.with(|t| t.join(from, conflicts([to]))));
        }
    }
    let rows: [(&str, &str, &str); 14] = [
        ("PA", NOWHERE, "linkTargetMissing"),
        ("user", NOWHERE, "linkTargetMissing"),
        ("PA", HA, "linkToBench"),
        ("PA", HB, "linkToBench"),
        ("user", HA, "linkToBench"),
        ("PA", GA, "linkToTombstone"),
        ("PA", GU, "linkToTombstone"),
        ("PB", GA, "linkToTombstone"),
        ("user", GU, "linkToTombstone"),
        ("PA", B1, "linkToOtherProject"),
        ("PB", A1, "linkToOtherProject"),
        ("user", A1, "userLinksToProject"),
        ("PA", "root", "linkToRoot"),
        ("user", "root", "linkToRoot"),
    ];
    for (scope, to, code) in rows {
        let node = match scope {
            "user" => "nodes/vvvvvvv2",
            "PA" => "nodes/aaaaaaa2",
            _ => "nodes/bbbbbbb1",
        };
        let from = format!("{scope}/{node}");
        for links in [opens([to]), conflicts([to])] {
            let next = t.with(|t| t.join(&from, links));
            let want = [format!("{from} {code} #0 ->{to}")];
            assert_eq!(found(&next), want);
            assert_eq!(against(&t, &next), want);
        }
        let root = format!("{scope}/root");
        let next = t.with(|t| t.join(&root, opens([to])));
        assert_eq!(found(&next), [format!("{root} {code} #1 ->{to}")]);
    }
}

#[test]
fn t15_the_first_that_fits() {
    let t = base().with(|t| {
        t.add("PB/bench/k3m9q2xa", n("PB both"));
        t.old_tomb("PB/tombstones/k3m9q2xa");
        t.join("user/nodes/vvvvvvv2", opens([N1]));
    });
    let want = [
        "PB/bench/k3m9q2xa duplicateId PB/bench/k3m9q2xa PB/tombstones/k3m9q2xa",
        "user/nodes/vvvvvvv2 linkToBench #0 ->k3m9q2xa",
    ];
    assert_eq!(found(&t), want);

    let two_kinds = base().with(|t| {
        t.old_tomb("PC/tombstones/bbbbbbb1");
        t.join("PA/nodes/aaaaaaa2", opens([B1]));
    });
    let want = [
        "PA/nodes/aaaaaaa2 linkToTombstone #0 ->bbbbbbb1",
        "PB/nodes/bbbbbbb1 duplicateId PB/nodes/bbbbbbb1 PC/tombstones/bbbbbbb1",
    ];
    assert_eq!(found(&two_kinds), want);
}

#[test]
fn t16_self_links_and_repeated_links() {
    let both = |links: &[(&str, Rel)]| links.iter().map(|(to, rel)| link(to, *rel)).collect();
    let (open, conflict) = (Rel::Open, Rel::Conflicts);
    let rows: [(&[To<'_>], &[&str]); 5] = [
        (&[(A1, open), (A2, open)], &["selfLink #0 ->aaaaaaa1"]),
        (&[(A2, open), (A2, open)], &["duplicateLink #1 ->aaaaaaa2"]),
        (
            &[(A2, conflict), (A2, open), (A2, conflict)],
            &["duplicateLink #2 ->aaaaaaa2"],
        ),
        (&[(A2, open), (A2, conflict)], &[]),
        (
            &[(A2, open), (A2, open), (A2, open)],
            &["duplicateLink #1 ->aaaaaaa2", "duplicateLink #2 ->aaaaaaa2"],
        ),
    ];
    for (links, want) in rows {
        let t = base().with(|t| t.edit("PA/nodes/aaaaaaa1", |node| node.links = both(links)));
        let want: Vec<_> = want
            .iter()
            .map(|w| format!("PA/nodes/aaaaaaa1 {w}"))
            .collect();
        assert_eq!(found(&t), want, "a node with {links:?}");

        let t = base().with(|t| {
            t.edit("PA/bench/hhhhhhh1", |node| {
                node.links = both(links);
                for link in &mut node.links {
                    if link.to.as_str() == A1 {
                        link.to = crate::nodes::id(HA);
                    }
                }
            });
        });
        let want: Vec<_> = want
            .iter()
            .map(|w| w.replace("nodes/aaaaaaa1", "bench/hhhhhhh1"))
            .map(|w| w.replace("->aaaaaaa1", "->hhhhhhh1"))
            .collect();
        assert_eq!(found(&t), want, "a benched node with {links:?}");
    }
    let rows: [(&[To<'_>], &[&str]); 5] = [
        (&[("root", open)], &["linkToRoot #1 ->root"]),
        (&[(A1, open)], &["duplicateLink #1 ->aaaaaaa1"]),
        (
            &[(A2, conflict), (A2, conflict)],
            &[
                "duplicateLink #2 ->aaaaaaa2",
                "rootLinkKind #1 ->aaaaaaa2",
                "rootLinkKind #2 ->aaaaaaa2",
            ],
        ),
        (&[(A1, conflict)], &["rootLinkKind #1 ->aaaaaaa1"]),
        (
            &[(A1, open), (A1, open)],
            &["duplicateLink #1 ->aaaaaaa1", "duplicateLink #2 ->aaaaaaa1"],
        ),
    ];
    for (links, want) in rows {
        let t = base().with(|t| t.join("PA/root", both(links)));
        let want: Vec<_> = want.iter().map(|w| format!("PA/root {w}")).collect();
        assert_eq!(found(&t), want, "a root with {links:?}");
    }
}

#[test]
fn t17_a_root_has_only_open_links() {
    for (root, to) in [("user/root", V2), ("PA/root", A2)] {
        let t = base().with(|t| t.join(root, conflicts([to])));
        assert_eq!(found(&t), [format!("{root} rootLinkKind #1 ->{to}")]);
    }
}

#[test]
fn t18_what_the_root_reaches() {
    let mut chain = Files::default();
    let ids: Vec<String> = (0..50).map(|k| nth('a', k)).collect();
    chain.root("PA", [ids[0].as_str()]);
    for (k, id) in ids.iter().enumerate() {
        let links = opens(ids.get(k + 1).map(String::as_str));
        let node = NodeFile { links, ..n(id) };
        chain.add(&format!("PA/nodes/{id}"), node);
    }
    assert_valid(&chain);
    let last = format!("PA/nodes/{}", ids[49]);
    assert_valid(&chain.with(|t| t.join(&last, opens([ids[0].as_str()]))));
    assert_valid(&base().with(|t| t.join("PA/nodes/aaaaaaa2", opens([A1]))));
    assert_valid(&base().with(|t| t.join("PA/root", opens([A2]))));
}

#[test]
fn t18_no_orphans() {
    let t = base();
    let lone = |t: &mut Files, at: &str| t.add(at, n("NODE-TEXT lone"));
    let by_conflict = t.with(|t| {
        lone(t, "PA/nodes/k3m9q2xa");
        t.join("PA/nodes/aaaaaaa1", conflicts([N1]));
    });
    let cycle = t.with(|t| {
        t.add("PA/nodes/k3m9q2xa", n("NODE-TEXT one"));
        t.add("PA/nodes/p8d2r7wc", n("NODE-TEXT two"));
        t.join("PA/nodes/k3m9q2xa", opens([N2]));
        t.join("PA/nodes/p8d2r7wc", opens([N1]));
    });
    let from_project = |from: &str| {
        t.with(|t| {
            lone(t, "user/nodes/k3m9q2xa");
            t.join(from, opens([N1]));
        })
    };
    let parent_gone = t.with(|t| {
        t.bury("PA/nodes/aaaaaaa1");
        t.root("PA", []);
    });
    for (what, next, want) in [
        (
            "linked by nothing",
            t.with(|t| lone(t, "PA/nodes/k3m9q2xa")),
            vec!["PA/nodes/k3m9q2xa orphan"],
        ),
        (
            "by conflicts",
            by_conflict,
            vec!["PA/nodes/k3m9q2xa orphan"],
        ),
        (
            "a cycle",
            cycle,
            vec!["PA/nodes/k3m9q2xa orphan", "PA/nodes/p8d2r7wc orphan"],
        ),
        (
            "by a project's root",
            from_project("PA/root"),
            vec!["user/nodes/k3m9q2xa orphan"],
        ),
        (
            "by a project's node",
            from_project("PA/nodes/aaaaaaa2"),
            vec!["user/nodes/k3m9q2xa orphan"],
        ),
        (
            "its parent gone",
            parent_gone,
            vec!["PA/nodes/aaaaaaa2 orphan"],
        ),
    ] {
        assert_eq!(found(&next), want, "{what}");
        assert_eq!(against(&t, &next), want, "{what}, with a base");
    }
}

#[test]
fn t18_the_plain_walk_agrees() {
    let mut rng = Rng::new(0x1801);
    let ids: Vec<String> = (0..5).map(|k| nth('a', k)).collect();
    let (mut none, mut some) = (0, 0);
    for case in 0..1_000 {
        let mut t = Files::default();
        let mut pick = |most: usize| {
            let mut links = rng.list(most, |rng| {
                let rel = if rng.below(4) == 0 {
                    Rel::Conflicts
                } else {
                    Rel::Open
                };
                link(rng.pick(&ids), rel)
            });
            let mut seen = Vec::new();
            links.retain(|link| {
                let new = !seen.contains(link);
                seen.push(link.clone());
                new
            });
            links
        };
        t.root("PA", []);
        let mut root = pick(4);
        root.retain(|link| link.rel == Rel::Open);
        t.join("PA/root", root);
        for id in &ids {
            let mut links = pick(3);
            links.retain(|link| link.to.as_str() != id);
            t.add(&format!("PA/nodes/{id}"), NodeFile { links, ..n(id) });
        }
        let got =
            MemoryChecker::new().check(&t.view(), None, &RedactionValues::default(), None, None);
        let want: Vec<_> = oracle::orphans(&t, "PA")
            .iter()
            .map(|id| format!("PA/nodes/{id} orphan"))
            .collect();
        *(if want.is_empty() {
            &mut none
        } else {
            &mut some
        }) += 1;
        assert_eq!(briefs(&got), want, "case {case}");
    }
    assert!(none > 100 && some > 200, "{none} {some}");
}

#[test]
fn t19_a_scope_with_nodes_and_no_root() {
    let three = base().with(|t| {
        t.add("PA/nodes/k3m9q2xa", n("PA three"));
        t.gone("PA/root");
    });
    assert_eq!(found(&three), ["PA/root rootMissing"]);
    let no_nodes = base().with(|t| {
        for file in ["PA/root", "PA/nodes/aaaaaaa1", "PA/nodes/aaaaaaa2"] {
            t.gone(file);
        }
    });
    assert_valid(&no_nodes);
    let mut only_root = Files::default();
    only_root.root("PA", []);
    assert_valid(&only_root);
}

#[test]
fn t20_titles_are_unique_per_scope() {
    let two = |one: &str, other: &str| {
        base().with(|t| {
            t.edit("PA/nodes/aaaaaaa1", |node| node.title = one.to_owned());
            t.edit("PA/nodes/aaaaaaa2", |node| node.title = other.to_owned());
        })
    };
    for (one, other) in [
        ("Use pnpm", "use PNPM"),
        ("Use pnpm", "\u{3000}Use pnpm\u{A0}"),
        ("\u{C9}COLE", "\u{E9}cole"),
    ] {
        let want = "PA/nodes/aaaaaaa1 duplicateTitle aaaaaaa1 aaaaaaa2";
        assert_eq!(found(&two(one, other)), [want], "{one:?} {other:?}");
    }
    assert_valid(&two("Use pnpm", "Use  pnpm"));
    assert_valid(&two("\u{E9}", "e\u{301}"));
    assert_valid(&two("Project memory", "root"));
    let title = |at: &str| {
        base().with(|t| {
            t.edit("PA/nodes/aaaaaaa2", |node| node.title = "Alike".to_owned());
            if at.contains("tombstones") {
                let gone = svapna_memory::Tombstone::for_node(&n("Alike"), deleted());
                t.tomb(at, gone);
            } else {
                t.edit(at, |node| node.title = "Alike".to_owned());
            }
        })
    };
    for at in [
        "user/nodes/vvvvvvv2",
        "PB/nodes/bbbbbbb1",
        "PA/bench/hhhhhhh1",
        "PA/tombstones/ggggggg1",
    ] {
        assert_valid(&title(at));
    }
}

#[test]
fn t28_what_a_benched_node_may_do() {
    let bench = |change: fn(&mut NodeFile)| base().with(|t| t.edit("PA/bench/hhhhhhh1", change));
    assert_valid(&bench(|node| node.links = opens([NOWHERE])));
    assert_valid(&bench(|node| node.links = conflicts([B1, GA])));
    assert_valid(&bench(|node| node.links = opens(["root"])));
    assert_valid(&bench(|node| node.title = "PA one".to_owned()));
    let large = bench(|node| node.body = format!("{}\n", "<".repeat(1_500)));
    let output = oracle::open(&large, Some("PA"), &large.node("PA/bench/hhhhhhh1"));
    assert!(output.len() > 9_000);
    assert_valid(&large);
    let many = base().with(|t| {
        for k in 0..500 {
            let id = nth('h', k);
            t.add(&format!("PA/bench/{id}"), n(&id));
        }
    });
    assert_valid(&many);
}

#[test]
fn t28_what_a_benched_node_may_not_do() {
    let twenty_one = || (0..21).map(|k| nth('n', k)).collect::<Vec<_>>();
    let bench =
        |change: &dyn Fn(&mut NodeFile)| base().with(|t| t.edit("PA/bench/hhhhhhh1", change));
    for (next, want) in [
        (
            bench(&|node| node.links = opens([HA])),
            "selfLink #0 ->hhhhhhh1",
        ),
        (
            bench(&|node| node.links = opens([A1, A1])),
            "duplicateLink #1 ->aaaaaaa1",
        ),
        (
            bench(&|node| node.title = "t".repeat(81)),
            "tooLong title 81>80",
        ),
        (
            bench(&|node| node.links = opens(twenty_one().iter().map(String::as_str))),
            "tooMany open 21>20",
        ),
        (bench(&|node| node.summary.clear()), "empty summary"),
        (
            bench(&|node| node.summary = "a\tb".to_owned()),
            "badCharacter summary U+0009@1",
        ),
        (
            bench(&|node| node.scope = svapna_memory::ScopeKind::User),
            "wrongScope",
        ),
        (
            bench(&|node| node.body = format!("{}\n", key_line("RSA PRIVATE KEY"))),
            "secret body private key",
        ),
        (
            bench(&|node| node.code_refs = vec![code_ref("../x")]),
            "badRefPath path #0",
        ),
    ] {
        assert_eq!(found(&next), [format!("PA/bench/hhhhhhh1 {want}")]);
    }
    let twice = base().with(|t| t.add("PA/bench/aaaaaaa1", n("Again")));
    let want = "PA/bench/aaaaaaa1 duplicateId PA/bench/aaaaaaa1 PA/nodes/aaaaaaa1";
    assert_eq!(found(&twice), [want]);
}
