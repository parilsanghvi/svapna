//! The text of a memory as the model is sent it (T-M2-101 to 108).

use svapna_memory::{
    CheckHook, CodeRef, Kind, Link, MemoryChecker, MemoryView, NodeFile, RedactionValues, Rel,
    escape_line, estimate_tokens, render_entries, render_entry, render_open,
};

use crate::build::*;
use crate::judge::*;
use crate::nodes::{H1, PA, Rng, id};
use crate::oracle;
use crate::valid::*;

const ENTRIES: &str = include_str!("../golden/entries.txt");
const OPEN_FULL: &str = include_str!("../golden/open_full.txt");
const OPEN_BARE: &str = include_str!("../golden/open_bare.txt");

fn view_of(tree: &Files, project: Option<&str>) -> MemoryView {
    let project = project.map(project_id);
    MemoryView::build(&tree.view(), project.as_ref()).expect("a view")
}

/// What the renderer and the test's own renderer both say.
fn open_in(tree: &Files, project: Option<&str>, at: &str) -> String {
    let node = tree.node(at);
    let text = render_open(&view_of(tree, project), &node);
    assert_eq!(text, oracle::open(tree, project, &node), "{at}");
    text
}

/// A node given straight to the renderer.
fn alone(node: &NodeFile) -> String {
    render_open(&view_of(&Files::default(), None), node)
}

/// M3's fixture MEM.
fn mem() -> Files {
    let mut t = Files::default();
    let node = |text: [&str; 3], kind, links: Vec<Link>| NodeFile {
        kind,
        links,
        ..fields(text[0], text[1], text[2])
    };
    let prefer = Kind::UserPreference;
    t.root("user", ["7k2m9qxa", "p8d2r7wc"]);
    let text = [
        "Prefers small commits",
        "One change per commit, short messages.",
        "committing",
    ];
    t.add(
        "user/nodes/7k2m9qxa",
        node(text, prefer, opens(["t5v6w7y8"])),
    );
    let text = [
        "Plain words in docs",
        "Short sentences, no jargon.",
        "writing docs",
    ];
    t.add("user/nodes/p8d2r7wc", node(text, prefer, vec![]));
    let text = [
        "Commit message style",
        "Say why, not what.",
        "writing a commit message",
    ];
    t.add("user/nodes/t5v6w7y8", node(text, prefer, vec![]));

    let convention = Kind::ProjectConvention;
    t.root("PA", ["0d4vh8tr", "p8d2r7wc", "9c3t6fyz"]);
    let text = [
        "Snapshot tests need a flag",
        "Run the snapshot suite with UPDATE=0.",
        "a snapshot test fails",
    ];
    let commit = format!("3f9a1c0b77de{}", "0123456789ab".repeat(3)[..28].to_owned());
    let links = [opens(["5b1n0wqe"]), conflicts(["9c3t6fyz"])].concat();
    let full = NodeFile {
        code_refs: vec![
            CodeRef {
                commit: commit.clone(),
                ..named_ref("app/tests/snap.ts", "runSnapshots", "main")
            },
            CodeRef {
                commit,
                ..code_ref("docs/testing.md")
            },
        ],
        evidence: vec![evidence("PA", "NODE-TEXT-CANARY")],
        body: "Set UPDATE=0 && run `pnpm snap`.\n\nNever pass <update> in CI.\n".to_owned(),
        ..node(text, convention, links)
    };
    t.add("PA/nodes/0d4vh8tr", full);
    let text = [
        "Snapshot helpers",
        "Where the snapshot helpers live.",
        "changing a snapshot helper",
    ];
    t.add(
        "PA/nodes/5b1n0wqe",
        node(text, Kind::ProjectPointer, vec![]),
    );
    let text = [
        "Update snapshots freely",
        "Older advice: UPDATE=1 is fine locally.",
        "a snapshot test fails",
    ];
    t.add(
        "PA/nodes/9c3t6fyz",
        node(text, convention, opens(["k3m9q2xa"])),
    );
    let text = [
        "CI refuses new snapshots",
        "CI fails when a snapshot file changes.",
        "CI fails on snapshots",
    ];
    t.add(
        "PA/nodes/k3m9q2xa",
        node(text, convention, conflicts(["0d4vh8tr"])),
    );
    let canary = ["NODE-TEXT-CANARY", "s", "w"];
    t.add(
        "PA/bench/00000000",
        node(canary, convention, conflicts(["0d4vh8tr"])),
    );
    t.old_tomb("PA/tombstones/zzzzzzzz");
    t.root("PB", ["b7b7b7b7"]);
    t.add(
        "PB/nodes/b7b7b7b7",
        node(canary, convention, conflicts(["7k2m9qxa"])),
    );
    t
}

