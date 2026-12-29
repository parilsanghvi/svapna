//! Which code refs of a change are new, and what each result means (T-M2-61 to 63).

use std::time::Duration;

use svapna_memory::{Checkout, CodeRef, NodeFile, RefResult, RefResults, Resolver, Unchecked};

use crate::build::*;
use crate::fake::*;
use crate::h::within;
use crate::judge::*;
use crate::lab::diff;
use crate::rows::KNOWN;
use crate::secrets::{RV1, RV7, key_line};
use crate::valid::*;

const NONE: [&str; 0] = [];
const A1_AT: &str = "PA/nodes/aaaaaaa1";
const A2_AT: &str = "PA/nodes/aaaaaaa2";
const B1_AT: &str = "PB/nodes/bbbbbbb1";

/// Every cause GR6 names.
const CAUSES: [Unchecked; 11] = [
    Unchecked::NoCheckout,
    Unchecked::Mismatched,
    Unchecked::NotGit,
    Unchecked::GitMissing,
    Unchecked::GitTooOld,
    Unchecked::TimedOut,
    Unchecked::Cancelled,
    Unchecked::PartialClone,
    Unchecked::NotLocal,
    Unchecked::Invalid,
    Unchecked::GitFailed,
];

fn r(n: usize) -> CodeRef {
    named_ref(&format!("src/REF-TEXT-{n}.ts"), "run", "main")
}

fn having(at: &str, refs: Vec<CodeRef>) -> Files {
    base().with(|t| t.edit(at, |node| node.code_refs = refs))
}

fn stored() -> Files {
    having(A2_AT, vec![r(1), r(2)])
}

/// What `new_refs` names for a change, by the project's short name.
fn named(old: &Files, new: &Files, known: Values<'_>) -> Vec<(String, CodeRef)> {
    let refs = svapna_memory::new_refs(&diff(old, new), &old.view(), &values(known), None);
    let name = |project: String| {
        let names = ["PA", "PB", "PC"];
        let name = names.iter().find(|n| project_id(n).as_str() == project);
        (*name.expect("a fixture project")).to_owned()
    };
    refs.into_iter()
        .map(|(project, code_ref)| (name(project.as_str().to_owned()), code_ref))
        .collect()
}

/// What the checker says of a change nobody checked the refs of.
fn unchecked(old: &Files, new: &Files) -> Vec<String> {
    briefs(&check_with(new, Some(old), KNOWN, None))
}

/// Fails unless a change of the stored node to `refs` makes new just those at these places.
#[track_caller]
fn assert_new(what: &str, refs: &[CodeRef], places: &[usize]) {
    let old = stored();
    let new = old.with(|t| {
        t.edit(A2_AT, |node| {
            node.title.push('x');
            refs.clone_into(&mut node.code_refs);
        });
    });
    let want: Vec<_> = places
        .iter()
        .map(|n| ("PA".to_owned(), refs[*n].clone()))
        .collect();
    assert_eq!(named(&old, &new, KNOWN), want, "{what}");
    let line = |n: &usize| format!("{A2_AT} codeRefNotFound #{n} neverChecked");
    let want: Vec<_> = places.iter().map(line).collect();
    assert_eq!(unchecked(&old, &new), want, "{what}");
}

#[test]
fn t61_which_refs_of_a_node_are_new() {
    let commit = |n| CodeRef {
        commit: "ab".repeat(20),
        ..r(n)
    };
    let plain = CodeRef {
        symbol: None,
        ..r(1)
    };
    let detached = CodeRef {
        branch: None,
        ..r(1)
    };
    assert_new("reordered", &[r(2), r(1)], &[]);
    assert_new("the title alone", &[r(1), r(2)], &[]);
    assert_new("one fewer", &[r(2)], &[]);
    assert_new("another commit", &[commit(1), r(2)], &[0]);
    assert_new("no symbol now", &[r(2), plain.clone()], &[1]);
    assert_new("no branch now", &[detached, r(2)], &[0]);
    assert_new("one more", &[r(1), r(3), r(2)], &[1]);

    let old = having(A2_AT, vec![plain]);
    let new = having(A2_AT, vec![r(1)]);
    let want = [("PA".to_owned(), r(1))];
    assert_eq!(named(&old, &new, KNOWN), want, "a symbol now");
    let want = [format!("{A2_AT} codeRefNotFound #0 neverChecked")];
    assert_eq!(unchecked(&old, &new), want);
}

