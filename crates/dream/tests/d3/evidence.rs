//! Which evidence stays, and evidence for a memory whose text the user changed (T-D3-26, 71).

use svapna_memory::{Evidence, Kind, NodeFile, Source};

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;
use crate::nodes::Rng;

/// `T12` is the item typed on the 12th.
fn read(list: &str) -> Vec<Evidence> {
    let item = |word: &str| {
        let (letter, number) = word.split_at(1);
        let source = match letter {
            "T" => Source::UserTyped,
            "R" => Source::UserReply,
            "P" => Source::UserPasted,
            "H" => Source::HarnessFact,
            "C" => Source::Repo,
            other => panic!("a source {other}"),
        };
        let (day, hash) = number.split_once('.').unwrap_or((number, "0"));
        let n = day.parse::<u32>().expect("a day");
        let hash = hash.parse::<u32>().expect("a number");
        said(n + 100 * hash, &format!("2026-12-{n:02}"), source)
    };
    list.split_whitespace().map(item).collect()
}

const ROWS: [(&str, Kind, &str, &str, &str); 11] = [
    ("a", Kind::UserPreference, "T1", "T2", "T1 T2"),
    (
        "b",
        Kind::UserPreference,
        "T1 T2 T3 T4 T5",
        "T6",
        "T2 T3 T4 T5 T6",
    ),
    (
        "c",
        Kind::UserPreference,
        "T1 P2 P3 P4 P5",
        "P6",
        "T1 P3 P4 P5 P6",
    ),
    (
        "d",
        Kind::UserPreference,
        "T1 P2 P3 P4 P5",
        "T6",
        "P2 P3 P4 P5 T6",
    ),
    ("e", Kind::UserPreference, "T1 R2", "R3", "T1 R3"),
    (
        "f",
        Kind::UserPreference,
        "T1",
        "T2 T3 T4 T5 T6 T7 T8 T9",
        "T5 T6 T7 T8 T9",
    ),
    ("g", Kind::UserPreference, "T1", "T1", "T1"),
    (
        "h",
        Kind::UserPreference,
        "T1 T1.1 T2 T3 T4",
        "T5",
        "T1.1 T2 T3 T4 T5",
    ),
    (
        "i",
        Kind::ProjectPointer,
        "C1 T2 T3 T4 T5",
        "T6",
        "C1 T3 T4 T5 T6",
    ),
    (
        "j",
        Kind::AiFailure,
        "H1 P2 P3 P4 P5",
        "P6",
        "H1 P3 P4 P5 P6",
    ),
    (
        "late",
        Kind::UserPreference,
        "T5 P6 P7 P8 P9",
        "P1",
        "T5 P6 P7 P8 P9",
    ),
];

#[test]
fn t26_at_most_five() {
    for (row, kind, was, more, after) in ROWS {
        for live in [true, false] {
            let row = format!("{row}, live: {live}");
            let node = NodeFile {
                evidence: read(was),
                ..of_kind("one", kind)
            };
            let mut mem = conventions(0, None);
            if live {
                mem.live(NEW, node, 50_000);
                mem.files.join("PA/root", opens(["zz000001"]));
            } else {
                mem.benched(NEW, node);
            }
            let at = inside(NEW, if live { "nodes" } else { "bench" });
            let out = mem.night([learn(NEW, read(more))]).run();
            assert_eq!(out.mem.files.node(&at).evidence, read(after), "{row}");
            if read(was) == read(after) {
                assert_eq!(out.changed(), NONE, "{row}");
                continue;
            }
            assert_eq!(out.changed(), [at.as_str()], "{row}");
            let keys = out.keys().len();
            assert_eq!(keys, read(more).len(), "{row}: a line for each item");
            if !live {
                let next = out.mem.night([promote(NEW)]).run();
                assert_eq!(next.applied(), ["Promote zz000001"], "{row}: approved");
            }
        }
    }
}

#[test]
fn t26_a_users_file_gets_format_two() {
    let out = Mem::d().night([learn("PA/pc000001", [typed(1)])]).run();
    let node = out.mem.files.node("PA/nodes/pc000001");
    assert_eq!(node.format, svapna_memory::Format::Two);
    assert_eq!(node.evidence, [typed(1)]);
}