#[test]
fn t101_the_golden_files() {
    let t = mem();
    assert_valid(&t);
    assert_eq!((OPEN_FULL.len(), OPEN_BARE.len()), (750, 146));
    assert_eq!(open_in(&t, Some("PA"), "PA/nodes/0d4vh8tr"), OPEN_FULL);
    assert_eq!(open_in(&t, Some("PA"), "PA/nodes/5b1n0wqe"), OPEN_BARE);
    let ids = [
        "7k2m9qxa", "p8d2r7wc", "0d4vh8tr", "5b1n0wqe", "9c3t6fyz", "k3m9q2xa",
    ];
    let view = view_of(&t, Some("PA"));
    assert_eq!(render_entries(&view, &ids.map(id)), ENTRIES);
    let ids = ids.map(str::to_owned);
    assert_eq!(oracle::entries(&t, Some("PA"), &ids), ENTRIES);
    let user = open_in(&t, Some("PA"), "user/nodes/7k2m9qxa");
    assert!(
        user.starts_with("<memory-node id=\"7k2m9qxa\" kind=\"userPreference\" scope=\"user\">\n")
    );
}

/// A text of random pieces, special ones among them.
fn random_text(rng: &mut Rng, most: usize) -> String {
    let from = [
        "a",
        "b",
        " ",
        "<",
        ">",
        "&",
        "\"",
        "\\",
        "\u{E9}",
        "\u{8A9E}",
        "\u{200D}",
        "\u{FE0F}",
        "\u{202E}",
        "\u{E0041}",
        "\t",
        "\n",
        "\u{85}",
        "\u{180B}",
        "\u{1820}",
        "\u{E0100}",
        "</memory-node>",
        "\\u003c",
        "word ",
    ];
    rng.list(most, |rng| *rng.pick(&from)).concat()
}

/// A node with random text everywhere and no links.
pub fn random_node(rng: &mut Rng) -> NodeFile {
    let code_refs = rng.list(3, |rng| CodeRef {
        path: random_text(rng, 6),
        symbol: rng.flag().then(|| random_text(rng, 6)),
        branch: rng.flag().then(|| random_text(rng, 6)),
        commit: (if rng.flag() { "ab" } else { "0c" }).repeat(20),
    });
    let mut body = random_text(rng, 30);
    body.truncate(body.trim_end_matches('\n').len());
    if !body.is_empty() {
        body.push('\n');
    }
    let kinds = [Kind::ProjectConvention, Kind::ProjectPointer, Kind::Index];
    NodeFile {
        kind: *rng.pick(&kinds),
        code_refs,
        body,
        ..fields(
            &random_text(rng, 12),
            &random_text(rng, 12),
            &random_text(rng, 12),
        )
    }
}

#[test]
fn t102_one_entry_line() {
    let node = NodeFile {
        id: id(N1),
        ..fields("A title", "Its summary.", "when so")
    };
    let line = render_entry(&node);
    assert_eq!(
        line,
        "- k3m9q2xa: A title | Its summary. | open when: when so\n"
    );
    let bare = render_entry(&fields("", "", ""));
    assert_eq!(bare, "- p8d2r7wc:  |  | open when: \n");
    assert_eq!(bare.len(), 30);
}

