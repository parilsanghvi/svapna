//! The fixtures themselves, and the order and number of problems (T-M2-01 to 04).

use svapna_memory::{CheckHook, MemoryChecker, NodeFile, RedactionValues, Rel};

use crate::build::*;
use crate::judge::*;
use crate::nodes::Rng;
use crate::secrets::{RV1, RV4, all_values};
use crate::valid::*;

#[test]
fn t01_the_fixtures_are_valid() {
    for (what, tree) in [
        ("nothing", Files::default()),
        ("S-MIN", s_min()),
        ("the small tree", base()),
        ("VT", vt()),
        ("a tree at the caps", at_the_caps()),
    ] {
        assert_eq!(found(&tree), Vec::<String>::new(), "{what}");
        let all = all_values();
        let same = check(&tree, Some(&tree), &all);
        assert_eq!(briefs(&same), Vec::<String>::new(), "{what} against itself");
        let none = check(&tree, None, &all);
        assert_eq!(briefs(&none), Vec::<String>::new(), "{what} with values");
    }
}

fn five_wrong() -> Files {
    let mut t = Files::default();
    t.root("user", [N1]);
    let mut node = n(&"t".repeat(81));
    "a\tb".clone_into(&mut node.summary);
    node.immune = true;
    node.links = opens([N1]);
    t.add("user/nodes/k3m9q2xa", node);
    t.root("PA", [N2]);
    let mut node = n("PA two");
    node.code_refs = vec![code_ref("src/a.ts")];
    node.code_refs[0].commit = "a".repeat(39);
    t.add("PA/nodes/p8d2r7wc", node);
    t
}

#[test]
fn t02_by_path_then_by_rule() {
    let want = [
        "PA/nodes/p8d2r7wc badRefCommit commit #0",
        "user/nodes/k3m9q2xa selfLink #0 ->k3m9q2xa",
        "user/nodes/k3m9q2xa tooLong title 81>80",
        "user/nodes/k3m9q2xa badCharacter summary U+0009@1",
        "user/nodes/k3m9q2xa reservedField immune",
    ];
    assert_eq!(found(&five_wrong()), want);
}

#[test]
fn t02_within_one_rule_by_key_then_index() {
    let t = base();
    let long = t.with(|t| {
        t.edit("PA/nodes/aaaaaaa2", |node| {
            node.title = "t".repeat(81);
            node.summary = "s".repeat(201);
            node.open_when = "w".repeat(161);
        });
    });
    let want = [
        "PA/nodes/aaaaaaa2 tooLong title 81>80",
        "PA/nodes/aaaaaaa2 tooLong summary 201>200",
        "PA/nodes/aaaaaaa2 tooLong openWhen 161>160",
    ];
    assert_eq!(against(&t, &long), want);

    let foreign = t.with(|t| {
        t.edit("PA/nodes/aaaaaaa2", |node| {
            node.evidence = ["PB", "PA", "PB"].map(|p| evidence(p, "seen")).into();
        });
    });
    let want = [
        "PA/nodes/aaaaaaa2 foreignEvidence #0",
        "PA/nodes/aaaaaaa2 foreignEvidence #2",
    ];
    assert_eq!(against(&t, &foreign), want);

    let known = [("GITHUB_TOKEN", RV1), ("API_KEY", RV4)];
    let rows: [(&str, String, String, &[&str]); 3] = [
        (
            "one value in two fields",
            format!("a {RV1}"),
            format!("b {RV1}"),
            &["title GITHUB_TOKEN", "summary GITHUB_TOKEN"],
        ),
        (
            "one value twice in a field",
            "PA two".to_owned(),
            format!("{RV1} and {RV1}"),
            &["summary GITHUB_TOKEN"],
        ),
        (
            "two values in a field",
            "PA two".to_owned(),
            format!("{RV1} and {RV4}"),
            &["summary GITHUB_TOKEN", "summary API_KEY"],
        ),
    ];
    for (what, title, summary, want) in rows {
        let next = t.with(|t| {
            t.edit("PA/nodes/aaaaaaa2", |node| {
                (node.title, node.summary) = (title, summary);
            });
        });
        let want: Vec<String> = want
            .iter()
            .map(|rest| format!("PA/nodes/aaaaaaa2 secret {rest}"))
            .collect();
        assert_eq!(briefs(&check(&next, Some(&t), &known)), want, "{what}");
    }
    let items = t.with(|t| {
        t.edit("PA/nodes/aaaaaaa2", |node| {
            let snippets = [RV1.to_owned(), "seen".to_owned(), format!("{RV1} {RV1}")];
            node.evidence = snippets.iter().map(|text| evidence("PA", text)).collect();
        });
    });
    let want = [
        "PA/nodes/aaaaaaa2 secret snippet #0 GITHUB_TOKEN",
        "PA/nodes/aaaaaaa2 secret snippet #2 GITHUB_TOKEN",
    ];
    assert_eq!(briefs(&check(&items, Some(&t), &known)), want);
}

