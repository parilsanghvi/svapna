//! A check of only what a change can affect finds what a check of the whole tree finds (T-M2-10).

use std::collections::BTreeSet;

use svapna_memory::{
    CheckHook, MemoryChecker, MemoryPath, NodeFile, PathKind, Rel, ScopeKind, Tombstone,
};

use crate::build::*;
use crate::judge::*;
use crate::nodes::{Rng, stamp};
use crate::oracle::{self, pad};
use crate::rows::KNOWN;
use crate::secrets::RV1;

const PROJECTS: [(&str, char); 3] = [("PA", 'a'), ("PB", 'b'), ("PC", 'c')];

/// A node whose entry line is 445 bytes, every field near its cap.
fn wide(id: &str) -> NodeFile {
    let title = format!("{id}{}", "t".repeat(67));
    fields(&title, &"s".repeat(190), &"w".repeat(150))
}

/// The user scope and three projects, their roots within 40 bytes of the cap and many outputs within 100.
fn near_the_caps(rng: &mut Rng, holds_a_value: bool) -> Files {
    let mut t = Files::default();
    let user: Vec<String> = (0..8).map(|k| nth('v', k)).collect();
    t.root("user", user[..4].iter().map(String::as_str));
    for (k, id) in user.iter().enumerate() {
        let at = format!("user/nodes/{id}");
        t.add(&at, if k < 4 { wide(id) } else { n(id) });
        if k >= 4 {
            t.join(&format!("user/nodes/{}", user[k - 4]), opens([id.as_str()]));
        }
    }
    t.join("user/nodes/v0000003", conflicts(["v0000002"]));
    t.old_tomb("user/tombstones/v000000g");
    for (scope, letter) in PROJECTS {
        let ids: Vec<String> = (0..10).map(|k| nth(letter, k)).collect();
        t.root(scope, ids[..7].iter().map(String::as_str));
        t.join(&format!("{scope}/root"), opens(["v0000000"]));
        for (k, id) in ids.iter().enumerate() {
            let at = format!("{scope}/nodes/{id}");
            t.add(&at, if k < 7 { wide(id) } else { n(id) });
            if k >= 7 {
                t.join(
                    &format!("{scope}/nodes/{}", ids[k - 7]),
                    opens([id.as_str()]),
                );
            }
        }
        let at = |k: usize| format!("{scope}/nodes/{}", ids[k]);
        t.join(&at(1), opens(["v0000001"]));
        t.join(&at(3), conflicts([ids[4].as_str(), "v0000001"]));
        t.join(&at(5), conflicts(["v0000005"]));
        t.edit(&at(8), |node| node.code_refs = vec![code_ref("src/a.ts")]);
        t.add(&format!("{scope}/bench/{letter}000000h"), n("benched"));
        t.old_tomb(&format!("{scope}/tombstones/{letter}000000g"));
        if holds_a_value {
            t.edit(&at(9), |node| node.body = format!("{RV1}\n"));
        }
        for k in [0, 1, 4] {
            pad(&mut t, Some(scope), &at(k), 5_900 + rng.below(101));
        }
    }
    for id in ["v0000001", "v0000005"] {
        let at = format!("user/nodes/{id}");
        t.edit(&at, |node| "a\n".clone_into(&mut node.body));
        let size = |scope: &&str| oracle::open(&t, Some(scope), &t.node(&at)).len();
        let largest = ["PA", "PB", "PC"].into_iter().max_by_key(size);
        pad(&mut t, largest, &at, 5_900 + rng.below(101));
    }
    t
}

fn any(t: &Files, rng: &mut Rng, kind: PathKind) -> Option<String> {
    let paths: Vec<_> = t.0.keys().filter(|path| path.kind() == kind).collect();
    (!paths.is_empty()).then(|| short(rng.pick(&paths).as_str()))
}

fn any_node(t: &Files, rng: &mut Rng) -> String {
    any(t, rng, PathKind::Node).expect("a node")
}

