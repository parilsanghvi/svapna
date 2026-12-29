//! What the node and tombstone formats write and accept (T-M1-36, 37, 38, 46, 48, 53).

use std::cell::Cell;
use std::collections::BTreeSet;

use svapna_memory::{
    Author, CodeRef, Date, DeleteReason, Evidence, Format, Hash, Kind, Limit, Link, MemoryError,
    MemoryPath, NodeFile, NodeId, PathKind, Rel, ScopeKind, Source, Timestamp, Tombstone, new_root,
};
use svapna_store::ProjectId;

use crate::h::{Lab, far};
use crate::nodes::*;

const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

#[test]
fn t36_golden_bytes_and_values() {
    for (what, path, value, gold) in [
        ("N-FULL", n_full_path(), n_full(), N_FULL),
        ("N-MIN", n_min_path(), n_min(), N_MIN),
        ("N-DREAM", n_dream_path(), n_dream(), N_DREAM),
    ] {
        let bytes = value.to_bytes(&path).expect(what);
        assert_eq!(String::from_utf8(bytes).expect("utf-8"), gold, "{what}");
        let read = NodeFile::parse(&path, gold.as_bytes()).expect(what);
        assert_eq!(read, value, "{what}");
        assert!(gold.starts_with("+++\nv = 1\nid = "), "{what}");
    }
    let bytes = ts_1().to_bytes(&ts_1_path()).expect("TS-1");
    assert_eq!(String::from_utf8(bytes).expect("utf-8"), TS_1);
    let read = Tombstone::parse(&ts_1_path(), TS_1.as_bytes()).expect("TS-1");
    assert_eq!(read, ts_1());
    for (scope, gold) in [
        (ScopeKind::User, ROOT_USER),
        (ScopeKind::Project, ROOT_PROJECT),
    ] {
        let bytes = new_root(scope, t0());
        assert_eq!(String::from_utf8(bytes).expect("utf-8"), gold);
    }
}

/// Text with every kind of character F7 treats in its own way.
fn any_text(rng: &mut Rng) -> String {
    let n = rng.below(24);
    (0..n)
        .map(|_| match rng.below(7) {
            0 => char::from_u32(u32::try_from(rng.below(0x20)).expect("small")).expect("C0"),
            1 => char::from_u32(u32::try_from(0x7f + rng.below(0x21)).expect("small")).expect("C1"),
            2 => *rng.pick(&['"', '\\', '#', '=', '[', ']', '{', '}', ',', '\'', '+']),
            3 => *rng.pick(&['é', '漢', '\u{2028}', '\u{202e}', '\u{200d}', '\u{feff}']),
            4 => *rng.pick(&['😀', '\u{10ffff}', '\u{1f468}']),
            _ => char::from(b' ' + u8::try_from(rng.below(95)).expect("small")),
        })
        .collect()
}

fn any_id(rng: &mut Rng) -> NodeId {
    let text: String = (0..8).map(|_| char::from(*rng.pick(CROCKFORD))).collect();
    id(&text)
}

fn any_hash(rng: &mut Rng) -> Hash {
    Hash::of(&[&rng.bytes(8)])
}

fn any_time(rng: &mut Rng) -> Timestamp {
    stamp(&format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        1970 + rng.below(8000),
        1 + rng.below(12),
        1 + rng.below(28),
        rng.below(24),
        rng.below(60),
        rng.below(60)
    ))
}

fn any_body(rng: &mut Rng) -> String {
    let lines: Vec<String> = rng.list(4, |rng| any_text(rng).replace(['\r', '\n'], " "));
    let text = lines.join("\n");
    let text = text.trim_end_matches('\n');
    if text.is_empty() || text == "+++" || text.starts_with("+++\n") {
        String::new()
    } else {
        format!("{text}\n")
    }
}

fn any_node(rng: &mut Rng) -> NodeFile {
    let project = |rng: &mut Rng| ProjectId::parse(rng.pick(&[PA, PB])).expect("project id");
    NodeFile {
        format: Format::One,
        id: any_id(rng),
        title: any_text(rng),
        kind: *rng.pick(&[
            Kind::Index,
            Kind::UserPreference,
            Kind::ProjectConvention,
            Kind::ProjectPointer,
        ]),
        scope: *rng.pick(&[ScopeKind::User, ScopeKind::Project]),
        summary: any_text(rng),
        open_when: any_text(rng),
        links: rng.list(3, |rng| Link {
            to: any_id(rng),
            rel: *rng.pick(&[Rel::Open, Rel::Conflicts]),
        }),
        code_refs: rng.list(3, |rng| CodeRef {
            path: any_text(rng),
            symbol: rng.flag().then(|| any_text(rng)),
            branch: rng.flag().then(|| any_text(rng)),
            commit: any_text(rng),
        }),
        pinned: rng.flag(),
        protected: rng.flag(),
        immune: rng.flag(),
        stated: false,
        holds: None,
        author: if rng.flag() {
            Author::User
        } else {
            Author::Dream {
                model: Some(any_text(rng)),
                dream_logic: any_text(rng),
            }
        },
        created: any_time(rng),
        updated: any_time(rng),
        evidence: rng.list(3, |rng| Evidence {
            date: Date::parse(&any_time(rng).as_str()[..10]).expect("date"),
            hash: any_hash(rng),
            source: *rng.pick(&[
                Source::UserTyped,
                Source::UserPasted,
                Source::Repo,
                Source::ToolOutput,
            ]),
            project: project(rng),
            snippet: any_text(rng),
            question: None,
        }),
        body: any_body(rng),
    }
}