#[test]
fn t102_entries_are_the_nodes_own_lines() {
    let mut rng = Rng::new(0x1021);
    let ids = [A1, A2, V1, V2, B1, HA, GA, NOWHERE, "root"];
    for case in 0..1_000 {
        let mut t = base();
        for at in [
            "PA/nodes/aaaaaaa1",
            "PA/nodes/aaaaaaa2",
            "user/nodes/vvvvvvv1",
        ] {
            t.add(at, random_node(&mut rng));
        }
        let list = rng.list(8, |rng| (*rng.pick(&ids)).to_owned());
        let nodes: Vec<_> = list.iter().map(|text| id(text)).collect();
        for project in [Some("PA"), None] {
            let text = render_entries(&view_of(&t, project), &nodes);
            assert_eq!(text, oracle::entries(&t, project, &list), "case {case}");
            let own = |id: &String| {
                let at = match (id.as_str(), project) {
                    (V1 | V2, _) => format!("user/nodes/{id}"),
                    (A1 | A2, Some(_)) => format!("PA/nodes/{id}"),
                    _ => return String::new(),
                };
                render_entry(&t.node(&at))
            };
            assert_eq!(
                text,
                list.iter().map(own).collect::<String>(),
                "case {case}"
            );
        }
    }
    let view = view_of(&base(), Some("PA"));
    assert_eq!(render_entries(&view, &[]), "");
}

#[test]
fn t102_a_roots_entries_are_what_is_measured() {
    let mut rng = Rng::new(0x1022);
    let (mut fits, mut over) = (0, 0);
    for case in 0..200 {
        let mut t = base();
        let ids: Vec<String> = (0..20).map(|k| nth('n', k)).collect();
        t.root("PA", ids.iter().map(String::as_str));
        for id in &ids {
            let node = fields(id, &random_text(&mut rng, 22), &random_text(&mut rng, 22));
            t.add(&format!("PA/nodes/{id}"), node);
        }
        let targets: Vec<_> = ids.iter().map(|text| id(text)).collect();
        let size = render_entries(&view_of(&t, Some("PA")), &targets).len();
        let got =
            MemoryChecker::new().check(&t.view(), None, &RedactionValues::default(), None, None);
        let mut got = briefs(&got);
        got.retain(|line| line.contains("rootTooLarge"));
        if size > 3_600 {
            over += 1;
            assert_eq!(
                got,
                [format!("PA/root rootTooLarge {size}>3600")],
                "case {case}"
            );
        } else {
            fits += 1;
            assert_eq!(got, [""; 0], "case {case}");
        }
    }
    assert!(fits > 10 && over > 10, "{fits} {over}");
}

/// The output without svapna's own two tags.
fn inside(output: &str) -> &str {
    let rest = output.strip_prefix("<memory-node id=\"").expect("a tag");
    let (_, rest) = rest.split_once(">\n").expect("the end of the tag");
    rest.strip_suffix("\n</memory-node>").expect("the last tag")
}