/// Changes some node.
fn alter(t: &mut Files, rng: &mut Rng, change: impl FnOnce(&mut NodeFile)) {
    let at = any_node(t, rng);
    t.edit(&at, change);
}

fn any_id(t: &Files, rng: &mut Rng) -> String {
    let paths: Vec<_> = t.0.keys().collect();
    rng.pick(&paths).id().to_string()
}

fn scope_and_id(at: &str) -> (String, String) {
    let parts: Vec<&str> = at.split('/').collect();
    (parts[0].to_owned(), parts[2].to_owned())
}

/// Moves a file to another folder, its links kept.
fn carry(t: &mut Files, from: &str, to: &str) {
    let node = t.node(from);
    t.gone(from);
    t.add(to, node);
}

/// Fills a wide node's fields, which adds 25 bytes to its entry line.
fn longer(node: &mut NodeFile) {
    node.title.push_str("ttttt");
    node.summary.push_str("ssssssssss");
    node.open_when.push_str("wwwwwwwwww");
}

type Move = fn(&mut Files, &mut Rng);

/// Changes that leave a valid tree valid.
const SAFE: &[Move] = &[
    |t, rng| alter(t, rng, |node| node.pinned = !node.pinned),
    |t, rng| {
        let c = *rng.pick(&['x', 'y', 'z']);
        alter(t, rng, |node| {
            node.title.pop();
            node.title.push(c);
        });
    },
    |t, rng| alter(t, rng, |node| node.body.clear()),
    |t, rng| alter(t, rng, |node| node.code_refs.clear()),
    |t, rng| alter(t, rng, |node| "w".clone_into(&mut node.open_when)),
    |t, rng| {
        let (scope, letter) = *rng.pick(&PROJECTS);
        let at = format!("{scope}/nodes/{letter}0000008");
        if t.0.contains_key(&full(&at)) {
            t.edit(&at, |node| node.code_refs = vec![code_ref("src/b.ts")]);
        }
    },
    |t, rng| {
        let (scope, letter) = *rng.pick(&PROJECTS);
        let id = format!("{letter}0000009");
        let at = format!("{scope}/nodes/{id}");
        if t.0.contains_key(&full(&at)) {
            t.bury(&at);
            t.unlink(&id);
        }
    },
    |t, rng| {
        let (scope, letter) = *rng.pick(&PROJECTS);
        let id = format!("{letter}000000g");
        if t.0.contains_key(&full(&format!("{scope}/tombstones/{id}"))) {
            t.gone(&format!("{scope}/tombstones/{id}"));
            t.add(&format!("{scope}/nodes/{id}"), n(&id));
            t.join(
                &format!("{scope}/nodes/{letter}0000006"),
                opens([id.as_str()]),
            );
        }
    },
];

