//! The fixed text of a dream's index, and the sizes the writer and the checker share (T-D3-82, 83).

use svapna_memory::{
    Author, CodeRef, Conflicts, Format, IndexText, Kind, Lengths, MemoryView, NodeFile, Rel,
    ScopeKind, Source, render_entry, render_open,
};

use crate::build::*;
use crate::mem::*;
use crate::nodes::{Rng, id, stamp};
use crate::oracle;

const NEW: &str = "PA/nodes/nx000001";

type Change = fn(&mut NodeFile);

/// MEM-D with this new index at the end of PA's root.
fn with_index(node: NodeFile) -> Files {
    mem_d().with(|t| {
        t.add(NEW, node);
        t.join("PA/root", opens(["nx000001"]));
    })
}

#[test]
fn t82_the_table() {
    for (kind, [first, second, summary, open_when]) in PL2 {
        for (more, title) in [(false, first), (true, second)] {
            let text = IndexText::of(kind, more).expect("a kind with an index");
            let got = (
                text.holds,
                text.title.as_str(),
                text.summary,
                text.open_when,
            );
            assert_eq!(got, (kind, title, summary, open_when));
            let at = stamp("2026-12-22T22:00:00Z");
            let project = ScopeKind::Project;
            let title = format!("{title} 2");
            let node = text.node(
                id("nx000001"),
                project,
                title.clone(),
                "1".to_owned(),
                at.clone(),
            );
            let want = NodeFile {
                id: id("nx000001"),
                scope: project,
                title,
                created: at.clone(),
                updated: at,
                ..heading(kind, more, Vec::new())
            };
            assert_eq!(node, want);
        }
    }
    assert_eq!(IndexText::of(Kind::Index, false), None);
    assert_eq!(IndexText::of(Kind::Index, true), None);
}

#[test]
fn t82_the_titles_a_dream_may_give() {
    for (kind, [first, second, ..]) in PL2 {
        for (more, title) in [(false, first), (true, second)] {
            for end in ["", " 2", " 3", " 10", " 21"] {
                let title = format!("{title}{end}");
                let node = NodeFile {
                    title: title.clone(),
                    ..heading(kind, more, opens(["pc000007"]))
                };
                let base = mem_d().with(|t| {
                    t.edit("PA/nodes/pxc00001", |node| {
                        "Renamed".clone_into(&mut node.title);
                    });
                });
                let next = base.with(|t| {
                    t.add(NEW, node);
                    t.join("PA/root", opens(["nx000001"]));
                });
                let dream = Some(svapna_memory::Action::Dream);
                assert_eq!(on(&base, &next, dream), NONE, "{title}");
            }
        }
    }
}

#[test]
fn t82_an_index_with_another_text() {
    let rows: [(&str, Change); 18] = [
        ("a title of its own", |node| {
            "Lessons".clone_into(&mut node.title);
        }),
        ("the title of another kind", |node| {
            "Where things are".clone_into(&mut node.title);
        }),
        ("small letters", |node| {
            "lessons learned".clone_into(&mut node.title);
        }),
        ("the number 1", |node| node.title.push_str(" 1")),
        ("the number 0", |node| node.title.push_str(" 0")),
        ("a number that starts with 0", |node| {
            node.title.push_str(" 02");
        }),
        ("a number with a sign", |node| node.title.push_str(" +2")),
        ("two spaces", |node| node.title.push_str("  2")),
        ("no space", |node| node.title.push('2')),
        ("a word after it", |node| node.title.push_str(" two")),
        ("two numbers", |node| node.title.push_str(" 2 3")),
        ("another summary", |node| node.summary.push('x')),
        ("the summary of another kind", |node| {
            "Rules and habits of this project.".clone_into(&mut node.summary);
        }),
        ("another hint", |node| node.open_when.push('x')),
        ("the hint of another kind", |node| {
            "planning a longer task".clone_into(&mut node.open_when);
        }),
        ("a body", |node| "Do as I say.\n".clone_into(&mut node.body)),
        ("a code reference", |node| {
            node.code_refs = vec![code_ref("src/one.ts")];
        }),
        ("another `holds`", |node| node.holds = Some(Kind::Behavior)),
    ];
    let good = heading(Kind::AiFailure, false, opens(["pc000007"]));
    assert_eq!(night(&with_index(good.clone())), NONE);
    for (what, change) in rows {
        let mut node = good.clone();
        change(&mut node);
        let next = with_index(node);
        assert_eq!(night(&next), [format!("{NEW} dreamWroteOther")], "{what}");
        assert_only_a_dream(what, mem_d(), &next);
    }
}

