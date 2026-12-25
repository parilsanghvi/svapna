//! What a file of format 2 may say of itself, in `nodes/` and in `bench/` (T-D3-08, 09, 13).

use svapna_memory::{Action, Author, Format, Kind, NodeFile, Source};

use crate::build::*;
use crate::judge::found;
use crate::mem::*;

const ID: &str = "zz000001";

/// One file, where it goes, and what is wrong with it.
struct Row {
    what: String,
    scope: &'static str,
    node: NodeFile,
    want: &'static [&'static str],
}

fn row(
    what: impl Into<String>,
    scope: &'static str,
    node: NodeFile,
    want: &'static [&'static str],
) -> Row {
    let what = what.into();
    Row {
        what,
        scope,
        node,
        want,
    }
}

/// Fails unless each file has exactly its problems, in `nodes/` and in `bench/`.
#[track_caller]
fn assert_rows(rows: &[Row]) {
    for folder in ["nodes", "bench"] {
        for row in rows {
            let at = format!("{}/{folder}/{ID}", row.scope);
            let mut t = Files::default();
            t.root(row.scope, (folder == "nodes").then_some(ID));
            t.add(&at, row.node.clone());
            let want: Vec<String> = row.want.iter().map(|end| format!("{at} {end}")).collect();
            assert_eq!(found(&t), want, "{} in {folder}", row.what);
        }
    }
}

fn typed(kind: Kind) -> NodeFile {
    dreamt("t", kind, Source::UserTyped)
}

fn holding(kind: Kind) -> NodeFile {
    index("t", kind, Vec::new())
}

fn pointer(source: Source) -> NodeFile {
    NodeFile {
        code_refs: vec![code_ref("src/one.ts")],
        ..dreamt("t", Kind::ProjectPointer, source)
    }
}

fn by_user(node: NodeFile) -> NodeFile {
    NodeFile {
        author: Author::User,
        ..node
    }
}

#[test]
fn t08_t13_the_user_scope() {
    let user = &["userScopeNeedsUser"][..];
    let neither = &["userScopeNeedsUser", "evidenceKind"][..];
    let points = &["userScopeNeedsUser", "evidenceKind", "codeRefOnUserNode"][..];
    let holds = &["holdsNotAllowed holds"][..];
    let mut rows = vec![
        row("a", "user", typed(Kind::UserPreference), &[]),
        row("a", "user", typed(Kind::Behavior), &[]),
        row("b", "user", holding(Kind::Behavior), &[]),
        row("b", "user", holding(Kind::UserPreference), &[]),
        row("d", "user", typed(Kind::ProjectConvention), user),
        row("d", "user", typed(Kind::AiFailure), user),
        row("d", "user", pointer(Source::UserTyped), points),
        row("g", "user", holding(Kind::ProjectConvention), holds),
        row("g", "user", holding(Kind::ProjectPointer), holds),
        row("g", "user", holding(Kind::AiFailure), holds),
    ];
    for source in [Source::UserReply, Source::UserPasted] {
        for kind in [Kind::Behavior, Kind::UserPreference] {
            let node = dreamt("t", kind, source);
            rows.push(row("c", "user", node.clone(), neither));
            rows.push(row("e", "user", by_user(node), &[]));
        }
    }
    for kind in [
        Kind::Index,
        Kind::UserPreference,
        Kind::ProjectConvention,
        Kind::ProjectPointer,
    ] {
        let format = Format::One;
        let node = NodeFile {
            format,
            ..typed(kind)
        };
        rows.push(row("f", "user", node, user));
    }
    assert_rows(&rows);
}

#[test]
fn t09_t13_evidence_for_each_kind() {
    let wrong_kind = &["evidenceKind"][..];
    let mut rows = Vec::new();
    for (kind, right) in [
        (Kind::UserPreference, &[Source::UserTyped][..]),
        (Kind::Behavior, &[Source::UserTyped]),
        (Kind::ProjectConvention, &[Source::UserTyped]),
        (Kind::AiFailure, &[Source::HarnessFact, Source::UserTyped]),
        (Kind::ProjectPointer, &[Source::Repo]),
    ] {
        let with = |evidence| {
            let base = if kind == Kind::ProjectPointer {
                pointer(Source::Repo)
            } else {
                typed(kind)
            };
            NodeFile { evidence, ..base }
        };
        for source in SOURCES {
            let want = if right.contains(&source) {
                &[]
            } else {
                wrong_kind
            };
            let what = format!("{kind:?} from {source:?}");
            rows.push(row(what, "PA", with(vec![from(source)]), want));
        }
        let mut wrong = SOURCES.into_iter().filter(|s| !right.contains(s)).map(from);
        let (one, two) = (wrong.next().expect("one"), wrong.next().expect("two"));
        let both = with(vec![one.clone(), two.clone()]);
        rows.push(row(format!("{kind:?}, two wrong"), "PA", both, wrong_kind));
        let mixed = with(vec![one, from(right[0]), two]);
        rows.push(row(format!("{kind:?}, one right"), "PA", mixed, &[]));
    }
    assert_eq!(rows.len(), 5 * 8);
    assert_rows(&rows);
}

