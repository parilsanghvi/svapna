//! For each problem a write can cause, one change to the small tree that causes it.

use svapna_memory::{NodeFile, Rel, ScopeKind, Tombstone};

use crate::build::*;
use crate::judge::Values;
use crate::nodes::stamp;
use crate::secrets::RV1;
use crate::valid::*;

pub const KNOWN: Values<'static> = &[("GITHUB_TOKEN", RV1)];

const A2_AT: &str = "PA/nodes/aaaaaaa2";
const USER: &str = "user/nodes/vvvvvvv2";

fn links_to(t: &mut Files, at: &str, to: &str) {
    t.join(at, opens([to]));
}

fn a2(t: &mut Files, change: impl FnOnce(&mut NodeFile)) {
    t.edit(A2_AT, change);
}

/// Every code but `unreadable`, which no change can cause.
pub const ROWS: &[(&str, Edit)] = &[
    ("duplicateId", |t| t.add("PB/bench/aaaaaaa2", n("Again"))),
    ("linkTargetMissing", |t| links_to(t, A2_AT, NOWHERE)),
    ("linkToBench", |t| links_to(t, A2_AT, HA)),
    ("linkToTombstone", |t| links_to(t, A2_AT, GA)),
    ("linkToOtherProject", |t| links_to(t, A2_AT, B1)),
    ("userLinksToProject", |t| links_to(t, USER, A1)),
    ("linkToRoot", |t| links_to(t, A2_AT, "root")),
    ("selfLink", |t| links_to(t, A2_AT, A2)),
    ("duplicateLink", |t| links_to(t, "PA/nodes/aaaaaaa1", A2)),
    ("rootLinkKind", |t| {
        t.join("PA/root", vec![link(A1, Rel::Conflicts)]);
    }),
    ("orphan", |t| t.add("PA/nodes/k3m9q2xa", n("Alone"))),
    ("rootMissing", |t| {
        t.gone("PA/root");
    }),
    ("duplicateTitle", |t| {
        a2(t, |node| "PA one".clone_into(&mut node.title));
    }),
    ("rootRemoved", |t| t.gone("PC/root")),
    ("idVanished", |t| t.gone("PA/bench/hhhhhhh1")),
    ("idMoved", |t| {
        let node = t.node("PA/bench/hhhhhhh1");
        t.gone("PA/bench/hhhhhhh1");
        t.add("PB/bench/hhhhhhh1", node);
    }),
    ("tombstoneMismatch", |t| {
        t.old_tomb("PA/tombstones/zzzzzzzz");
    }),
    ("tombstoneChanged", |t| {
        let mut gone = Tombstone::for_node(&n("NODE-TEXT gone"), deleted());
        gone.deleted = stamp("2026-12-19T10:00:00Z");
        t.tomb("PA/tombstones/ggggggg1", gone);
    }),
    ("tooLong", |t| a2(t, |node| node.summary = "s".repeat(201))),
    ("tooMany", |t| {
        a2(t, |node| node.evidence = vec![evidence("PA", "seen"); 6]);
    }),
    ("empty", |t| a2(t, |node| node.open_when.clear())),
    ("openOutputTooLarge", |t| {
        a2(t, |node| node.body = format!("{}\n", "<".repeat(1_000)));
    }),
    ("rootTooLarge", |t| {
        for k in 0..8 {
            let id = nth('n', k);
            let title = format!("{id}{}", "t".repeat(72));
            let node = fields(&title, &"s".repeat(200), &"w".repeat(160));
            t.add(&format!("PA/nodes/{id}"), node);
            links_to(t, "PA/root", &id);
        }
    }),
    ("badCharacter", |t| {
        a2(t, |node| node.title.push('\u{202E}'));
    }),
    ("wrongScope", |t| a2(t, |node| node.scope = ScopeKind::User)),
    ("foreignEvidence", |t| {
        a2(t, |node| node.evidence = vec![evidence("PB", "seen")]);
    }),
    ("userScopeNeedsUser", |t| {
        t.edit(USER, |node| {
            node.author = dream();
            node.evidence = vec![evidence("PA", "seen")];
        });
    }),
    ("evidenceMissing", |t| a2(t, |node| node.author = dream())),
    ("reservedField", |t| a2(t, |node| node.immune = true)),
    ("secret", |t| a2(t, |node| node.body = format!("{RV1}\n"))),
    ("codeRefOnUserNode", |t| {
        t.edit(USER, |node| node.code_refs = vec![code_ref("src/a.ts")]);
    }),
    ("badRefPath", |t| {
        a2(t, |node| node.code_refs = vec![code_ref("../a")]);
    }),
    ("secretRefPath", |t| {
        a2(t, |node| node.code_refs = vec![code_ref(".env")]);
    }),
    ("badRefBranch", |t| {
        a2(t, |node| {
            node.code_refs = vec![named_ref("src/a.ts", "run", "-x")];
        });
    }),
    ("badRefCommit", |t| {
        a2(t, |node| {
            node.code_refs = vec![code_ref("src/a.ts")];
            node.code_refs[0].commit.pop();
        });
    }),
    ("duplicateRef", |t| {
        a2(t, |node| node.code_refs = vec![code_ref("src/a.ts"); 2]);
    }),
    ("codeRefNotFound", |t| {
        a2(t, |node| node.code_refs = vec![code_ref("src/gone.ts")]);
    }),
    ("moreProblems", |t| {
        a2(t, |node| node.links = opens(vec![NOWHERE; 60]));
    }),
];