#[test]
fn t61_refs_that_move_with_their_node() {
    let old = stored();
    let copied = old.with(|t| t.edit(A1_AT, |node| node.code_refs = vec![r(1)]));
    assert_eq!(named(&old, &copied, KNOWN), [("PA".to_owned(), r(1))]);
    let want = [format!("{A1_AT} codeRefNotFound #0 neverChecked")];
    assert_eq!(unchecked(&old, &copied), want);

    let benched = base().with(|t| {
        t.edit("PA/bench/hhhhhhh1", |node| {
            node.code_refs = vec![r(1), r(2)];
        });
    });
    let back = benched.with(|t| {
        let node = t.node("PA/bench/hhhhhhh1");
        t.gone("PA/bench/hhhhhhh1");
        t.add("PA/nodes/hhhhhhh1", node);
        t.join(A2_AT, opens([HA]));
    });
    assert_eq!(named(&benched, &back, KNOWN), []);
    assert_eq!(unchecked(&benched, &back), NONE);

    let to_bench = old.with(|t| {
        let mut node = t.node(A2_AT);
        node.code_refs.push(r(3));
        t.gone(A2_AT);
        t.unlink(A2);
        t.add("PA/bench/aaaaaaa2", node);
    });
    assert_eq!(named(&old, &to_bench, KNOWN), []);
    assert_eq!(unchecked(&old, &to_bench), NONE);

    let kept = old.node(A2_AT);
    let buried = old.with(|t| {
        t.bury(A2_AT);
        t.unlink(A2);
    });
    let restored = buried.with(|t| {
        t.gone("PA/tombstones/aaaaaaa2");
        t.add(A2_AT, kept);
        t.join(A1_AT, opens([A2]));
    });
    let want = [1, 2].map(|n| ("PA".to_owned(), r(n)));
    assert_eq!(named(&buried, &restored, KNOWN), want);
    let want = [0, 1].map(|n| format!("{A2_AT} codeRefNotFound #{n} neverChecked"));
    assert_eq!(unchecked(&buried, &restored), want);
}

#[test]
fn t61_each_new_ref_once_for_a_project() {
    let old = base();
    let new = old.with(|t| {
        for at in [A1_AT, A2_AT, B1_AT] {
            t.edit(at, |node| node.code_refs = vec![r(1)]);
        }
    });
    let want = ["PA", "PB"].map(|project| (project.to_owned(), r(1)));
    assert_eq!(named(&old, &new, KNOWN), want);
    let want = [A1_AT, A2_AT, B1_AT].map(|at| format!("{at} codeRefNotFound #0 neverChecked"));
    assert_eq!(unchecked(&old, &new), want);
}

#[test]
fn t62_only_a_ref_that_is_there_passes() {
    let (old, new) = (base(), having(A2_AT, vec![r(1)]));
    let touched = new.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    let mut results = vec![
        RefResult::Present,
        RefResult::CommitMissing,
        RefResult::PathMissing,
        RefResult::SymbolOnFolder,
        RefResult::SymbolMissing,
    ];
    results.extend(CAUSES.map(RefResult::Unchecked));
    for result in results {
        let mut refs = RefResults::default();
        refs.insert(project_id("PA"), r(1), result);
        let got = check_with(&new, Some(&old), &[], Some(&refs));
        if result == RefResult::Present {
            assert_eq!(got, []);
        } else {
            let want = [format!("{A2_AT} codeRefNotFound #0 {result:?}")];
            assert_eq!(briefs(&got), want);
        }
        let got = check_with(&touched, Some(&new), &[], Some(&refs));
        assert_eq!(got, [], "untouched, {result:?}");
        assert_eq!(check_with(&new, None, &[], Some(&refs)), [], "no base");
    }
}

#[test]
fn t62_a_result_for_another_ref_does_not_count() {
    let (old, new) = (base(), having(A2_AT, vec![r(1)]));
    let other_branch = CodeRef {
        branch: Some("other".to_owned()),
        ..r(1)
    };
    let one = |project: &str, code_ref| {
        let mut refs = RefResults::default();
        refs.insert(project_id(project), code_ref, RefResult::Present);
        refs
    };
    let rows = [
        ("no entry", Some(RefResults::default())),
        ("another project's", Some(one("PB", r(1)))),
        ("another branch's", Some(one("PA", other_branch))),
        ("no results", None),
    ];
    for (what, refs) in rows {
        let got = check_with(&new, Some(&old), &[], refs.as_ref());
        let want = [format!("{A2_AT} codeRefNotFound #0 neverChecked")];
        assert_eq!(briefs(&got), want, "{what}");
        let touched = new.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
        let got = check_with(&touched, Some(&new), &[], refs.as_ref());
        assert_eq!(got, [], "untouched, {what}");
    }
}

