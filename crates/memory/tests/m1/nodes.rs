//! The format fixtures: the gold files, the values they hold, and the cases' own small random source.

use std::fmt::Write as _;
use std::time::{Duration, SystemTime};

use svapna_memory::{
    Author, CodeRef, Date, DeleteReason, Evidence, Format, Hash, Kind, Link, MemoryError,
    MemoryPath, NodeFile, NodeId, PathKind, Rel, Scope, ScopeKind, Source, Timestamp, Tombstone,
};
use svapna_store::ProjectId;

/// The paused clock's time, 2026-12-18T10:00:00Z.
pub const T0: u64 = 1_797_588_000;

pub const PA: &str = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c";
pub const PB: &str = "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d";
pub const H1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
pub const H2: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

pub const N_FULL: &str = include_str!("gold/n_full.txt");
pub const N_MIN: &str = include_str!("gold/n_min.txt");
pub const N_DREAM: &str = include_str!("gold/n_dream.txt");
pub const TS_1: &str = include_str!("gold/ts_1.txt");
pub const ROOT_USER: &str = include_str!("gold/root_user.txt");
pub const ROOT_PROJECT: &str = include_str!("gold/root_project.txt");

pub fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(T0)
}

pub fn project(id: &str) -> Scope {
    Scope::Project(ProjectId::parse(id).expect("project id"))
}

pub fn id(text: &str) -> NodeId {
    NodeId::parse(text).expect("node id")
}

pub fn path(text: &str) -> MemoryPath {
    MemoryPath::parse(text).expect("a memory path")
}

pub fn stamp(text: &str) -> Timestamp {
    Timestamp::parse(text).expect("timestamp")
}

fn hash(text: &str) -> Hash {
    Hash::parse(text).expect("hash")
}

pub fn n_full_path() -> MemoryPath {
    path(&format!("projects/{PA}/nodes/k3m9q2xa.md"))
}

pub fn n_min_path() -> MemoryPath {
    path("user/nodes/p8d2r7wc.md")
}

pub fn n_dream_path() -> MemoryPath {
    path(&format!("projects/{PA}/nodes/zzzzzzzz.md"))
}

pub fn ts_1_path() -> MemoryPath {
    path("user/tombstones/t5v6w7y8.toml")
}

pub fn n_full() -> NodeFile {
    let code_ref = |path: &str, symbol: Option<&str>, branch: Option<&str>, commit: &str| CodeRef {
        path: path.to_owned(),
        symbol: symbol.map(str::to_owned),
        branch: branch.map(str::to_owned),
        commit: commit.to_owned(),
    };
    let evidence = |date: &str, text: &str, source, project: &str, snippet: &str| Evidence {
        date: Date::parse(date).expect("date"),
        hash: hash(text),
        source,
        project: ProjectId::parse(project).expect("project id"),
        snippet: snippet.to_owned(),
        question: None,
    };
    NodeFile {
        format: Format::One,
        id: id("k3m9q2xa"),
        title: "NODE-TEXT-1 \"Full\" back\\slash\ttab".to_owned(),
        kind: Kind::ProjectConvention,
        scope: ScopeKind::Project,
        summary: "NODE-TEXT-2 résumé 漢字 😀".to_owned(),
        open_when: "NODE-TEXT-3 when testing".to_owned(),
        links: vec![
            Link {
                to: id("p8d2r7wc"),
                rel: Rel::Open,
            },
            Link {
                to: id("t5v6w7y8"),
                rel: Rel::Conflicts,
            },
        ],
        code_refs: vec![
            code_ref(
                "src/NODE-TEXT-4.rs",
                Some("Lab"),
                Some("main"),
                "0123456789abcdef0123456789abcdef01234567",
            ),
            code_ref(
                "docs/a b.md",
                None,
                None,
                "89abcdef0123456789abcdef0123456789abcdef",
            ),
        ],
        pinned: true,
        protected: true,
        immune: false,
        stated: false,
        holds: None,
        author: Author::User,
        created: stamp("2026-12-17T08:00:00Z"),
        updated: stamp("2026-12-18T10:00:00Z"),
        evidence: vec![
            evidence(
                "2026-12-16",
                H1,
                Source::UserTyped,
                PA,
                "NODE-TEXT-5 \"quoted\"",
            ),
            evidence("2026-12-17", H2, Source::ToolOutput, PB, "NODE-TEXT-6 é"),
        ],
        body: "# NODE-TEXT-7\n\n漢字 and 😀.\n+++\nThe line above is part of the body.\n"
            .to_owned(),
    }
}

pub fn n_min() -> NodeFile {
    NodeFile {
        format: Format::One,
        id: id("p8d2r7wc"),
        title: "NODE-TEXT-10".to_owned(),
        kind: Kind::UserPreference,
        scope: ScopeKind::User,
        summary: "NODE-TEXT-11".to_owned(),
        open_when: "NODE-TEXT-12".to_owned(),
        links: Vec::new(),
        code_refs: Vec::new(),
        pinned: false,
        protected: false,
        immune: false,
        stated: false,
        holds: None,
        author: Author::User,
        created: stamp("2026-12-18T10:00:00Z"),
        updated: stamp("2026-12-18T10:00:00Z"),
        evidence: Vec::new(),
        body: String::new(),
    }
}

