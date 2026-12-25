//! The trees with nothing wrong that every case starts from.

use svapna_memory::{Kind, NodeFile, Timestamp, Tombstone};

use crate::build::*;
use crate::oracle::pad;

/// `user/nodes/` of [`base`]: the root links the first, which links the second.
pub const V1: &str = "vvvvvvv1";
pub const V2: &str = "vvvvvvv2";
/// PA's nodes, the same way, its benched node and its tombstone.
pub const A1: &str = "aaaaaaa1";
pub const A2: &str = "aaaaaaa2";
pub const HA: &str = "hhhhhhh1";
pub const GA: &str = "ggggggg1";
/// PB's node and its benched node.
pub const B1: &str = "bbbbbbb1";
pub const HB: &str = "hhhhhhh2";
/// The user's tombstone.
pub const GU: &str = "ggggggg2";

/// A small tree with every folder in use and no link from a project to the user's nodes.
pub fn base() -> Files {
    let mut t = Files::default();
    t.root("user", [V1]);
    let linked = |title: &str, to: &str| NodeFile {
        links: opens([to]),
        ..n(title)
    };
    t.add("user/nodes/vvvvvvv1", linked("User one", V2));
    t.add("user/nodes/vvvvvvv2", n("User two"));
    t.old_tomb("user/tombstones/ggggggg2");
    t.root("PA", [A1]);
    t.add("PA/nodes/aaaaaaa1", linked("PA one", A2));
    t.add("PA/nodes/aaaaaaa2", n("PA two"));
    t.add("PA/bench/hhhhhhh1", n("PA benched"));
    t.old_tomb("PA/tombstones/ggggggg1");
    t.root("PB", [B1]);
    t.add("PB/nodes/bbbbbbb1", n("PB one"));
    t.add("PB/bench/hhhhhhh2", n("PB benched"));
    t.root("PC", []);
    t
}

/// The smallest valid scope.
pub fn s_min() -> Files {
    let mut t = Files::default();
    t.root("PA", [N1]);
    t.add("PA/nodes/k3m9q2xa", fields("T", "S", "W"));
    t
}

/// Text with every special case the text rule allows.
pub const WRITING: [(&str, &str); 13] = [
    (
        "Persian with U+200C",
        "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}",
    ),
    ("Devanagari with U+200D", "\u{0915}\u{094D}\u{200D}\u{0937}"),
    (
        "a family",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}",
    ),
    ("a heart on fire", "\u{2764}\u{FE0F}\u{200D}\u{1F525}"),
    ("a rainbow flag", "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}"),
    ("a keycap", "1\u{FE0F}\u{20E3}"),
    ("a text telephone", "\u{260E}\u{FE0E}"),
    (
        "a name with an ideographic selector",
        "\u{845B}\u{E0100}\u{98FE}",
    ),
    ("Mongolian with a selector", "\u{1820}\u{180B}\u{1828}"),
    ("private use, U+E0B0", "\u{E0B0}"),
    ("private use, U+F8FF", "\u{F8FF}"),
    (
        "accents and quotes",
        "r\u{E9}sum\u{E9} \"quoted\" back\\slash",
    ),
    ("a joiner between accents", "\u{E9}\u{200D}\u{E9}"),
];

