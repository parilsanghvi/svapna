//! The callers, told apart by their inputs, and what a change makes the checker look at (T-M2-08, 09).

use svapna_memory::{CheckHook, MemoryChecker, NodeFile, RedactionValues, Tombstone};

use crate::build::*;
use crate::judge::*;
use crate::nodes::stamp;
use crate::oracle::pad;
use crate::secrets::{RV1, key_line};
use crate::valid::*;

const NONE: [&str; 0] = [];

/// The base and candidate of T-M2-08; only the redaction value is wrong with the candidate alone.
fn many_changes() -> (Files, Files) {
    let base = base().with(|t| {
        t.edit("PA/nodes/aaaaaaa1", |node| {
            node.body = format!("holds {RV1}\n");
            node.code_refs = vec![code_ref("src/gone.ts")];
        });
    });
    let next = base.with(|t| {
        t.gone("PA/bench/hhhhhhh1");
        t.gone("PC/root");
        let mut gone = Tombstone::for_node(&n("NODE-TEXT gone"), deleted());
        gone.deleted = stamp("2026-12-19T10:00:00Z");
        t.tomb("PA/tombstones/ggggggg1", gone);
        t.edit("PA/nodes/aaaaaaa2", |node| {
            let gone = named_ref("src/gone.ts", "run", "main");
            node.code_refs = vec![gone, code_ref(".env")];
        });
    });
    (base, next)
}

#[test]
fn t08_the_callers() {
    let (base, next) = many_changes();
    let known = [("GITHUB_TOKEN", RV1)];
    let want = [
        "PA/bench/hhhhhhh1 idVanished",
        "PA/nodes/aaaaaaa2 secretRefPath path #1",
        "PA/nodes/aaaaaaa2 codeRefNotFound #0 CommitMissing",
        "PA/tombstones/ggggggg1 tombstoneChanged",
        "PC/root rootRemoved",
    ];
    assert_eq!(briefs(&check(&next, Some(&base), &known)), want);
    let want = ["PA/nodes/aaaaaaa1 secret body GITHUB_TOKEN"];
    assert_eq!(briefs(&check(&next, None, &known)), want);
    assert_eq!(found(&next), NONE);
    let key = next.with(|t| {
        t.edit("PB/nodes/bbbbbbb1", |node| {
            node.body = format!("{}\n", key_line("PRIVATE KEY"));
        });
    });
    assert_eq!(found(&key), ["PB/nodes/bbbbbbb1 secret body private key"]);
}

/// Checks one change with a new checker, and gives what it found and what it read of the candidate.
fn reads(base: &Files, next: &Files) -> (Vec<String>, Vec<String>) {
    let (tree, before) = (next.view(), base.view());
    let none = RedactionValues::default();
    let got = MemoryChecker::new().check(&tree, Some(&before), &none, None, None);
    let mut read = tree.take();
    read.extend(before.take());
    (briefs(&got), read)
}

#[test]
fn t09_a_project_change_reads_no_other_project() {
    let base = base();
    let next = base.with(|t| t.edit("PA/nodes/aaaaaaa2", |node| node.title.push('x')));
    let (got, read) = reads(&base, &next);
    assert_eq!(got, NONE);
    assert!(read.iter().any(|at| at == "PA/nodes/aaaaaaa2"));
    let other = |at: &&String| at.starts_with("PB/") || at.starts_with("PC/");
    assert_eq!(read.iter().find(other), None);

    let taken = base.with(|t| {
        t.add("PA/nodes/hhhhhhh2", n("PA three"));
        t.join("PA/root", opens([HB]));
    });
    let (got, read) = reads(&base, &taken);
    let want = "PA/nodes/hhhhhhh2 duplicateId PA/nodes/hhhhhhh2 PB/bench/hhhhhhh2";
    assert_eq!(got, [want]);
    assert_eq!(read.iter().find(other), None);
}

