//! Field, count and scope limits (T-M2-29 to 33, 38).

use svapna_memory::{Author, NodeFile, Tombstone};

use crate::build::*;
use crate::judge::*;
use crate::nodes::{H2, id};
use crate::valid::*;

/// PA's second node with one thing changed.
fn a2(change: impl FnOnce(&mut NodeFile)) -> Files {
    base().with(|t| t.edit("PA/nodes/aaaaaaa2", change))
}

fn with_ref(change: impl FnOnce(&mut svapna_memory::CodeRef)) -> Files {
    let mut code_ref = code_ref("src/a.ts");
    change(&mut code_ref);
    a2(|node| node.code_refs = vec![code_ref])
}

pub fn by_dream(model: &str, logic: &str) -> Files {
    a2(|node| {
        node.author = Author::Dream {
            model: Some(model.to_owned()),
            dream_logic: logic.to_owned(),
        };
        node.evidence = vec![evidence("PA", "seen")];
    })
}

/// Every field that holds text; `gone` is a tombstone's title.
pub const FIELDS: [&str; 11] = [
    "title",
    "summary",
    "openWhen",
    "model",
    "dreamLogic",
    "snippet",
    "path",
    "symbol",
    "branch",
    "gone",
    "body",
];

/// A tree whose only text of note is this, in this field.
pub fn holding(field: &str, text: String) -> Files {
    match field {
        "title" => a2(|node| node.title = text),
        "summary" => a2(|node| node.summary = text),
        "openWhen" => a2(|node| node.open_when = text),
        "body" => a2(|node| node.body = text + "\n"),
        "path" => with_ref(|r| r.path = text),
        "symbol" => with_ref(|r| r.symbol = Some(text)),
        "branch" => with_ref(|r| r.branch = Some(text)),
        "snippet" => a2(|node| node.evidence = vec![evidence("PA", &text)]),
        "model" => by_dream(&text, "1"),
        "dreamLogic" => by_dream("model-a", &text),
        _ => base().with(|t| {
            let gone = Tombstone::for_node(&n(&text), deleted());
            t.tomb("PA/tombstones/ggggggg1", gone);
        }),
    }
}

/// Where the problem of [`holding`] is, and its field and index.
pub fn place(field: &str) -> (&str, String) {
    let node = "PA/nodes/aaaaaaa2";
    match field {
        "gone" => ("PA/tombstones/ggggggg1", "title".to_owned()),
        "path" | "symbol" | "branch" | "snippet" => (node, format!("{field} #0")),
        _ => (node, field.to_owned()),
    }
}

#[test]
fn t29_every_field_at_its_limit_and_one_over() {
    for (field, limit) in [
        ("title", 80),
        ("summary", 200),
        ("openWhen", 160),
        ("path", 300),
        ("symbol", 100),
        ("branch", 250),
        ("model", 80),
        ("dreamLogic", 80),
        ("snippet", 300),
        ("gone", 80),
    ] {
        for c in ["x", "\u{8A9E}", "\u{1F600}"] {
            assert_valid(&holding(field, c.repeat(limit)));
            let (at, named) = place(field);
            let want = format!("{at} tooLong {named} {}>{limit}", limit + 1);
            assert_eq!(found(&holding(field, c.repeat(limit + 1))), [want]);
        }
    }
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let want = "PA/nodes/aaaaaaa2 tooLong title 560>80";
    assert_eq!(found(&holding("title", family.repeat(80))), [want]);
    assert_valid(&holding("title", "\"".repeat(80)));
}

#[test]
fn t30_the_body_counts_bytes() {
    let wide = "\u{8A9E}".repeat(999);
    for (body, over) in [
        (format!("{}\n", "x".repeat(2_999)), false),
        (format!("{wide}ab\n"), false),
        (format!("{wide}abc\n"), true),
        (String::new(), false),
    ] {
        let t = a2(|node| node.body = body);
        let want: &[&str] = if over {
            &["PA/nodes/aaaaaaa2 tooLong body 3001>3000"]
        } else {
            &[]
        };
        assert_eq!(found(&t), want);
    }
}