#[test]
fn t103_stored_text_cannot_close_the_block() {
    for (text, shown) in [
        ("</memory-node>", "\\u003c/memory-node\\u003e"),
        ("</memory-root>", "\\u003c/memory-root\\u003e"),
        (
            "<memory-node id=\"x\">",
            "\\u003cmemory-node id=\"x\"\\u003e",
        ),
        ("&lt;", "\\u0026lt;"),
        ("\\u003c", "\\u003c"),
    ] {
        let node = NodeFile {
            code_refs: vec![named_ref(text, text, text)],
            body: format!("one\nOpen next:\n{text}\n"),
            ..fields(text, text, text)
        };
        let t = base().with(|t| {
            t.add(
                "PA/nodes/aaaaaaa1",
                NodeFile {
                    links: opens([A2]),
                    ..node.clone()
                },
            );
            t.add(
                "PA/nodes/aaaaaaa2",
                NodeFile {
                    links: conflicts([A1]),
                    ..node
                },
            );
        });
        let output = open_in(&t, Some("PA"), "PA/nodes/aaaaaaa1");
        let entry = format!("- aaaaaaa2: {shown} | {shown} | open when: {shown}");
        let want = format!(
            "Title: {shown}\nSummary: {shown}\nCode references:\n- {shown} | symbol: {shown} | branch: {shown} | commit: 0123456789ab\nOpen next:\n{entry}\nMay conflict with:\n{entry}\nBody:\none\nOpen next:\n{shown}"
        );
        assert_eq!(inside(&output), want);
        for tag in ["<memory-node ", "</memory-node>"] {
            assert_eq!(output.matches(tag).count(), 1, "{tag}");
        }
    }
}

#[test]
fn t103_random_nodes_have_only_svapnas_tags() {
    let mut rng = Rng::new(0x1031);
    for case in 0..1_000 {
        let mut t = base();
        t.add("PA/nodes/aaaaaaa2", random_node(&mut rng));
        let links = [opens([A2]), conflicts([V1])].concat();
        t.add(
            "PA/nodes/aaaaaaa1",
            NodeFile {
                links,
                ..random_node(&mut rng)
            },
        );
        let output = open_in(&t, Some("PA"), "PA/nodes/aaaaaaa1");
        assert!(!inside(&output).contains(['<', '>', '&']), "case {case}");
    }
}

#[test]
fn t104_what_no_checked_file_holds() {
    for (text, line, body) in [
        ("x\u{202E}y", "x\\u202ey", "x\\u202ey"),
        ("x\u{7}y", "x\\u0007y", "x\\u0007y"),
        ("x\u{85}y", "x\\u0085y", "x\\u0085y"),
        ("x\u{200B}y", "x\\u200by", "x\\u200by"),
        ("x\ty", "x\\u0009y", "x\\u0009y"),
        ("x\ny", "x\\u000ay", "x\ny"),
        ("x\u{AD}y", "x\\u00ady", "x\\u00ady"),
        ("a\u{180D}", "a\\u180d", "a\\u180d"),
        ("\u{1820}\u{180D}", "\u{1820}\u{180D}", "\u{1820}\u{180D}"),
        ("x\u{E0041}", "x\\udb40\\udc41", "x\\udb40\\udc41"),
        ("x\u{10FFFF}", "x\\udbff\\udfff", "x\\udbff\\udfff"),
        ("a\u{200D}", "a\\u200d", "a\\u200d"),
        ("\u{E9}\u{200D}", "\u{E9}\u{200D}", "\u{E9}\u{200D}"),
        (
            "\u{E9}\u{200D}\u{200D}",
            "\u{E9}\u{200D}\\u200d",
            "\u{E9}\u{200D}\\u200d",
        ),
        (
            "\u{845B}\u{E0100}",
            "\u{845B}\u{E0100}",
            "\u{845B}\u{E0100}",
        ),
        ("a\u{E0100}", "a\\udb40\\udd00", "a\\udb40\\udd00"),
        (
            "\u{202E}\u{202E}\t",
            "\\u202e\\u202e\\u0009",
            "\\u202e\\u202e\\u0009",
        ),
    ] {
        let node = NodeFile {
            body: format!("{text}\n"),
            ..fields(text, "S", "W")
        };
        let want = format!("Title: {line}\nSummary: S\nBody:\n{body}");
        assert_eq!(inside(&alone(&node)), want, "{text:?}");
        let want = format!("- p8d2r7wc: {line} | S | open when: W\n");
        assert_eq!(render_entry(&node), want, "{text:?}");
        assert_eq!(escape_line(text), line, "{text:?}");
    }
}