/// Changes that can break something, near or far from the file they change.
const WILD: &[Move] = &[
    |t, rng| {
        let more = "t".repeat(1 + rng.below(6));
        alter(t, rng, |node| node.title.push_str(&more));
    },
    |t, rng| {
        let more = "s".repeat(1 + rng.below(60));
        alter(t, rng, |node| node.summary.push_str(&more));
    },
    |t, rng| {
        let more = "w".repeat(1 + rng.below(20));
        alter(t, rng, |node| node.open_when.push_str(&more));
    },
    |t, _| t.edit("user/nodes/v0000000", longer),
    |t, rng| {
        let (scope, letter) = *rng.pick(&PROJECTS);
        for k in 5..7 {
            let at = format!("{scope}/nodes/{}", nth(letter, k));
            if t.0.contains_key(&full(&at)) {
                t.edit(&at, longer);
            }
        }
    },
    |t, _| {
        t.edit("user/nodes/v0000001", |node| {
            node.open_when.push_str("wwwwww");
        });
    },
    |t, rng| {
        let count = 700 + rng.below(400);
        alter(t, rng, |node| {
            node.body = format!("{}\n", "<".repeat(count));
        });
    },
    |t, rng| {
        let to = any_id(t, rng);
        let rel = *rng.pick(&[Rel::Open, Rel::Conflicts]);
        alter(t, rng, |node| node.links.push(link(&to, rel)));
    },
    |t, rng| {
        let to = *rng.pick(&["v0000001", "v0000005", "v0000002"]);
        alter(t, rng, |node| node.links.extend(conflicts([to])));
    },
    |t, rng| {
        let to = any_id(t, rng);
        t.join("user/nodes/v0000006", opens([to.as_str()]));
    },
    |t, rng| {
        let (scope, _) = *rng.pick(&PROJECTS);
        let to = *rng.pick(&["a0000005", "b0000005", "c0000005", "a000000h", "b000000g"]);
        alter(t, rng, |node| node.links.extend(opens([to, NOWHERE])));
        t.join(&format!("{scope}/root"), conflicts([to]));
    },
    |t, rng| {
        let at = any_node(t, rng);
        let (_, id) = scope_and_id(&at);
        t.join(&at, opens([id.as_str(), id.as_str(), "root"]));
    },
    |t, rng| {
        alter(t, rng, |node| {
            node.links.pop();
        });
    },
    |t, rng| {
        let at = any_node(t, rng);
        t.bury(&at);
    },
    |t, rng| {
        let at = any_node(t, rng);
        t.gone(&at);
        t.unlink(&scope_and_id(&at).1);
    },
    |t, rng| {
        if let Some(at) = any(t, rng, PathKind::Tombstone) {
            t.gone(&at);
            let id = scope_and_id(&at).1;
            t.add(&at.replace("tombstones", "nodes"), n(&id));
        }
    },
    |t, rng| {
        let at = any_node(t, rng);
        let bench = at.replace("nodes", "bench");
        if !t.0.contains_key(&full(&bench)) {
            carry(t, &at, &bench);
        }
        if rng.flag() {
            t.unlink(&scope_and_id(&at).1);
        }
    },
    |t, rng| {
        if let Some(at) = any(t, rng, PathKind::Bench) {
            carry(t, &at, &at.replace("bench", "nodes"));
        }
    },
    |t, rng| {
        let at = any_node(t, rng);
        let (scope, _) = scope_and_id(&at);
        let title = t.node(&at).title.to_uppercase();
        let same =
            |path: &&MemoryPath| path.kind() == PathKind::Node && *path.scope() == scope_of(&scope);
        let all: Vec<_> = t.0.keys().filter(same).map(|p| short(p.as_str())).collect();
        t.edit(rng.pick(&all), |node| node.title = title);
    },
    |t, rng| {
        let path = *rng.pick(&["src/gone.ts", "../x", ".env", "keys/a.pem", "a//b"]);
        let branch = *rng.pick(&["main", "-x", "a b"]);
        let short_commit = rng.flag();
        alter(t, rng, |node| {
            node.code_refs.push(named_ref(path, "run", branch));
            if short_commit {
                node.code_refs[0].commit.pop();
            }
        });
    },
    |t, _| {
        t.edit("user/nodes/v0000007", |node| {
            node.code_refs = vec![code_ref("a"); 2];
        });
    },
    |t, rng| alter(t, rng, |node| node.summary = format!("s {RV1}")),
    |t, rng| {
        if let Some(at) = any(t, rng, PathKind::Root) {
            t.gone(&at);
        }
    },
    |t, rng| {
        let at = any_node(t, rng);
        let (scope, id) = scope_and_id(&at);
        let to = if scope == "PB" { "PC" } else { "PB" };
        let folder = *rng.pick(&["nodes", "bench"]);
        carry(t, &at, &format!("{to}/{folder}/{id}"));
        t.unlink(&id);
    },
    |t, rng| {
        let id = any_id(t, rng);
        if id != "root" {
            t.add(&format!("PC/bench/{id}"), n("copied"));
        }
    },
    |t, rng| {
        let scope = *rng.pick(&[ScopeKind::User, ScopeKind::Project]);
        alter(t, rng, |node| node.scope = scope);
    },
    |t, rng| {
        let project = *rng.pick(&["PA", "PB"]);
        let count = 1 + rng.below(6);
        alter(t, rng, |node| {
            node.evidence = vec![evidence(project, "seen"); count];
        });
    },
    |t, rng| {
        let count = rng.below(2);
        t.edit("user/nodes/v0000004", |node| {
            node.author = dream();
            node.evidence = vec![evidence("PA", "seen"); count];
        });
        alter(t, rng, |node| node.author = dream());
    },
    |t, rng| {
        alter(t, rng, |node| {
            node.immune = true;
            node.open_when.clear();
        });
    },
    |t, rng| alter(t, rng, |node| node.title.push('\u{202E}')),
    |t, rng| {
        if let Some(at) = any(t, rng, PathKind::Tombstone) {
            let mut gone = Tombstone::for_node(&n("NODE-TEXT gone"), deleted());
            gone.deleted = stamp("2026-12-19T10:00:00Z");
            t.tomb(&at, gone);
        }
    },
    |t, rng| {
        let at = any_node(t, rng);
        t.bury(&at);
        t.unlink(&scope_and_id(&at).1);
        t.old_tomb(&at.replace("nodes", "tombstones"));
    },
    |t, rng| {
        let gone = named_ref("src/gone.ts", "run", "main");
        alter(t, rng, |node| node.code_refs.push(gone));
    },
];