#[test]
fn t63_a_ref_another_rule_refuses() {
    let with = |change: fn(&mut CodeRef)| {
        let mut code_ref = r(1);
        change(&mut code_ref);
        having(A2_AT, vec![code_ref])
    };
    let rows = [
        (
            with(|r| "../x".clone_into(&mut r.path)),
            "badRefPath path #0",
        ),
        (with(|r| r.commit.truncate(39)), "badRefCommit commit #0"),
        (
            with(|r| r.branch = Some("-x".to_owned())),
            "badRefBranch branch #0",
        ),
        (
            with(|r| r.symbol = Some("a\tb".to_owned())),
            "badCharacter symbol #0 U+0009@1",
        ),
        (
            with(|r| r.path = "p".repeat(301)),
            "tooLong path #0 301>300",
        ),
        (with(|r| r.symbol = Some(String::new())), "empty symbol #0"),
        (
            with(|r| ".env".clone_into(&mut r.path)),
            "secretRefPath path #0",
        ),
    ];
    for (new, want) in rows {
        assert_eq!(named(&base(), &new, &[]), [], "{want}");
        let got = briefs(&check_with(&new, Some(&base()), &[], None));
        assert_eq!(got, [format!("{A2_AT} {want}")]);
    }
    let user = having("user/nodes/vvvvvvv2", vec![r(1)]);
    assert_eq!(named(&base(), &user, &[]), []);
    let want = ["user/nodes/vvvvvvv2 codeRefOnUserNode"];
    assert_eq!(briefs(&check_with(&user, Some(&base()), &[], None)), want);

    let twice = having(A2_AT, vec![r(1), r(1)]);
    assert_eq!(named(&base(), &twice, &[]), [("PA".to_owned(), r(1))]);
    let refs = gathered(&twice);
    let got = briefs(&check_with(&twice, Some(&base()), &[], Some(&refs)));
    assert_eq!(codes(&got), ["duplicateRef"], "{got:?}");

    let many = having(A2_AT, (0..11).map(r).collect());
    assert_eq!(named(&base(), &many, &[]), []);
    let got = briefs(&check_with(&many, Some(&base()), &[], None));
    assert_eq!(codes(&got), ["tooMany"], "{got:?}");
}

/// Refs that hold a secret, each with the field and the name it is refused by.
fn secret_refs() -> Vec<(CodeRef, String)> {
    let key = key_line("PRIVATE KEY");
    let mut all = Vec::new();
    for (text, name) in [(RV1, "GITHUB_TOKEN"), (&*key, "private key")] {
        let named = |field: &str| format!("{field} #0 {name}");
        for symbol in [text.to_owned(), format!("a {text} b")] {
            let code_ref = CodeRef {
                symbol: Some(symbol),
                ..r(1)
            };
            all.push((code_ref, named("symbol")));
        }
        let path = format!("src/{text}.ts");
        all.push((CodeRef { path, ..r(1) }, named("path")));
    }
    let branch = Some(format!("fix/{RV1}"));
    all.push((
        CodeRef { branch, ..r(1) },
        "branch #0 GITHUB_TOKEN".to_owned(),
    ));
    let commit = RV7.to_owned();
    all.push((CodeRef { commit, ..r(1) }, "commit #0 CI_TOKEN".to_owned()));
    all
}

#[test]
fn t63_a_secret_never_reaches_git() {
    let known = [("GITHUB_TOKEN", RV1), ("CI_TOKEN", RV7)];
    let key = key_line("PRIVATE KEY");
    let (_lab, checkout) = folder("m2-secret-ref");
    let good = code_ref("src/a.ts");
    let old = base();
    for (bad, want) in secret_refs() {
        for refs in [vec![bad.clone()], vec![bad.clone(), good.clone()]] {
            let new = having(A2_AT, refs.clone());
            let named =
                svapna_memory::new_refs(&diff(&old, &new), &old.view(), &values(&known), None);
            let named: Vec<_> = named.into_iter().map(|(_, code_ref)| code_ref).collect();
            assert_eq!(named, refs[1..], "{want}");
            let mut world = World::default();
            world.commit(COMMIT, &[("src/a.ts", file("run"))]);
            let fake = Fake::new(world);
            let results = Resolver::new(fake.clone()).check_at_commit(
                &project_id("PA"),
                &checkout,
                &named,
                within(10_000),
                &Flag::default(),
            );
            let calls = fake.take();
            assert_eq!(calls.is_empty(), refs.len() == 1, "{want}");
            for call in &calls {
                for secret in [RV1, RV7, &*key] {
                    assert!(!call.holds(secret), "{want}: {:?}", call.form);
                }
            }
            let got = briefs(&check_with(&new, Some(&old), &known, Some(&results)));
            assert_eq!(got, [format!("{A2_AT} secret {want}")]);
        }
    }
}

#[test]
fn t63_nothing_named_starts_nothing() {
    let fake = Fake::new(World::default());
    let resolver = Resolver::new(fake.clone());
    let nowhere = Checkout::At("no folder".into());
    let start = std::time::Instant::now();
    let got = resolver.check_at_commit(
        &project_id("PA"),
        &nowhere,
        &[],
        within(10_000),
        &Flag::default(),
    );
    assert_eq!(got, RefResults::default());
    let node = NodeFile { ..n("No refs") };
    let states = resolver.check_node(
        &project_id("PA"),
        &nowhere,
        memory_commit(1),
        &node,
        &Flag::default(),
    );
    assert_eq!(states, []);
    assert_eq!(fake.take().len(), 0);
    assert!(start.elapsed() < Duration::from_secs(5));
}
