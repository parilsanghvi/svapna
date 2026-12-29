//! What format 2 writes, reads and refuses (T-D3-01, 02, 07).

use svapna_memory::{MemoryError, MemoryPath, NodeFile, Tombstone};

use crate::gold::*;
use crate::nodes::{
    N_DREAM, N_FULL, N_MIN, ROOT_PROJECT, ROOT_USER, TS_1, assert_refused, assert_round_trip,
    n_dream_path, n_full_path, n_min_path, parse_any, path, ts_1_path, with_line,
};

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8")
}

/// Every key of a header in order, `[[evidence]]` tables included.
fn keys(gold: &str) -> Vec<&str> {
    let lines = gold.lines().filter_map(|line| line.split_once(" = "));
    lines.map(|(key, _)| key).collect()
}

#[test]
fn t01_golden_bytes_and_values() {
    let gold = all();
    for (value, (what, at, want)) in nodes().iter().zip(&gold[..5]) {
        assert_eq!(text(value.to_bytes(at).expect(what)), *want, "{what}");
        let read = NodeFile::parse(at, want.as_bytes()).expect(what);
        assert_eq!(read, *value, "{what}");
    }
    for ((node, value), (what, at, want)) in tombstones().iter().zip(&gold[5..]) {
        assert_eq!(text(value.to_bytes(at).expect(what)), *want, "{what}");
        let read = Tombstone::parse(at, want.as_bytes()).expect(what);
        assert_eq!(read, *value, "{what}");
        let made = Tombstone::because(node, value.deleted.clone(), value.reason.clone());
        assert_eq!(made, *value, "{what} made of its memory");
    }
    for (what, at, want) in &gold {
        assert_round_trip(what, at, want.as_bytes());
        assert!(want.ends_with('\n') && !want.contains('\r'), "{what}");
    }
}

#[test]
fn t01_where_the_new_keys_are() {
    let after = |gold: &str, key: &str| {
        let keys = keys(gold);
        let at = keys.iter().position(|k| *k == key).expect("the key");
        keys[at + 1].to_owned()
    };
    assert_eq!(after(G3, "immune"), "stated");
    assert_eq!(after(G5, "immune"), "holds");
    let both = G5.replace("holds = ", "stated = true\nholds = ");
    let (_, at, _) = &all()[4];
    assert_round_trip("stated, then holds", at, both.as_bytes());
    assert_eq!(keys(G3).last(), Some(&"question"));
    assert_eq!(after(T1, "title"), "summary");
    assert_eq!(after(T1, "summary"), "kind");
}

/// Fails unless the change was made and the file is now refused.
#[track_caller]
fn assert_changed_and_refused(what: &str, at: &MemoryPath, gold: &str, changed: &str) {
    assert_ne!(gold, changed, "{what}: nothing was changed");
    assert_refused(what, at, changed.as_bytes());
}

#[test]
fn t02_the_wrong_version() {
    let one = |gold: &str| with_line(gold, "v", "v = 1\n");
    let two = |gold: &str| with_line(gold, "v", "v = 2\n");
    for (what, at, gold) in all() {
        if what != "G4" {
            assert_changed_and_refused(what, &at, gold, &one(gold));
        }
    }
    assert_changed_and_refused("N-MIN", &n_min_path(), N_MIN, &two(N_MIN));
    assert_changed_and_refused("TS-1", &ts_1_path(), TS_1, &two(TS_1));
    let root = path("user/root.md");
    assert_changed_and_refused("a root", &root, ROOT_USER, &two(ROOT_USER));

    let (_, at, _) = &all()[3];
    assert_round_trip("G4 as v = 1", at, one(G4).as_bytes());
    assert_round_trip("N-MIN", &n_min_path(), N_MIN.as_bytes());
    for (what, at, gold) in [
        ("N-DREAM", n_dream_path(), N_DREAM),
        ("N-FULL", n_full_path(), N_FULL),
    ] {
        assert_round_trip(what, &at, gold.as_bytes());
        assert_round_trip(what, &at, two(gold).as_bytes());
    }
    let (node, tombstone) = &tombstones()[0];
    let gone = Tombstone::for_node(node, tombstone.deleted.clone());
    let (_, at, _) = &all()[5];
    let gone = text(gone.to_bytes(at).expect("a tombstone"));
    assert!(gone.starts_with("v = 1\n"), "{gone}");
    assert_round_trip("userDeleted for a dream's memory", at, gone.as_bytes());
}

#[test]
fn t02_evidence_that_does_not_fit() {
    let (_, at, _) = &all()[2];
    let refused = |what: &str, changed: &str| assert_changed_and_refused(what, at, G3, changed);
    for source in [
        "userTyped",
        "userPasted",
        "repo",
        "toolOutput",
        "harnessFact",
        "reply",
    ] {
        refused(source, &G3.replace("userReply", source));
    }
    refused("no question", &with_line(G3, "question", ""));
    let question = G3.lines().find(|line| line.starts_with("question = "));
    let question = format!("{}\n", question.expect("a question"));
    let snippet = "snippet = \"yes, always\"\n";
    let turned = G3.replace(
        &format!("{snippet}{question}"),
        &format!("{question}{snippet}"),
    );
    refused("the question before the snippet", &turned);
}