/// Every LK, SZ, SC and CR code a change set here can cause.
const CODES: [&str; 37] = [
    "duplicateId",
    "linkTargetMissing",
    "linkToBench",
    "linkToTombstone",
    "linkToOtherProject",
    "userLinksToProject",
    "linkToRoot",
    "selfLink",
    "duplicateLink",
    "rootLinkKind",
    "orphan",
    "rootMissing",
    "duplicateTitle",
    "rootRemoved",
    "idVanished",
    "idMoved",
    "tombstoneMismatch",
    "tombstoneChanged",
    "tooLong",
    "tooMany",
    "empty",
    "openOutputTooLarge",
    "rootTooLarge",
    "badCharacter",
    "wrongScope",
    "foreignEvidence",
    "userScopeNeedsUser",
    "evidenceMissing",
    "reservedField",
    "secret",
    "codeRefOnUserNode",
    "badRefPath",
    "secretRefPath",
    "badRefBranch",
    "badRefCommit",
    "duplicateRef",
    "codeRefNotFound",
];

#[test]
fn t10_the_shortcut_equals_a_whole_check() {
    let mut rng = Rng::new(0x1001);
    let bases: Vec<Files> = (0..8)
        .map(|k| near_the_caps(&mut rng, k % 3 == 2))
        .collect();
    for base in &bases {
        assert_valid(base);
    }
    let mut seen = BTreeSet::new();
    let (mut none, mut some) = (0, 0);
    for case in 0..200 {
        let base = rng.pick(&bases);
        let mut next = base.clone();
        if case % 5 < 2 {
            for _ in 0..=rng.below(3) {
                rng.pick(SAFE)(&mut next, &mut rng);
            }
        } else {
            WILD[case % WILD.len()](&mut next, &mut rng);
            for _ in 0..rng.below(3) {
                rng.pick(WILD)(&mut next, &mut rng);
            }
        }
        // `check` compares it with a whole check, both from a cold cache.
        let got = check(&next, Some(base), KNOWN);
        let warm = MemoryChecker::new();
        assert_eq!(warm.check(&base.view(), None, &values(&[]), None, None), []);
        let refs = gathered(&next);
        let again = warm.check(
            &next.view(),
            Some(&base.view()),
            &values(KNOWN),
            Some(&refs),
            None,
        );
        assert_eq!(again, got, "case {case}");
        *(if got.is_empty() { &mut none } else { &mut some }) += 1;
        seen.extend(got.iter().map(|problem| problem.code));
    }
    assert!(none >= 60 && some >= 60, "{none} without and {some} with");
    let missing: Vec<_> = CODES.iter().filter(|code| !seen.contains(*code)).collect();
    assert!(missing.is_empty(), "never seen: {missing:?}");
}