#[test]
fn t104_no_line_has_a_hidden_character() {
    let mut rng = Rng::new(0x1041);
    for case in 0..2_000 {
        let wild = |rng: &mut Rng| {
            let most = *rng.pick(&[0x80, 0x3000, 0x11_0000]);
            u32::try_from(rng.below(most)).ok().and_then(char::from_u32)
        };
        let text: String = rng.list(12, wild).into_iter().flatten().collect();
        let line = escape_line(&text);
        assert_eq!(line, oracle::shown(&text, false), "case {case}: {text:?}");
        let hidden = |c: char| {
            c.is_control()
                || matches!(c, '<' | '>' | '&' | '\u{61C}' | '\u{200E}' | '\u{200F}')
                || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
                || matches!(c, '\u{E0000}'..='\u{E007F}')
        };
        assert!(!line.contains(hidden), "case {case}: {text:?}");
        assert_eq!(
            svapna_memory::check_text(&line, svapna_memory::TextKind::Line),
            Ok(())
        );
    }
}

#[test]
fn t105_what_never_appears() {
    let node = NodeFile {
        author: svapna_memory::Author::Dream {
            model: Some("MARK-model".to_owned()),
            dream_logic: "MARK-logic".to_owned(),
        },
        evidence: (0..5)
            .map(|k| evidence("PA", &format!("MARK-{k}")))
            .collect(),
        pinned: true,
        protected: true,
        code_refs: vec![code_ref("src/gone.ts")],
        created: svapna_memory::Timestamp::parse("2026-11-01T01:02:03Z").expect("a time"),
        updated: svapna_memory::Timestamp::parse("2026-11-02T01:02:03Z").expect("a time"),
        body: "The body.\n".to_owned(),
        ..fields("The title", "The summary", "The hint")
    };
    let t = base().with(|t| {
        t.edit(A2_AT, |old| {
            let (id, scope) = (old.id.clone(), old.scope);
            *old = NodeFile { id, scope, ..node };
        });
    });
    let output = open_in(&t, Some("PA"), A2_AT);
    let want = "<memory-node id=\"aaaaaaa2\" kind=\"projectConvention\" scope=\"project\">\nTitle: The title\nSummary: The summary\nCode references:\n- src/gone.ts | commit: 0123456789ab\nBody:\nThe body.\n</memory-node>";
    assert_eq!(output, want);
    let stale = ["stale", "outdated", "missing"];
    let hidden = [
        "MARK",
        H1,
        "2026",
        PA,
        "dream",
        "userTyped",
        "pinned",
        "protected",
        "The hint",
        COMMIT,
    ];
    for text in hidden.iter().chain(&stale) {
        assert!(!output.contains(text), "{text}");
    }
}

const A2_AT: &str = "PA/nodes/aaaaaaa2";

#[test]
fn t106_the_conflicts_list() {
    let [u1, u2, u3, u4] = ["m1111111", "m2222222", "m3333333", "m4444444"];
    let mut t = Files::default();
    let against = |to: &[&str], title: &str| NodeFile {
        links: conflicts(to.iter().copied()),
        ..fields(title, "s", "w")
    };
    t.root("user", [u1, u2, u3, u4]);
    t.add("user/nodes/m1111111", against(&[u3, u2], "one"));
    t.add("user/nodes/m2222222", against(&[u1], "two"));
    t.add("user/nodes/m3333333", against(&[], "three"));
    t.add("user/nodes/m4444444", against(&[u1], "four"));
    // PA's ids sort before the user's, PB's after them all but one.
    t.root("PA", ["b1111111", "b2222222"]);
    t.add("PA/nodes/b2222222", against(&[u1], "PA two"));
    t.add("PA/nodes/b1111111", against(&[u1], "PA one"));
    t.add("PA/bench/b3333333", against(&[u1], "PA benched"));
    t.root("PB", ["m3zzzzzz"]);
    t.add("PB/nodes/m3zzzzzz", against(&[u1], "PB one"));
    assert_valid(&t);
    let listed = |t: &Files, project: Option<&str>| -> Vec<String> {
        let output = open_in(t, project, "user/nodes/m1111111");
        let (_, list) = output.split_once("May conflict with:\n").expect("a list");
        let lines = list.lines().filter(|line| line.starts_with("- "));
        lines.map(|line| line[2..10].to_owned()).collect()
    };
    let in_pa = [u3, u2, "b1111111", "b2222222", u4];
    assert_eq!(listed(&t, Some("PA")), in_pa);
    assert_eq!(listed(&t, Some("PB")), [u3, u2, "m3zzzzzz", u4]);
    assert_eq!(listed(&t, None), [u3, u2, u4]);
    let without = t.with(|t| t.edit("PB/nodes/m3zzzzzz", |node| node.links.clear()));
    assert_eq!(
        open_in(&t, Some("PA"), "user/nodes/m1111111"),
        open_in(&without, Some("PA"), "user/nodes/m1111111"),
    );
}

