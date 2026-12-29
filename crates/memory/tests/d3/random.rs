//! Random values of both formats: they come back as they were, and `v` says only one thing (T-D3-03, 07).

use svapna_memory::{
    Author, CodeRef, Date, DeleteReason, Evidence, Format, Hash, Kind, Link, MemoryPath, NodeFile,
    NodeId, Rel, ScopeKind, Source, Timestamp, Tombstone,
};

use crate::build::project_id;
use crate::format::newer_to_v24;
use crate::mem::SOURCES;
use crate::nodes::{PA, Rng, assert_refused, assert_round_trip, id, project, stamp};

const OLD: [Kind; 4] = [
    Kind::Index,
    Kind::UserPreference,
    Kind::ProjectConvention,
    Kind::ProjectPointer,
];
const NEW: [Kind; 2] = [Kind::Behavior, Kind::AiFailure];
const TEXTS: [&str; 9] = [
    "",
    "plain words",
    "v = 1",
    "+++",
    "a \"quoted\" back\\slash",
    "tab\tand\u{1}",
    "\u{6F22}\u{5B57} \u{1F600}",
    "question = \"x\"",
    "[[evidence]]",
];
const REASONS: [DeleteReason; 6] = [
    DeleteReason::UserDeleted,
    DeleteReason::UserRejected,
    DeleteReason::Faded,
    DeleteReason::Stale,
    DeleteReason::Dropped,
    DeleteReason::Undone,
];

fn any_text(rng: &mut Rng) -> String {
    format!("{}{}", rng.pick(&TEXTS), rng.pick(&TEXTS))
}

fn any_id(rng: &mut Rng) -> NodeId {
    id(&format!("{:08}", rng.below(100_000_000)))
}

fn any_time(rng: &mut Rng) -> Timestamp {
    let (month, day) = (1 + rng.below(12), 1 + rng.below(28));
    stamp(&format!("2026-{month:02}-{day:02}T10:00:00Z"))
}

fn any_kind(rng: &mut Rng) -> Kind {
    if rng.below(3) == 0 {
        *rng.pick(&NEW)
    } else {
        *rng.pick(&OLD)
    }
}

fn any_evidence(rng: &mut Rng, sources: &[Source]) -> Evidence {
    let source = *rng.pick(sources);
    Evidence {
        date: Date::parse(&any_time(rng).as_str()[..10]).expect("a date"),
        hash: Hash::of(&[&rng.bytes(8)]),
        source,
        project: project_id("PA"),
        snippet: any_text(rng),
        question: (source == Source::UserReply).then(|| any_text(rng)),
    }
}

/// A random memory, and whether anything in it is new in format 2.
fn any_node(rng: &mut Rng) -> (NodeFile, bool) {
    let kind = any_kind(rng);
    let sources = if rng.flag() { &SOURCES[..4] } else { &SOURCES };
    let evidence = rng.list(3, |rng| any_evidence(rng, sources));
    let holds = (evidence.is_empty() && rng.flag()).then(|| {
        loop {
            let kind = any_kind(rng);
            if kind != Kind::Index {
                break kind;
            }
        }
    });
    let stated = rng.below(4) == 0;
    let of_new = |item: &Evidence| matches!(item.source, Source::UserReply | Source::HarnessFact);
    let is_new = NEW.contains(&kind) || holds.is_some() || stated || evidence.iter().any(of_new);
    let format = if is_new || (!evidence.is_empty() && rng.flag()) {
        Format::Two
    } else {
        Format::One
    };
    let author = if rng.flag() {
        Author::User
    } else {
        Author::Dream {
            model: holds.is_none().then(|| any_text(rng)),
            dream_logic: any_text(rng),
        }
    };
    let node = NodeFile {
        format,
        id: any_id(rng),
        title: any_text(rng),
        kind,
        scope: *rng.pick(&[ScopeKind::User, ScopeKind::Project]),
        summary: any_text(rng),
        open_when: any_text(rng),
        links: rng.list(3, |rng| Link {
            to: any_id(rng),
            rel: *rng.pick(&[Rel::Open, Rel::Conflicts]),
        }),
        code_refs: rng.list(2, |rng| CodeRef {
            path: any_text(rng),
            symbol: rng.flag().then(|| any_text(rng)),
            branch: rng.flag().then(|| any_text(rng)),
            commit: any_text(rng),
        }),
        pinned: rng.flag(),
        protected: rng.flag(),
        immune: rng.flag(),
        stated,
        holds,
        author,
        created: any_time(rng),
        updated: any_time(rng),
        evidence,
        body: rng
            .pick(&["", "one line\n", "v = 9\n+++\nv = 3\n"])
            .to_string(),
    };
    (node, is_new)
}

fn any_tombstone(rng: &mut Rng) -> Tombstone {
    let from = rng.below(REASONS.len());
    let count = 1 + rng.below(2);
    let reason: Vec<_> = (from..from + count).map(|n| REASONS[n % 6]).collect();
    let told = [DeleteReason::UserRejected, DeleteReason::Undone];
    let is_told = reason.iter().any(|reason| told.contains(reason));
    Tombstone {
        id: any_id(rng),
        title: any_text(rng),
        told: is_told.then(|| (any_text(rng), any_kind(rng))),
        digest: Hash::of(&[&rng.bytes(8)]),
        evidence: rng.list(3, |rng| Hash::of(&[&rng.bytes(8)])),
        deleted: any_time(rng),
        reason,
    }
}

/// The file with only its `v` changed to the other one.
fn turned(file: &str) -> String {
    if file.contains("v = 1\n") && file.trim_start_matches("+++\n").starts_with("v = 1\n") {
        file.replacen("v = 1\n", "v = 2\n", 1)
    } else {
        file.replacen("v = 2\n", "v = 1\n", 1)
    }
}

#[test]
fn t03_random_values_and_their_version() {
    let mut rng = Rng::new(303);
    let mut seen = [0; 4];
    for n in 0..2_000 {
        let (node, is_new) = any_node(&mut rng);
        let at = MemoryPath::node(project(PA), node.id.clone());
        let bytes = node
            .to_bytes(&at)
            .unwrap_or_else(|e| panic!("{n}: {e:?}\n{node:#?}"));
        assert_eq!(NodeFile::parse(&at, &bytes).expect("parses"), node, "{n}");
        let is_two = node.format == Format::Two;
        assert_eq!(newer_to_v24(&bytes), is_two, "{n}: an older svapna");
        let other = turned(&String::from_utf8(bytes).expect("utf-8"));
        if node.evidence.is_empty() || is_new {
            assert_refused("another v", &at, other.as_bytes());
        } else {
            assert_round_trip("another v", &at, other.as_bytes());
        }
        seen[usize::from(is_two) * 2 + usize::from(is_new)] += 1;

        let tombstone = any_tombstone(&mut rng);
        let at = MemoryPath::tombstone(project(PA), tombstone.id.clone()).expect("a path");
        let bytes = tombstone.to_bytes(&at).expect("a tombstone");
        let read = Tombstone::parse(&at, &bytes).expect("parses");
        assert_eq!(read, tombstone, "{n}");
        let is_old = tombstone.reason == [DeleteReason::UserDeleted];
        assert_eq!(newer_to_v24(&bytes), !is_old, "{n}: an older svapna");
        let other = turned(&String::from_utf8(bytes).expect("utf-8"));
        assert_refused("another v", &at, other.as_bytes());
    }
    let [old, impossible, only_evidence, new] = seen;
    assert_eq!(impossible, 0);
    assert!(old > 200 && only_evidence > 100 && new > 500, "{seen:?}");
}
