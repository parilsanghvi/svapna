//! The memories the cases start from, the section's fixed texts, and the test's own builder of it.

use std::sync::OnceLock;

use serde_json::json;
use svapna_memory::{CodeRef, CommitId, Kind, Link, NodeFile, render_entry};

use crate::build::{Files, code_ref, conflicts, evidence, fields, named_ref, nth, opens};
use crate::h::{Change, From, Lab, NewCommit, Template, Texts, put, put_file};
use crate::nodes::ROOT_USER;

/// TXT-PARA.
pub const PARA: &str = r"Notes svapna kept from past work. Each line is one memory: id, title, summary, and when to open it. Open one with memory_open when it fits the task. If a memory shaped your work, call memory_applied with its id before finish_task. In memory text, \u003c, \u003e and \u0026 stand for <, > and &.";
/// TXT-PARA1, for a task without the memory tools.
pub const PARA_ALONE: &str = r"Notes svapna kept from past work. Each line is one memory: id, title, summary, and when to open it. In memory text, \u003c, \u003e and \u0026 stand for <, > and &.";
/// TXT-CUT.
pub const CUT: &str = "[cut: more memories than fit]";
/// HB.
pub const HEADING: &str = "\n\n## Memory\n\n";
pub const USER: &str = "About the user:";
pub const PROJECT: &str = "About this project:";
pub const CANARY: &str = "NODE-TEXT";

pub const U1: &str = "7k2m9qxa";
pub const U2: &str = "p8d2r7wc";
pub const U3: &str = "t5v6w7y8";
pub const A1: &str = "0d4vh8tr";
pub const A2: &str = "5b1n0wqe";
pub const A3: &str = "9c3t6fyz";
pub const A4: &str = "k3m9q2xa";
pub const B1: &str = "b7b7b7b7";

/// The section's body for these entry lines, joined as RS4 says.
pub fn body(user: &[String], project: &[String], cut: bool) -> String {
    let mut lines = vec![PARA.to_owned(), "<memory-root>".to_owned()];
    for (label, entries) in [(USER, user), (PROJECT, project)] {
        if !entries.is_empty() {
            lines.push(label.to_owned());
            lines.extend(
                entries
                    .iter()
                    .map(|line| line.trim_end_matches('\n').to_owned()),
            );
        }
    }
    if cut {
        lines.push(CUT.to_owned());
    }
    lines.push("</memory-root>".to_owned());
    lines.join("\n")
}

/// EST of a body with its heading.
pub fn est(body: &str) -> u64 {
    u64::try_from((HEADING.len() + body.len()).div_ceil(3)).expect("small")
}

/// The entry lines of these nodes of a tree.
pub fn lines(tree: &Files, at: &[&str]) -> Vec<String> {
    at.iter().map(|at| render_entry(&tree.node(at))).collect()
}

/// MEM's section in PA.
pub fn mem_in_pa() -> String {
    let tree = mem();
    body(
        &lines(&tree, &["user/nodes/7k2m9qxa", "user/nodes/p8d2r7wc"]),
        &lines(&tree, &["PA/nodes/0d4vh8tr", "PA/nodes/9c3t6fyz"]),
        false,
    )
}

fn node(text: [&str; 3], kind: Kind, links: Vec<Link>) -> NodeFile {
    NodeFile {
        kind,
        links,
        ..fields(text[0], text[1], text[2])
    }
}