#[test]
fn t02_the_same_list_from_any_order() {
    let mut rng = Rng::new(0x0201);
    for case in 0..1_000 {
        let mut t = base();
        let ids = [A1, A2, B1, V1, V2, HA, NOWHERE];
        for at in [
            "PA/nodes/aaaaaaa1",
            "PA/nodes/aaaaaaa2",
            "PB/nodes/bbbbbbb1",
            "user/nodes/vvvvvvv2",
        ] {
            let (rel, to) = (*rng.pick(&[Rel::Open, Rel::Conflicts]), *rng.pick(&ids));
            t.edit(at, |node| {
                node.links.push(link(to, rel));
                node.immune = to == V1;
                node.title = if to == V2 {
                    "one".to_owned()
                } else {
                    node.title.clone()
                };
            });
        }
        let mut back = Files::default();
        let mut files: Vec<_> = t.0.clone().into_iter().collect();
        while !files.is_empty() {
            let (path, bytes) = files.swap_remove(rng.below(files.len()));
            back.0.insert(path, bytes);
        }
        let check = |t: &Files| {
            MemoryChecker::new().check(&t.view(), None, &RedactionValues::default(), None, None)
        };
        let first = check(&t);
        assert_eq!(first, check(&back), "case {case}");
        let paths: Vec<&str> = first.iter().map(|p| p.path.as_str()).collect();
        assert!(paths.is_sorted(), "case {case}: {paths:?}");
    }
}

#[test]
fn t03_a_hundred_problems_and_one_more() {
    for (count, more) in [(99, None), (100, None), (101, Some(1)), (350, Some(250))] {
        let mut t = Files::default();
        t.grow("PA", 'a', count);
        for k in 0..count {
            let at = format!("PA/nodes/{}", nth('a', k));
            t.edit(&at, |node| node.immune = true);
        }
        let mut want: Vec<String> = (0..count.min(100))
            .map(|k| format!("PA/nodes/{} reservedField immune", nth('a', k)))
            .collect();
        want.extend(more.map(|more| format!(" moreProblems {more}")));
        assert_eq!(found(&t), want, "{count} nodes");
    }
}

#[test]
fn t03_more_problems_than_are_held_at_once() {
    let mut t = Files::default();
    t.grow("PA", 'a', 500);
    for k in 0..500 {
        let at = format!("PA/nodes/{}", nth('a', k));
        t.edit(&at, |node| {
            node.immune = true;
            node.code_refs = vec![code_ref("../x"); 10];
        });
    }
    // One `reservedField`, ten `badRefPath` and nine `duplicateRef` each.
    let got = found(&t);
    assert_eq!(got.len(), 101);
    assert_eq!(got[100], " moreProblems 9900");
    let first = nth('a', 0);
    assert_eq!(got[0], format!("PA/nodes/{first} reservedField immune"));
    assert_eq!(got[1], format!("PA/nodes/{first} badRefPath path #0"));
    assert_eq!(got[19], format!("PA/nodes/{first} duplicateRef #9"));
    let last = nth('a', 4);
    assert_eq!(got[99], format!("PA/nodes/{last} duplicateRef #9"));
}

#[test]
fn t04_several_files_carry_the_first_path() {
    let t = base();
    let three = t.with(|t| {
        t.add("PA/nodes/k3m9q2xa", n("PA three"));
        t.join("PA/root", opens([N1]));
        t.add("PB/bench/k3m9q2xa", n("PB three"));
        t.old_tomb("user/tombstones/k3m9q2xa");
    });
    let want = "PA/nodes/k3m9q2xa duplicateId PA/nodes/k3m9q2xa PB/bench/k3m9q2xa user/tombstones/k3m9q2xa";
    assert_eq!(found(&three), [want]);

    let titles = t.with(|t| {
        for id in [N3, N1, N2] {
            let node: NodeFile = n("Three alike");
            t.add(&format!("user/nodes/{id}"), node);
        }
        t.join("user/root", opens([N3, N1, N2]));
    });
    let want = "user/nodes/k3m9q2xa duplicateTitle k3m9q2xa p8d2r7wc t5v6w7y8";
    assert_eq!(found(&titles), [want]);
}