#[test]
fn t82_an_index_that_was_there_keeps_the_users_text() {
    let at = "PA/nodes/pxc00001";
    let base = mem_d().with(|t| {
        t.edit(at, |node| {
            "House rules".clone_into(&mut node.title);
            node.protected = true;
        });
    });
    let next = base.with(|t| t.join(at, opens(["pc000001"])));
    assert_eq!(on(&base, &next, Some(svapna_memory::Action::Dream)), NONE);
}

fn any_text(rng: &mut Rng, most: usize) -> String {
    let from = [
        "a",
        " ",
        "<",
        ">",
        "&",
        "\"",
        "\\",
        "\u{E9}",
        "\u{8A9E}",
        "\u{1F600}",
        "\u{202E}",
        "\t",
        "\n",
        "\u{200D}",
        "\u{FE0F}",
        "\\u003c",
        "word ",
    ];
    rng.list(most, |rng| *rng.pick(&from)).concat()
}

fn any_node(rng: &mut Rng) -> NodeFile {
    let code_refs = rng.list(3, |rng| CodeRef {
        path: any_text(rng, 6),
        symbol: rng.flag().then(|| any_text(rng, 6)),
        branch: rng.flag().then(|| any_text(rng, 6)),
        commit: "0c".repeat(20),
    });
    let mut body = any_text(rng, 30);
    body.truncate(body.trim_end_matches('\n').len());
    if !body.is_empty() {
        body.push('\n');
    }
    let kind = rng.pick(&PL2).0;
    NodeFile {
        code_refs,
        body,
        summary: any_text(rng, 12),
        open_when: any_text(rng, 12),
        ..dreamt(&any_text(rng, 12), kind, Source::UserTyped)
    }
}

/// The same as V2.4 would have it.
fn older(node: NodeFile) -> NodeFile {
    NodeFile {
        format: Format::One,
        kind: Kind::UserPreference,
        author: Author::User,
        evidence: Vec::new(),
        ..node
    }
}

#[test]
fn t83_the_sizes_are_those_of_the_text() {
    let mut rng = Rng::new(83);
    let ids: Vec<String> = (0..8).map(|n| nth('k', n)).collect();
    let users = ["v0000000", "v0000001", "v0000002"];
    let mut seen = [0; 4];
    let mut longer = 0;
    for case in 0..1_000 {
        let mut t = Files::default();
        let places = ids.iter().map(|id| format!("PA/nodes/{id}"));
        for at in places.chain(users.map(|id| format!("user/nodes/{id}"))) {
            let node = any_node(&mut rng);
            t.add(&at, if rng.flag() { older(node) } else { node });
        }
        let some = |rng: &mut Rng| -> Vec<&str> {
            let picked = ids[1..].iter().filter(|_| rng.below(6) == 0);
            picked.map(String::as_str).collect()
        };
        let mut links = [opens(some(&mut rng)), conflicts(some(&mut rng))].concat();
        let across = users.iter().filter(|_| rng.below(6) == 0);
        links.extend(conflicts(across.copied()));
        t.edit("PA/nodes/k0000000", |node| node.links.clone_from(&links));
        let node = t.node("PA/nodes/k0000000");
        let targets = |rel: Rel| {
            let to = links.iter().filter(move |link| link.rel == rel);
            to.map(|link| {
                let id = link.to.as_str();
                let scope = if id.starts_with('v') { "user" } else { "PA" };
                t.node(&format!("{scope}/nodes/{id}"))
            })
        };
        let opened = targets(Rel::Open).map(|node| Lengths::of(&node).entry);
        let open: usize = opened.sum();
        let each = targets(Rel::Conflicts);
        let each = each.map(|to| Conflicts::between(&node, &to, Lengths::of(&to).entry));
        let against = each.fold(Conflicts::default(), Conflicts::and);
        let len = Lengths::of(&node);
        assert_eq!(len.entry, render_entry(&node).len(), "case {case}");
        assert_eq!(len.entry, oracle::entry(&node).len(), "case {case}");
        let view = MemoryView::build(&t.view(), Some(&project_id("PA"))).expect("a view");
        let text = render_open(&view, &node);
        assert_eq!(len.open(open, against), text.len(), "case {case}");
        let own = oracle::open(&t, Some("PA"), &node);
        assert_eq!(len.open(open, against), own.len(), "case {case}");
        let bare = NodeFile {
            links: Vec::new(),
            ..node
        };
        assert_eq!(Lengths::of(&bare), len, "case {case}: links change no size");
        seen[usize::from(open > 0) * 2 + usize::from(!against.is_empty())] += 1;
        longer += usize::from(text.contains("\nMay conflict with (for this project,"));
    }
    assert!(longer > 100, "{longer} with the longer heading");
    assert!(seen.iter().all(|count| *count > 20), "{seen:?}");
}