pub fn n_dream() -> NodeFile {
    NodeFile {
        id: id("zzzzzzzz"),
        title: "NODE-TEXT-13".to_owned(),
        kind: Kind::ProjectPointer,
        scope: ScopeKind::Project,
        summary: "NODE-TEXT-14".to_owned(),
        open_when: "NODE-TEXT-15".to_owned(),
        author: Author::Dream {
            model: Some("model-a".to_owned()),
            dream_logic: "1".to_owned(),
        },
        evidence: vec![Evidence {
            date: Date::parse("2026-12-17").expect("date"),
            hash: hash(H1),
            source: Source::Repo,
            project: ProjectId::parse(PA).expect("project id"),
            snippet: "NODE-TEXT-16".to_owned(),
            question: None,
        }],
        body: "NODE-TEXT-17\n".to_owned(),
        ..n_min()
    }
}

/// `TS-1`; its digest is of the summary and body in [`ts_1_text`].
pub fn ts_1() -> Tombstone {
    let (summary, body) = ts_1_text();
    Tombstone {
        id: id("t5v6w7y8"),
        title: "NODE-TEXT-19 \"gone\"\tnow".to_owned(),
        told: None,
        digest: sha256(&[summary.as_bytes(), b"\n", body.as_bytes()].concat()),
        evidence: vec![hash(H1), hash(H2)],
        deleted: stamp("2026-12-18T10:00:00Z"),
        reason: vec![DeleteReason::UserDeleted],
    }
}

/// The summary and body of the node `TS-1` stands for.
pub fn ts_1_text() -> (&'static str, &'static str) {
    ("NODE-TEXT-20 says \"hi\"\tand more", "NODE-TEXT-21\n")
}

/// SHA-256 as the test computes it.
pub fn sha256(bytes: &[u8]) -> Hash {
    use sha2::Digest as _;
    let hex = sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        });
    hash(&hex)
}

/// `gold` with the whole line that starts `key = ` replaced by `lines`, which may be empty.
pub fn with_line(gold: &str, key: &str, lines: &str) -> String {
    let start = format!("{key} = ");
    let mut done = false;
    let mut out = String::new();
    for line in gold.split_inclusive('\n') {
        if !done && line.starts_with(&start) {
            done = true;
            out.push_str(lines);
        } else {
            out.push_str(line);
        }
    }
    assert!(done, "no line {key}");
    out
}

/// A node or tombstone file, parsed for its result only.
pub fn parse_any(path: &MemoryPath, bytes: &[u8]) -> Result<(), MemoryError> {
    if path.kind() == PathKind::Tombstone {
        Tombstone::parse(path, bytes).map(drop)
    } else {
        NodeFile::parse(path, bytes).map(drop)
    }
}

/// Fails unless the file is refused as `notCanonical` with this offset.
pub fn assert_refused_at(what: &str, path: &MemoryPath, bytes: &[u8], at: Option<usize>) {
    match parse_any(path, bytes) {
        Err(MemoryError::NotCanonical { path: p, offset }) => {
            assert_eq!((p.as_str(), offset), (path.as_str(), at), "{what}");
        }
        other => panic!("{what}: expected notCanonical, got {other:?}"),
    }
}

/// Fails unless the file is refused as `notCanonical`, at whatever offset.
pub fn assert_refused(what: &str, path: &MemoryPath, bytes: &[u8]) {
    match parse_any(path, bytes) {
        Err(MemoryError::NotCanonical { path: p, .. }) => assert_eq!(p, path.as_str(), "{what}"),
        other => panic!("{what}: expected notCanonical, got {other:?}"),
    }
}

/// Fails unless the file parses and writes back the same bytes.
pub fn assert_round_trip(what: &str, path: &MemoryPath, bytes: &[u8]) {
    let written = if path.kind() == PathKind::Tombstone {
        Tombstone::parse(path, bytes).and_then(|t| t.to_bytes(path))
    } else {
        NodeFile::parse(path, bytes).and_then(|n| n.to_bytes(path))
    };
    match written {
        Ok(back) => assert!(back == bytes, "{what}: other bytes came back"),
        Err(e) => panic!("{what}: refused with {e:?}"),
    }
}

/// Where two texts first differ.
pub fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    (0..a.len().max(b.len())).find(|n| a.get(*n) != b.get(*n))
}

/// A seeded generator, the same on every run.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n`.
    pub fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).expect("small");
        usize::try_from(self.next() % n).expect("small")
    }

    pub fn flag(&mut self) -> bool {
        self.below(2) == 0
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }

    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n)
            .map(|_| u8::try_from(self.below(256)).expect("a byte"))
            .collect()
    }

    pub fn list<T>(&mut self, most: usize, mut item: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.below(most + 1)).map(|_| item(self)).collect()
    }
}