/// One small random change to a file's bytes.
fn damaged(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let at = rng.below(out.len());
    match rng.below(4) {
        0 => out[at] = *rng.pick(b"\n\r \t\"\\,+#=[]{}0129afz\x00\x7f\xc3\xff"),
        1 => {
            out.remove(at);
        }
        2 => out.insert(at, *rng.pick(b"\n\r \t\"\\,+#=0129afz\x00")),
        _ => {
            let end = (at + rng.below(40)).min(out.len());
            let piece = out[at..end].to_vec();
            out.splice(at..at, piece);
        }
    }
    out
}

#[test]
fn t37_round_trip_is_identity() {
    let mut rng = Rng::new(37);
    let mut still_accepted = 0;
    for n in 0..1000 {
        let node = any_node(&mut rng);
        let at = MemoryPath::node(crate::nodes::project(PA), node.id.clone());
        let bytes = node.to_bytes(&at).expect("a valid node");
        assert_eq!(NodeFile::parse(&at, &bytes).expect("parses"), node, "{n}");
        let tombstone = Tombstone {
            id: any_id(&mut rng),
            title: any_text(&mut rng),
            told: None,
            digest: any_hash(&mut rng),
            evidence: rng.list(4, any_hash),
            deleted: any_time(&mut rng),
            reason: vec![DeleteReason::UserDeleted],
        };
        let to = MemoryPath::tombstone(crate::nodes::project(PA), tombstone.id.clone())
            .expect("a tombstone path");
        let stone = tombstone.to_bytes(&to).expect("a valid tombstone");
        let read = Tombstone::parse(&to, &stone).expect("parses");
        assert_eq!(read, tombstone, "{n}");
        for (path, bytes) in [(&at, &bytes), (&to, &stone)] {
            for _ in 0..8 {
                let other = damaged(&mut rng, bytes);
                if parse_any(path, &other).is_ok() {
                    still_accepted += 1;
                    assert_round_trip("a changed file", path, &other);
                }
            }
        }
    }
    assert!(still_accepted > 500, "only {still_accepted} were accepted");
}

/// `node` with its body made to give a file of exactly `size` bytes.
fn sized(mut node: NodeFile, path: &MemoryPath, size: usize) -> String {
    "\n".clone_into(&mut node.body);
    let bare = node.to_bytes(path).expect("small").len();
    let fill = size - bare;
    let text = format!("{}{}\n", "漢".repeat(fill / 3), "a".repeat(fill % 3));
    let head = node.to_bytes(path).expect("small");
    let head = String::from_utf8(head).expect("utf-8");
    format!("{}{text}", head.strip_suffix('\n').expect("the body"))
}

fn assert_too_large(what: &str, path: &MemoryPath, result: Result<(), MemoryError>) {
    match result {
        Err(MemoryError::TooLarge { path: p, what: cap }) => {
            assert_eq!((p.as_str(), cap), (path.as_str(), Limit::File), "{what}");
        }
        other => panic!("{what}: expected tooLarge, got {other:?}"),
    }
}