#[test]
fn t31_counts_per_node() {
    let mut t = Files::default();
    t.grow("PA", 'a', 40);
    let ids: Vec<String> = (20..40).map(|k| nth('a', k)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let extra = nth('a', 1);
    let twenty_one = [&ids[..], &[extra.as_str()]].concat();
    let at = format!("PA/nodes/{}", nth('a', 0));
    let set = |change: &dyn Fn(&mut NodeFile)| t.with(|t| t.edit(&at, change));

    assert_valid(&t);
    let one_over = set(&|node| node.links = opens(twenty_one.iter().copied()));
    assert_eq!(found(&one_over), [format!("{at} tooMany open 21>20")]);
    let both = |more: usize| {
        set(&|node| {
            node.links
                .extend(conflicts(twenty_one[..more].iter().copied()));
        })
    };
    assert_valid(&both(10));
    assert_eq!(found(&both(11)), [format!("{at} tooMany conflicts 11>10")]);

    let items = |count| set(&|node| node.evidence = vec![evidence("PA", "seen"); count]);
    assert_valid(&items(5));
    assert_eq!(found(&items(6)), [format!("{at} tooMany evidence 6>5")]);

    let refs = |count: usize| {
        let refs: Vec<_> = (0..count)
            .map(|k| code_ref(&format!("src/{k}.rs")))
            .collect();
        set(&|node| node.code_refs.clone_from(&refs))
    };
    assert_valid(&refs(10));
    assert_eq!(found(&refs(11)), [format!("{at} tooMany codeRefs 11>10")]);

    let root = t.with(|t| t.join("PA/root", opens([ids[0]])));
    assert_eq!(found(&root), ["PA/root tooMany open 21>20"]);

    let tomb = |count| {
        t.with(|t| {
            let mut gone = Tombstone::for_node(&n("gone"), deleted());
            gone.evidence = vec![crate::h::hash_of(H2); count];
            t.tomb("PA/tombstones/ggggggg1", gone);
        })
    };
    assert_valid(&tomb(5));
    let want = ["PA/tombstones/ggggggg1 tooMany evidence 6>5"];
    assert_eq!(found(&tomb(6)), want);
}

#[test]
fn t32_not_empty() {
    for field in [
        "title",
        "summary",
        "openWhen",
        "symbol",
        "snippet",
        "model",
        "dreamLogic",
    ] {
        for blank in ["", " ", "\u{3000}\u{3000}"] {
            let (at, named) = place(field);
            let want = format!("{at} empty {named}");
            let t = holding(field, blank.to_owned());
            assert_eq!(found(&t), [want], "{field} {blank:?}");
        }
    }
    assert_valid(&with_ref(|r| r.symbol = None));
    assert_valid(&a2(|node| node.body.clear()));
}

#[test]
fn t33_counts_per_scope() {
    let grown = |scope: &str, count: usize| {
        let mut t = base();
        t.0.retain(|path, _| *path.scope() != scope_of(scope));
        t.grow(scope, 'n', count);
        t
    };
    assert_valid(&grown("PA", 500));
    assert_eq!(found(&grown("PA", 501)), ["PA tooMany nodes 501>500"]);
    assert_valid(&grown("user", 200));
    assert_eq!(found(&grown("user", 201)), ["user tooMany nodes 201>200"]);
    let mut t = Files::default();
    for (scope, letter) in [("PA", 'a'), ("PB", 'b'), ("PC", 'c')] {
        t.grow(scope, letter, 500);
    }
    assert_valid(&t);
    let mut t = grown("PA", 500);
    for k in 0..100 {
        t.add(&format!("PA/bench/{}", nth('h', k)), n("benched"));
        t.old_tomb(&format!("PA/tombstones/{}", nth('g', k)));
    }
    assert_valid(&t);
}

#[test]
fn t38_the_largest_node_still_parses() {
    let wide = |count: usize| "\u{1F600}".repeat(count);
    let mut t = Files::default();
    t.grow("PA", 'a', 31);
    let ids: Vec<String> = (0..31).map(|k| nth('a', k)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let refs = (0..10).map(|k| svapna_memory::CodeRef {
        path: format!("{k}{}", wide(299)),
        symbol: Some(wide(100)),
        branch: Some(wide(250)),
        commit: "ab".repeat(32),
    });
    let largest = NodeFile {
        links: [
            opens(ids[..20].iter().copied()),
            conflicts(ids[20..30].iter().copied()),
        ]
        .concat(),
        code_refs: refs.collect(),
        author: Author::Dream {
            model: Some(wide(80)),
            dream_logic: wide(80),
        },
        evidence: vec![evidence("PA", &wide(300)); 5],
        body: format!("{}abc\n", wide(749)),
        ..fields(&wide(80), &wide(200), &wide(160))
    };
    t.add("PA/nodes/k3m9q2xa", largest);
    t.edit("PA/root", |root| root.links[19].to = id(N1));
    let bytes = t.0[&full("PA/nodes/k3m9q2xa")].len();
    assert!((40_000..42_500).contains(&bytes), "{bytes}");
    let got = found(&t);
    assert_eq!(codes(&got), ["openOutputTooLarge"], "{got:?}");
}