/// MEM.
pub fn mem() -> Files {
    let mut t = Files::default();
    let prefer = Kind::UserPreference;
    let how = Kind::ProjectConvention;
    t.root("user", [U1, U2]);
    t.root("PA", [A1, U2, A3]);
    t.root("PB", [B1]);
    let canary = ["NODE-TEXT-CANARY", "s", "w"];
    for (at, text, kind, links) in [
        (
            "user/nodes/7k2m9qxa",
            [
                "Prefers small commits",
                "One change per commit, short messages.",
                "committing",
            ],
            prefer,
            opens([U3]),
        ),
        (
            "user/nodes/p8d2r7wc",
            [
                "Plain words in docs",
                "Short sentences, no jargon.",
                "writing docs",
            ],
            prefer,
            vec![],
        ),
        (
            "user/nodes/t5v6w7y8",
            [
                "Commit message style",
                "Say why, not what.",
                "writing a commit message",
            ],
            prefer,
            vec![],
        ),
        (
            "PA/nodes/0d4vh8tr",
            [
                "Snapshot tests need a flag",
                "Run the snapshot suite with UPDATE=0.",
                "a snapshot test fails",
            ],
            how,
            [opens([A2]), conflicts([A3])].concat(),
        ),
        (
            "PA/nodes/5b1n0wqe",
            [
                "Snapshot helpers",
                "Where the snapshot helpers live.",
                "changing a snapshot helper",
            ],
            Kind::ProjectPointer,
            vec![],
        ),
        (
            "PA/nodes/9c3t6fyz",
            [
                "Update snapshots freely",
                "Older advice: UPDATE=1 is fine locally.",
                "a snapshot test fails",
            ],
            how,
            opens([A4]),
        ),
        (
            "PA/nodes/k3m9q2xa",
            [
                "CI refuses new snapshots",
                "CI fails when a snapshot file changes.",
                "CI fails on snapshots",
            ],
            how,
            conflicts([A1]),
        ),
        ("PA/bench/00000000", canary, how, conflicts([A1])),
        ("PB/nodes/b7b7b7b7", canary, how, conflicts([U1])),
    ] {
        t.add(at, node(text, kind, links));
    }
    let commit = format!("3f9a1c0b77de{}", &"0123456789ab".repeat(3)[..28]);
    t.edit("PA/nodes/0d4vh8tr", |n| {
        n.code_refs = vec![
            CodeRef {
                commit: commit.clone(),
                ..named_ref("app/tests/snap.ts", "runSnapshots", "main")
            },
            CodeRef {
                commit,
                ..code_ref("docs/testing.md")
            },
        ];
        n.evidence = vec![evidence("PA", "NODE-TEXT-CANARY")];
        "Set UPDATE=0 && run `pnpm snap`.\n\nNever pass <update> in CI.\n".clone_into(&mut n.body);
    });
    t.old_tomb("PA/tombstones/zzzzzzzz");
    t
}

/// The scope and title of one of MEM's memories.
fn scope_and_title(id: &str) -> (&'static str, String) {
    let tree = mem();
    let at = |scope: &str| crate::build::full(&format!("{scope}/nodes/{id}"));
    let (scope, word) = if tree.0.contains_key(&at("user")) {
        ("user", "user")
    } else {
        ("PA", "project")
    };
    (word, tree.node(&format!("{scope}/nodes/{id}")).title)
}

pub fn title(id: &str) -> String {
    scope_and_title(id).1
}

/// These of MEM's memories as `taskFinished` names them.
pub fn named(ids: &[&str]) -> serde_json::Value {
    let one = |id: &&str| {
        let (scope, title) = scope_and_title(id);
        json!({ "id": id, "scope": scope, "title": title })
    };
    ids.iter().map(one).collect()
}

/// MEM-C: MEM with a text of its own in every text field, body and evidence item.
pub fn mem_c() -> Files {
    mem().with(|t| {
        for at in [
            "user/nodes/7k2m9qxa",
            "user/nodes/p8d2r7wc",
            "user/nodes/t5v6w7y8",
            "PA/nodes/0d4vh8tr",
            "PA/nodes/5b1n0wqe",
            "PA/nodes/9c3t6fyz",
            "PA/nodes/k3m9q2xa",
            "PA/bench/00000000",
            "PB/nodes/b7b7b7b7",
        ] {
            t.edit(at, |n| {
                let text = |field: &str| format!("{CANARY}-{}-{field}", n.id);
                (n.title, n.summary, n.open_when) = (text("title"), text("summary"), text("when"));
                n.body = format!("{}\n", text("body"));
                for item in &mut n.evidence {
                    item.snippet = format!("{CANARY}-{}-evidence", n.id);
                }
            });
        }
    })
}

/// MEM-0.
pub fn mem_0() -> Files {
    let mut t = Files::default();
    t.root("user", []);
    t
}

/// MEM-ROOTS.
pub fn mem_roots() -> Files {
    mem_0().with(|t| t.root("PA", []))
}

/// MEM-X.
pub fn mem_x() -> Files {
    mem().with(|t| t.root("PA", [A1, U2, A3, U3]))
}