#[test]
fn t38_size_at_the_cap_and_one_past_it() {
    let at = n_min_path();
    let exact = sized(n_min(), &at, 65_536);
    assert_eq!(exact.len(), 65_536);
    assert_round_trip("65,536 bytes", &at, exact.as_bytes());
    let over = format!("{}a\n", exact.strip_suffix('\n').expect("the end"));
    assert_eq!(over.len(), 65_537);
    assert_too_large("65,537 bytes", &at, parse_any(&at, over.as_bytes()));
    let mut node = NodeFile::parse(&at, exact.as_bytes()).expect("the largest");
    node.body.insert(0, 'a');
    let written = node.to_bytes(&at).map(drop);
    assert_too_large("65,537 bytes written", &at, written);

    let at = ts_1_path();
    let mut stone = ts_1();
    stone.title = String::new();
    let bare = stone.to_bytes(&at).expect("small").len();
    stone.title = "a".repeat(65_536 - bare);
    let bytes = stone.to_bytes(&at).expect("65,536 bytes");
    assert_eq!(bytes.len(), 65_536);
    assert_round_trip("a tombstone of 65,536 bytes", &at, &bytes);
    stone.title.push('a');
    let written = stone.to_bytes(&at).map(drop);
    assert_too_large("a tombstone of 65,537 bytes written", &at, written);
    let over = String::from_utf8(bytes)
        .expect("utf-8")
        .replace("aaaa", "aaaaa");
    let over = &over.as_bytes()[..65_537.min(over.len())];
    assert_too_large("a tombstone of 65,537 bytes", &at, parse_any(&at, over));

    let wide = |n: usize| "😀".repeat(n);
    let largest = NodeFile {
        title: wide(80),
        summary: wide(200),
        open_when: wide(160),
        links: vec![
            Link {
                to: id("zzzzzzzz"),
                rel: Rel::Conflicts,
            };
            20
        ],
        code_refs: vec![
            CodeRef {
                path: format!("src/{}.rs", wide(60)),
                symbol: Some(wide(60)),
                branch: Some(wide(60)),
                commit: H1.to_owned(),
            };
            10
        ],
        evidence: vec![
            Evidence {
                snippet: wide(300),
                ..n_full().evidence[0].clone()
            };
            5
        ],
        body: format!("{}\n", "a".repeat(2_999)),
        ..n_full()
    };
    let at = n_full_path();
    let bytes = largest.to_bytes(&at).expect("M2's largest node");
    assert_eq!(NodeFile::parse(&at, &bytes).expect("parses"), largest);
}

#[test]
fn t48_a_new_id_is_drawn_again_while_it_is_in_use() {
    let lab = Lab::new("new-id");
    let used = [
        "user/nodes/k3m9q2xa.md".to_owned(),
        format!("projects/{PA}/bench/p8d2r7wc.md"),
        format!("projects/{PB}/tombstones/t5v6w7y8.toml"),
    ];
    let files: Vec<(&str, &[u8])> = used.iter().map(|p| (p.as_str(), &b"x\n"[..])).collect();
    let commit = lab.commit(&[], "ids", &files);
    let mem = lab.memory(commit);
    let tree = mem.reader.read_tree(commit, far()).expect("tree");
    let draws = ["k3m9q2xa", "p8d2r7wc", "t5v6w7y8", "00000007"];
    let next = Cell::new(0);
    let new = NodeId::draw(
        |id| tree.files.keys().any(|path| path.id() == id),
        || {
            let draw = draws[next.get()];
            next.set(next.get() + 1);
            Ok(bits(draw))
        },
    )
    .expect("an id");
    assert_eq!((new.as_str(), next.get()), ("00000007", 4));
    let kinds: BTreeSet<PathKind> = tree.files.keys().map(MemoryPath::kind).collect();
    assert_eq!(kinds.len(), 3, "one of each kind that holds an id");
    for (raw, text) in [([0; 5], "00000000"), ([0xff; 5], "zzzzzzzz")] {
        let id = NodeId::draw(|_| false, || Ok(raw)).expect("an id");
        assert_eq!(id.as_str(), text);
    }

    let empty = lab.commit(&[], "empty", &[]);
    let mut seen = BTreeSet::new();
    for _ in 0..10_000 {
        let id = mem.reader.new_id(empty, far()).expect("an id");
        let text = id.as_str();
        let form = text.len() == 8 && text.bytes().all(|b| CROCKFORD.contains(&b));
        assert!(form && !id.is_root(), "{text}");
        seen.insert(id);
    }
    assert!(seen.len() > 9_990, "only {} different ids", seen.len());
}

/// The five random bytes that give this id.
fn bits(id: &str) -> [u8; 5] {
    let value = id.bytes().fold(0u64, |bits, c| {
        let digit = CROCKFORD.iter().position(|d| *d == c).expect("a digit");
        bits * 32 + u64::try_from(digit).expect("small")
    });
    let [_, _, _, bytes @ ..] = value.to_be_bytes();
    bytes
}

#[test]
fn t53_what_only_the_check_refuses_still_parses() {
    let at = n_min_path();
    let link = |to: &str| Link {
        to: id(to),
        rel: Rel::Open,
    };
    let key = ["-----BEGIN ", "PRIVATE KEY-----\n"].concat();
    let rows = [
        NodeFile {
            title: "t".repeat(81),
            ..n_min()
        },
        NodeFile {
            body: format!("{}\n", "b".repeat(3_000)),
            ..n_min()
        },
        NodeFile {
            links: vec![link("00000000"), link("p8d2r7wc")],
            ..n_min()
        },
        NodeFile {
            title: "\u{202e}title".to_owned(),
            ..n_min()
        },
        NodeFile {
            code_refs: vec![n_full().code_refs[0].clone(); 11],
            ..n_min()
        },
        NodeFile {
            body: key,
            ..n_min()
        },
        NodeFile {
            scope: ScopeKind::Project,
            ..n_min()
        },
    ];
    for (n, node) in rows.iter().enumerate() {
        let bytes = node.to_bytes(&at).expect("written");
        assert_eq!(NodeFile::parse(&at, &bytes).expect("parses"), *node, "{n}");
    }
}