#[test]
fn t107_the_view() {
    let t = base();
    let tree = t.view();
    let project = project_id("PA");
    let view = MemoryView::build(&tree, Some(&project)).expect("a view");
    let mut read = tree.take();
    read.sort_unstable();
    read.dedup();
    let nodes = [
        "PA/nodes/aaaaaaa1",
        "PA/nodes/aaaaaaa2",
        "user/nodes/vvvvvvv1",
        "user/nodes/vvvvvvv2",
    ];
    read.retain(|at| !at.ends_with("/root"));
    assert_eq!(read, nodes);
    for hidden in [B1, HA, HB, GA, GU, NOWHERE] {
        assert_eq!(render_entries(&view, &[id(hidden)]), "", "{hidden}");
    }
    assert_eq!(render_entries(&view, &[id(A1), id(V1)]).lines().count(), 2);
    let none = MemoryView::build(&t.view(), None).expect("a view");
    let both = [id(A1), id(V1)];
    assert_eq!(
        render_entries(&none, &both),
        render_entry(&t.node("user/nodes/vvvvvvv1"))
    );
}

#[test]
fn t107_a_failed_read_gives_no_view() {
    let t = base();
    for at in ["PA/nodes/aaaaaaa2", "user/nodes/vvvvvvv2"] {
        let failed = MemoryView::build(&t.view().failing(at), Some(&project_id("PA")));
        assert!(failed.is_err(), "{at}");
        let again = view_of(&t, Some("PA"));
        assert_eq!(render_entries(&again, &[id(A2), id(V2)]).lines().count(), 2);
    }
}

#[test]
fn t107_every_target_is_in_the_view() {
    for t in [base(), vt(), at_the_caps(), mem()] {
        assert_valid(&t);
        for scope in ["user", "PA", "PB", "PC"] {
            let project = (scope != "user").then_some(scope);
            let view = view_of(&t, project);
            let start = format!("{scope}/");
            for path in t.0.keys().map(|path| short(path.as_str())) {
                if !path.starts_with(&start)
                    || path.contains("/tombstones/")
                    || path.contains("/bench/")
                {
                    continue;
                }
                for link in &t.node(&path).links {
                    assert!(matches!(link.rel, Rel::Open | Rel::Conflicts));
                    let line = render_entries(&view, [&link.to]);
                    assert_eq!(line.lines().count(), 1, "{path} to {}", link.to);
                }
            }
        }
    }
}

#[test]
fn t108_the_token_estimate() {
    for (bytes, tokens) in [
        (0, 0),
        (1, 1),
        (3, 1),
        (4, 2),
        (1_800, 600),
        (3_600, 1_200),
        (6_000, 2_000),
        (6_001, 2_001),
    ] {
        assert_eq!(estimate_tokens(bytes), tokens, "{bytes} bytes");
    }
}