#[test]
fn t09_a_user_nodes_title_is_measured_everywhere() {
    let longer = |t: &mut Files| t.edit("user/nodes/vvvvvvv2", |node| node.title.push('x'));
    let at_6000 = |view: Option<&str>, at: &str, links: Vec<svapna_memory::Link>| {
        base().with(|t| {
            t.join(at, links);
            pad(t, view, at, 6_000);
        })
    };
    let a_root = base().with(|t| {
        t.join("PA/root", opens([V2]));
        // The entries of `aaaaaaa1` and `vvvvvvv2` are 58 and 60 bytes.
        for k in 0..8 {
            let id = nth('a', k);
            let left = 3_600 - 118 - 470 * k;
            let title = format!("{id}{}", "t".repeat(72));
            let node = if left >= 470 {
                fields(&title, &"s".repeat(200), &"w".repeat(160))
            } else {
                fields(&id, &"s".repeat(left - 39), "w")
            };
            t.add(&format!("PA/nodes/{id}"), node);
            t.join("PA/root", opens([id.as_str()]));
        }
    });
    for (base, want) in [
        (
            at_6000(Some("PA"), "PA/nodes/aaaaaaa2", opens([V2])),
            "PA/nodes/aaaaaaa2 openOutputTooLarge in PA 6001>6000",
        ),
        (
            at_6000(Some("PA"), "PA/nodes/aaaaaaa2", conflicts([V2])),
            "PA/nodes/aaaaaaa2 openOutputTooLarge in PA 6001>6000",
        ),
        (a_root, "PA/root rootTooLarge 3601>3600"),
        (
            at_6000(None, "user/nodes/vvvvvvv1", Vec::new()),
            "user/nodes/vvvvvvv1 openOutputTooLarge in none 6001>6000",
        ),
    ] {
        assert_valid(&base);
        assert_eq!(against(&base, &base.with(longer)), [want]);
    }
}

#[test]
fn t09_a_project_link_into_the_users_scope() {
    let base = base().with(|t| {
        t.join("PB/nodes/bbbbbbb1", conflicts([V2]));
        t.edit("PA/nodes/aaaaaaa2", |node| node.title = "PA 2".to_owned());
        t.edit("PB/nodes/bbbbbbb1", |node| node.title = "PB 1".to_owned());
        pad(t, Some("PB"), "user/nodes/vvvvvvv2", 6_000);
        // PA's entry line is a byte longer than PB's, so the view is over by one.
        t.edit("PA/nodes/aaaaaaa2", |node| node.title = "PA 22".to_owned());
    });
    assert_valid(&base);
    let next = base.with(|t| t.join("PA/nodes/aaaaaaa2", conflicts([V2])));
    let want = ["user/nodes/vvvvvvv2 openOutputTooLarge in PA 6001>6000"];
    assert_eq!(against(&base, &next), want);
    let (_, read) = reads(&base, &next);
    assert_eq!(read.iter().find(|at| at.starts_with("PB/")), None);
}

#[test]
fn t09_a_deleted_user_node_names_every_linking_file() {
    let base = base().with(|t| {
        t.join("PA/root", opens([V2]));
        t.join("PA/nodes/aaaaaaa2", conflicts([V2]));
        let links = opens([V2]);
        t.edit("PB/nodes/bbbbbbb1", |node| {
            *node = NodeFile {
                links,
                ..node.clone()
            }
        });
    });
    assert_valid(&base);
    let next = base.with(|t| {
        t.edit("user/nodes/vvvvvvv1", |node| node.links.clear());
        t.bury("user/nodes/vvvvvvv2");
    });
    let want = [
        "PA/nodes/aaaaaaa2 linkToTombstone #0 ->vvvvvvv2",
        "PA/root linkToTombstone #1 ->vvvvvvv2",
        "PB/nodes/bbbbbbb1 linkToTombstone #0 ->vvvvvvv2",
    ];
    assert_eq!(against(&base, &next), want);
}