#[test]
fn t02_words_and_keys_that_do_not_fit() {
    let gold = all();
    let refused = |n: usize, what: &str, key: &str, lines: &str| {
        let (name, at, gold) = &gold[n];
        let changed = with_line(gold, key, lines);
        assert_changed_and_refused(&format!("{name}: {what}"), at, gold, &changed);
    };
    refused(0, "an unknown kind", "kind", "kind = \"habit\"\n");
    refused(5, "a reason", "reason", "reason = [\"rejected\"]\n");
    refused(5, "no reason", "reason", "reason = []\n");
    let twice = "reason = [\"userRejected\", \"userRejected\"]\n";
    refused(5, "a reason twice", "reason", twice);

    refused(2, "stated = false", "stated", "stated = false\n");
    refused(2, "stated as text", "stated", "stated = \"true\"\n");
    let g3 = with_line(G3, "stated", "");
    let early = with_line(&g3, "immune", "stated = true\nimmune = false\n");
    assert_changed_and_refused("stated before immune", &gold[2].1, G3, &early);
    let holds = "holds = \"projectConvention\"\nstated = true\n";
    refused(4, "holds before stated", "holds", holds);
    refused(4, "holds index", "holds", "holds = \"index\"\n");
    refused(4, "holds habit", "holds", "holds = \"habit\"\n");

    let (_, item) = G4.split_once("[[evidence]]").expect("evidence");
    let seen = G5.replacen("\n+++\n", &format!("\n[[evidence]]{item}"), 1);
    assert_changed_and_refused("holds and evidence", &gold[4].1, G5, &seen);

    let model = "author = \"dream\"\nmodel = \"model-a\"\n";
    refused(4, "holds and a model", "author", model);
    refused(0, "no model", "model", "");
    refused(4, "no dreamLogic", "dreamLogic", "");
}

#[test]
fn t02_tombstones_that_do_not_fit() {
    let gold = all();
    let lines = "summary = \"NODE-TEXT s\"\nkind = \"behavior\"\n";
    for n in [5, 6] {
        let (what, at, gold) = &gold[n];
        for key in ["summary", "kind"] {
            assert_changed_and_refused(what, at, gold, &with_line(gold, key, ""));
        }
        let neither = with_line(&with_line(gold, "summary", ""), "kind", "");
        assert_changed_and_refused(what, at, gold, &neither);
    }
    let summary = "summary = \"Indent with spaces in every file.\"\n";
    let kind = "kind = \"projectConvention\"\n";
    let turned = T1.replace(&format!("{summary}{kind}"), &format!("{kind}{summary}"));
    assert_changed_and_refused("kind before summary", &gold[5].1, T1, &turned);

    let told = |gold: &str| {
        let digest = gold.lines().find(|line| line.starts_with("digest = "));
        let digest = digest.expect("a digest");
        with_line(gold, "digest", &format!("{lines}{digest}\n"))
    };
    for n in [7, 8, 9] {
        let (what, at, gold) = &gold[n];
        assert_changed_and_refused(what, at, gold, &told(gold));
    }
    assert_changed_and_refused("TS-1 with both", &ts_1_path(), TS_1, &told(TS_1));
    let only = with_line(TS_1, "digest", "summary = \"NODE-TEXT s\"\n");
    assert_changed_and_refused("TS-1 with a summary", &ts_1_path(), TS_1, &only);
    let both = "reason = [\"faded\", \"undone\"]\n";
    let both = with_line(T3, "reason", both);
    assert_changed_and_refused("undone among others", &gold[7].1, T3, &both);
}

#[test]
fn t02_a_version_above_two() {
    let assert_newer =
        |what: &str, at: &MemoryPath, file: &str| match parse_any(at, file.as_bytes()) {
            Err(MemoryError::NewerFormat { path }) => assert_eq!(path, at.as_str(), "{what}"),
            other => panic!("{what}: expected newerFormat, got {other:?}"),
        };
    for (what, at, gold) in all() {
        for version in ["3", "03", "10", "99999999999999999999999"] {
            let newer = with_line(gold, "v", &format!("v = {version}\n"));
            assert_newer(what, &at, &newer);
            let worse = with_line(&newer, "title", "nothing = like\nthis: \"\n");
            assert_newer(what, &at, &worse);
        }
    }
}

/// The rule for `v` as main c5529c93 has it, the last svapna before format 2; it must never follow the product.
pub fn newer_to_v24(file: &[u8]) -> bool {
    let mut opened = false;
    for line in file.split(|b| *b == b'\n') {
        let line = line.trim_ascii_end();
        if line == b"+++" {
            if opened {
                return false;
            }
            opened = true;
        }
        if let Some(version) = line.strip_prefix(b"v = ")
            && version.iter().all(u8::is_ascii_digit)
        {
            let zeros = version.iter().take_while(|b| **b == b'0').count();
            if !matches!(&version[zeros..], b"" | b"1") {
                return true;
            }
        }
    }
    false
}

#[test]
fn t07_an_older_svapna_calls_each_golden_file_newer() {
    for (what, _, gold) in all() {
        assert!(newer_to_v24(gold.as_bytes()), "{what}");
    }
    for old in [N_FULL, N_MIN, N_DREAM, TS_1, ROOT_USER, ROOT_PROJECT] {
        assert!(!newer_to_v24(old.as_bytes()), "{old}");
    }
    let body = format!("{N_MIN}v = 2\n");
    assert!(!newer_to_v24(body.as_bytes()), "a line of the body");
}