#[test]
fn t26_an_older_item_changes_nothing() {
    let mem = Mem::d().with(|mem| {
        mem.files.edit("PA/nodes/pc000001", |node| {
            node.evidence = read("T5 T6 T7 T8 T9");
        });
    });
    let out = mem.night([learn("PA/pc000001", read("T1"))]).run();
    assert_eq!(out.changed(), NONE, "the user's file is as it was");
}

#[test]
fn t26_random_lists() {
    let mut rng = Rng::new(26);
    let letters = ["T", "R", "P", "H", "C"];
    for case in 0..150 {
        let kinds = [Kind::UserPreference, Kind::ProjectPointer, Kind::AiFailure];
        let kind = *rng.pick(&kinds);
        let mut mem = conventions(0, None);
        mem.live(NEW, of_kind("one", kind), 50_000);
        mem.files.join("PA/root", opens(["zz000001"]));
        for round in 0..4_u32 {
            let words = rng.list(7, |rng| {
                let day = rng.below(28) + 1;
                format!("{}{day}.{}", rng.pick(&letters), round + 1)
            });
            let mut items = read(&words.join(" "));
            let mut hashes = std::collections::BTreeSet::new();
            items.retain(|item| hashes.insert(item.hash.to_string()));
            let sources = |mem: &Mem| -> Vec<Source> {
                let list = mem.files.node(&inside(NEW, "nodes")).evidence;
                list.iter().map(|item| item.source).collect()
            };
            let was = sources(&mem);
            let out = mem.night([learn(NEW, items.clone())]).run();
            mem = out.mem;
            let now = sources(&mem);
            let count = |source| now.iter().filter(|other| **other == source).count();
            assert!(now.len() <= 5, "{case}: {now:?}");
            assert!(count(Source::UserReply) <= 1, "{case}: {now:?}");
            let added = items.iter().map(|item| item.source);
            let had = was.into_iter().chain(added).any(|s| s == Source::UserTyped);
            assert_eq!(count(Source::UserTyped) > 0, had, "{case}: {now:?}");
        }
    }
}

type Change = fn(&mut NodeFile);

#[test]
fn t71_the_user_changed_the_text() {
    let mem = Mem::d();
    let rows: [(&str, Change); 6] = [
        ("title", |node| "Mine".clone_into(&mut node.title)),
        ("summary", |node| "Mine".clone_into(&mut node.summary)),
        ("hint", |node| "Mine".clone_into(&mut node.open_when)),
        ("body", |node| "Mine.\n".clone_into(&mut node.body)),
        ("kind", |node| node.kind = Kind::UserPreference),
        ("code", |node| node.code_refs = vec![]),
    ];
    for (row, change) in rows {
        for (at, folder) in [("PA/pc000002", "nodes"), ("PA/pc000004", "bench")] {
            let mut night = mem.night([learn(at, [typed(1)])]);
            night.mem.files.edit(&inside(at, folder), |node| {
                change(node);
                node.protected = true;
            });
            let out = night.run();
            assert_eq!(out.changed(), NONE, "{row}");
            assert_eq!((out.waits(), out.keys()), (vec![], vec![]), "{row}");
            let id = crate::nodes::id(at.split_once('/').expect("an id").1);
            let item = &out.mem.state.candidates[&scope_of("PA")][&id];
            assert_eq!(item["state"], "again", "{row}: to be grouped again");
            assert!(!item.contains_key("waiting"), "{row}");
        }
    }
}

#[test]
fn t71_a_pin_is_no_other_text() {
    let mem = Mem::d();
    for (at, folder) in [("PA/pc000002", "nodes"), ("PA/pc000004", "bench")] {
        let id = at.split_once('/').expect("an id").1;
        let mut night = mem.night([learn(at, [typed(1)])]);
        let path = inside(at, folder);
        night.mem.files.edit(&path, |node| node.pinned = true);
        let out = night.run();
        assert_eq!(out.changed(), NONE);
        assert_eq!(out.waits(), [format!("AddEvidence {id} changed")]);
        let next = out.mem.night_of(out.mem.kept()).run();
        assert_eq!(next.applied(), [format!("AddEvidence {id}")]);
        let node = next.mem.files.node(&path);
        assert_eq!(node.evidence.last(), Some(&typed(1)));
        assert_eq!(next.mem.kept(), []);
    }
}