fn nothing(node: NodeFile) -> NodeFile {
    NodeFile {
        evidence: Vec::new(),
        ..node
    }
}

fn stated(node: NodeFile) -> NodeFile {
    NodeFile {
        stated: true,
        ..node
    }
}

fn kept(node: NodeFile) -> NodeFile {
    NodeFile {
        protected: true,
        ..node
    }
}

fn immune(node: NodeFile) -> NodeFile {
    NodeFile {
        immune: true,
        ..node
    }
}

#[test]
fn t09_t13_stated_and_immune() {
    let bare = |source| dreamt("t", Kind::ProjectPointer, source);
    let fact = |kind| dreamt("t", kind, Source::HarnessFact);
    let missing = &["evidenceMissing"][..];
    let needs = &["statedNeedsUser stated"][..];
    let reserved = &["reservedField immune"][..];
    let kind = &["evidenceKind"][..];
    let old_index = NodeFile {
        format: Format::One,
        ..nothing(typed(Kind::Index))
    };
    let convention = Kind::ProjectConvention;
    let own = nothing(typed(Kind::UserPreference));
    assert_rows(&[
        row("a", "PA", bare(Source::Repo), kind),
        row("b", "PA", nothing(typed(Kind::Behavior)), missing),
        row("d", "PA", fact(Kind::Index), &[]),
        row("d, no evidence", "PA", old_index, missing),
        row("e", "PA", stated(typed(Kind::UserPreference)), &[]),
        row("f", "PA", stated(fact(Kind::AiFailure)), needs),
        row("h", "PA", immune(typed(convention)), reserved),
        row(
            "h, a user",
            "PA",
            immune(by_user(typed(convention))),
            reserved,
        ),
        row("j", "PA", stated(by_user(own)), &[]),
        row("k", "PA", kept(bare(Source::Repo)), &[]),
        row("l", "PA", kept(bare(Source::UserTyped)), kind),
    ]);
}

#[test]
fn t09_t13_holds() {
    let not = &["holdsNotAllowed holds"][..];
    let by_user = |kind| NodeFile {
        kind,
        ..by_user(holding(Kind::ProjectConvention))
    };
    let mut rows = vec![
        row("i, an index", "PA", by_user(Kind::Index), not),
        row("i, a preference", "PA", by_user(Kind::UserPreference), not),
    ];
    for kind in [
        Kind::UserPreference,
        Kind::Behavior,
        Kind::ProjectConvention,
        Kind::ProjectPointer,
        Kind::AiFailure,
    ] {
        rows.push(row(format!("c, {kind:?}"), "PA", holding(kind), &[]));
    }
    assert_rows(&rows);
}

#[test]
fn t09_holds_is_for_an_index() {
    for kind in [
        Kind::UserPreference,
        Kind::Behavior,
        Kind::ProjectConvention,
        Kind::ProjectPointer,
        Kind::AiFailure,
    ] {
        let at = format!("PA/nodes/{ID}");
        let mut t = Files::default();
        t.root("PA", [ID]);
        let node = NodeFile {
            kind,
            ..holding(Kind::ProjectConvention)
        };
        t.add(&at, node);
        let want = format!("{at} holdsNotAllowed holds");
        assert!(found(&t).contains(&want), "{kind:?}");
    }
}

#[test]
fn t09_holds_does_not_stand_in_for_evidence() {
    let node = NodeFile {
        kind: Kind::ProjectConvention,
        ..holding(Kind::ProjectConvention)
    };
    let want = &["evidenceMissing", "holdsNotAllowed holds"];
    assert_rows(&[row("g", "PA", node, want)]);
}

#[test]
fn t09_the_last_reference_of_a_pointer() {
    let at = "PA/nodes/ph000001";
    let bare = |protected| {
        mem_d().with(|t| {
            t.edit(at, |node| {
                node.code_refs.clear();
                node.protected = protected;
            });
        })
    };
    let edit = |next: &Files| on(mem_d(), next, Some(Action::Edit));
    assert_eq!(edit(&bare(true)), NONE);
    let kind = format!("{at} evidenceKind");
    assert_eq!(edit(&bare(false)), std::slice::from_ref(&kind));
    let text = format!("{at} dreamChangedText");
    assert_eq!(night(&bare(true)), std::slice::from_ref(&text));
    assert_eq!(night(&bare(false)), [kind, text]);
}

#[test]
fn t13_the_bench_is_left_out_of_what_nodes_share() {
    let next = mem_d().with(|t| {
        t.edit("PA/bench/pc000004", |node| {
            "pc1".clone_into(&mut node.title);
        });
        t.join("PA/bench/ph000003", conflicts([NOWHERE]));
    });
    assert_eq!(found(&next), NONE);
    assert_eq!(on(mem_d(), &next, Some(Action::Edit)), NONE);
}