/// MEM-P.
pub fn mem_p() -> Files {
    let mut t = mem_0();
    let all = mem();
    t.root("PA", [A1, A3]);
    for id in [A1, A2, A3, A4] {
        let at = format!("PA/nodes/{id}");
        t.add(&at, all.node(&at));
    }
    t
}

/// MEM with PB's memories alone.
pub fn mem_other() -> Files {
    mem_0().with(|t| {
        t.root("PB", [B1]);
        t.add(
            "PB/nodes/b7b7b7b7",
            node(["Other", "s", "w"], Kind::ProjectConvention, vec![]),
        );
    })
}

/// A node whose entry line is this many bytes, with a title of its own when three or more are its texts'.
pub fn of_size(name: &str, bytes: usize) -> NodeFile {
    let rest = bytes - 30;
    let title = rest.min(40);
    let when = (rest - title).min(20);
    let summary = rest - title - when;
    let kind = Kind::ProjectConvention;
    let mut own = format!("{name:t<40}");
    own.truncate(title);
    let text = [own, "s".repeat(summary), "w".repeat(when)];
    node([&text[0], &text[1], &text[2]], kind, vec![])
}

/// Entries of these sizes below the user's and PA's roots.
pub fn sized(user: &[usize], project: &[usize]) -> Files {
    let mut t = Files::default();
    for (scope, letter, sizes) in [("user", 'g', user), ("PA", 'h', project)] {
        let ids: Vec<String> = (0..sizes.len()).map(|n| nth(letter, n)).collect();
        t.root(scope, ids.iter().map(String::as_str));
        for (n, (id, size)) in ids.iter().zip(sizes).enumerate() {
            let name = format!("{letter}{n:02}");
            t.add(&format!("{scope}/nodes/{id}"), of_size(&name, *size));
        }
    }
    t
}

/// MEM-CAP.
pub fn mem_cap() -> Files {
    sized(&[180; 10], &[180; 20])
}

/// The tree with every memory of these scopes deleted by the user.
pub fn emptied(tree: &Files, scopes: &[&str]) -> Files {
    tree.with(|t| {
        let paths: Vec<_> = t.0.keys().cloned().collect();
        for path in paths {
            let at = crate::build::short(path.as_str());
            let (scope, rest) = at.split_once('/').expect("a scope");
            if scopes.contains(&scope) && rest.starts_with("nodes/") {
                t.unlink(path.id().as_str());
                t.bury(&at);
            }
        }
    })
}

fn only_root() -> Texts {
    [("user/root.md".to_owned(), ROOT_USER.to_owned())].into()
}

/// The changes a fixture commit makes to `old` to hold `new`.
pub fn between(old: &Files, new: &Files) -> Vec<Change> {
    let put = new
        .0
        .iter()
        .filter(|(path, bytes)| old.0.get(*path) != Some(*bytes))
        .map(|(path, bytes)| put_file(path.as_str(), bytes));
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    put.chain(gone.map(|path| Change::Remove(path.to_string())))
        .collect()
}

/// A home whose memory holds this tree in one commit, not yet recorded as trusted.
pub fn unrecorded(label: &str, tree: &Files) -> Lab {
    static BASE: Template = OnceLock::new();
    let mut lab = Lab::copy(label, &BASE, only_root);
    let all = NewCommit::new(From::Nothing, "fixture\n", between(&Files::default(), tree));
    lab.mem.commit = lab.import(&[all])[0];
    lab.set_live(lab.mem.commit);
    lab
}

/// The same, trusted.
pub fn trusted(label: &str, tree: &Files) -> Lab {
    let lab = unrecorded(label, tree);
    record(&lab, lab.mem.commit);
    lab
}

/// Writes the state file as svapna would.
pub fn record(lab: &Lab, last: CommitId) {
    let state = json!({
        "v": 1,
        "last": last.to_string(),
        "pending": null,
        "at": "2026-12-18T10:00:00Z",
    });
    put(&lab.home.join("memory.state.json"), format!("{state}\n"));
}

/// Commits `new` on top of `from`, which holds `old`, as someone else would, and puts it on `live`.
pub fn outside(lab: &Lab, from: CommitId, old: &Files, new: &Files) -> CommitId {
    let commit = NewCommit::new(From::At(from), "outside\n", between(old, new));
    let commit = lab.import(&[commit])[0];
    lab.set_live(commit);
    commit
}