/// VT: the valid tree that uses every feature.
pub fn vt() -> Files {
    let mut t = Files::default();
    let writing: Vec<&str> = WRITING.iter().map(|(_, text)| *text).collect();
    let writing = writing.join(" ");

    t.root("user", ["vvvvvvv0"]);
    let index = NodeFile {
        kind: Kind::Index,
        links: opens([V1, V2]),
        ..n("NODE-TEXT-1 index")
    };
    t.add("user/nodes/vvvvvvv0", index);
    let first = NodeFile {
        kind: Kind::UserPreference,
        links: conflicts([V2]),
        evidence: vec![
            evidence("PA", "NODE-TEXT-2 seen in PA"),
            evidence("PB", "NODE-TEXT-3 seen in PB"),
        ],
        ..n("NODE-TEXT-4 one")
    };
    t.add("user/nodes/vvvvvvv1", first);
    t.add("user/nodes/vvvvvvv2", n("A shared title"));
    t.old_tomb("user/tombstones/ggggggg2");

    t.root("PA", [A1, V1]);
    let first = NodeFile {
        summary: "NODE-TEXT-5 a cycle".to_owned(),
        links: opens([A2, "aaaaaaa3", "aaaaaaa4"]),
        body: format!("# NODE-TEXT-6\n\n{writing}\n\n+++\nNODE-TEXT-7 after\n"),
        ..n(&writing.chars().take(80).collect::<String>())
    };
    t.add("PA/nodes/aaaaaaa1", first);
    let back = [opens([A1]), conflicts([V2])].concat();
    let second = NodeFile {
        links: back,
        pinned: true,
        protected: true,
        updated: Timestamp::parse("2026-12-19T10:00:00Z").expect("a time"),
        ..n("a SHARED title")
    };
    t.add("PA/nodes/aaaaaaa2", second);
    let mut code_refs = vec![
        code_ref("src"),
        named_ref("src/REF-TEXT-1.ts", "REF-TEXT-2", "main"),
        named_ref(
            "app/[id]/route.ts",
            "new Parser",
            "\u{6A5F}\u{80FD}/\u{4E00}",
        ),
    ];
    code_refs[0].commit = "ab".repeat(32);
    code_refs[2].symbol = None;
    code_refs.extend((3..10).map(|k| code_ref(&format!("src/REF-TEXT-{k}.rs"))));
    let pointer = NodeFile {
        kind: Kind::ProjectPointer,
        code_refs,
        ..n("NODE-TEXT-8 pointer")
    };
    t.add("PA/nodes/aaaaaaa3", pointer);
    let learned = NodeFile {
        author: dream(),
        evidence: vec![evidence("PA", "NODE-TEXT-9 seen")],
        ..n("NODE-TEXT-10 learned")
    };
    t.add("PA/nodes/aaaaaaa4", learned);
    let benched = NodeFile {
        links: opens([NOWHERE]),
        ..n("NODE-TEXT-11 benched")
    };
    t.add("PA/bench/hhhhhhh1", benched);
    t.old_tomb("PA/tombstones/ggggggg1");

    t.root("PB", [B1]);
    t.add("PB/nodes/bbbbbbb1", n("A shared title"));
    t.root("PC", []);
    t
}

/// A tree at every cap one file, one open output or one root can reach.
pub fn at_the_caps() -> Files {
    let mut t = Files::default();
    let long = |c: char, count: usize| c.to_string().repeat(count);
    let full_lines = |scope: &str, letter: char, count: usize, last: usize, t: &mut Files| {
        let ids: Vec<String> = (0..=count).map(|k| nth(letter, k)).collect();
        t.root(scope, ids.iter().map(String::as_str));
        for (k, id) in ids.iter().enumerate() {
            let title = format!("{id}{}", long('t', 72));
            let hint = if k == count { last } else { 160 };
            let node = fields(&title, &long('s', 200), &long('w', hint));
            t.add(&format!("{scope}/nodes/{id}"), node);
        }
    };
    full_lines("user", 'v', 3, 80, &mut t);
    t.join("user/nodes/v0000000", conflicts(["v0000001"]));
    pad(&mut t, None, "user/nodes/v0000001", 6_000);

    full_lines("PA", 'a', 6, 160, &mut t);
    let last = fields(&long('t', 80), &long('s', 100), &long('w', 100));
    t.add("PA/nodes/a0000007", last);
    t.join("PA/root", opens(["a0000007"]));
    let ids: Vec<String> = (0..30).map(|k| nth('n', k)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let hub = NodeFile {
        links: [
            opens(ids[..20].iter().copied()),
            conflicts(ids[20..].iter().copied()),
        ]
        .concat(),
        ..fields("hub", "s", "w")
    };
    t.add("PA/nodes/n000000h", hub);
    for id in &ids {
        t.add(&format!("PA/nodes/{id}"), fields(id, "s", "w"));
    }
    t.add("PA/nodes/n000000g", fields("rest", "s", "w"));
    t.join("PA/nodes/n000000g", opens(ids[20..].iter().copied()));
    t.join("PA/nodes/a0000000", opens(["n000000h", "n000000g"]));
    pad(&mut t, Some("PA"), "PA/nodes/n000000h", 6_000);
    let mut refs: Vec<_> = (0..10).map(|k| code_ref(&format!("src/{k}.rs"))).collect();
    refs[9] = named_ref(&long('p', 300), &long('y', 100), &long('b', 250));
    t.edit("PA/nodes/a0000001", |node| {
        node.code_refs = refs;
        node.evidence = vec![evidence("PA", &long('e', 300)); 5];
        node.author = svapna_memory::Author::Dream {
            model: Some(long('m', 80)),
            dream_logic: long('d', 80),
        };
        node.body = format!("{}\n", long('o', 2_999));
    });
    let gone = Tombstone {
        evidence: vec![evidence("PA", "").hash; 5],
        ..Tombstone::for_node(&n(&long('t', 80)), deleted())
    };
    t.tomb("PA/tombstones/ggggggg1", gone);
    t
}
