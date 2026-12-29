//! Svapna's own history: each commit as a task, then undone, then followed by what really came after it (T-D2-67).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;
use svapna_dream::{Days, LedgerState, look};
use svapna_store::git::modes::GuardedGit;

use crate::h::{files_below, put, real_inner};
use crate::rec::*;
use crate::repo::*;

const TASKS: usize = 350;
const AFTER: usize = 30;

/// A commit of the test's, whose tree is given apart.
fn plain(at: &str) -> Commit {
    Commit {
        tree: Tree::default(),
        at: [at, at].map(str::to_owned),
        from: None,
        merged: None,
        message: "real".to_owned(),
    }
}

/// The folders and files at the top of a commit, `crates` left out, for `git fast-import`.
fn top(own: &Path, commit: &str) -> String {
    let mut lines = String::new();
    for line in hg(own, &["ls-tree", commit]).lines() {
        let (about, name) = line.split_once('\t').expect("an entry");
        let about: Vec<&str> = about.split(' ').collect();
        if name != "crates" {
            lines.push_str(&format!("M {} {} {name}\n", about[0], about[2]));
        }
    }
    lines
}

/// One task and the user's commits after it, by their marks.
struct Line {
    commit: String,
    undone: bool,
    own: [usize; 2],
    head: usize,
}

#[test]
#[ignore = "on demand: svapna's own history, whose hits are read by hand"]
fn t67_real_history() {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let most = format!("-{TASKS}");
    let log = [
        "log",
        "--no-merges",
        "--topo-order",
        "--format=%H %P",
        &most,
    ];
    let log = hg(&own, &log);
    let all: Vec<[String; 2]> = log
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(commit, parent)| [parent, commit].map(|id| top(&own, id)))
        .collect();
    let ids: Vec<&str> = log.lines().map(|line| &line[..10]).collect();
    let mut stream = Stream::default();
    let mut lines = Vec::new();
    for (n, [before, after]) in all.iter().enumerate().filter(|(_, [a, b])| a != b) {
        for undone in [true, false] {
            let (row, branch) = (lines.len(), format!("row/{}", lines.len()));
            let job = format!("job/{row}");
            let start = stream.commit_of(&job, &plain(C0), &[], before);
            let made = stream.commit_of(&job, &plain(C0), &[start], after);
            let old = stream.commit_of(&branch, &plain(C0), &[], before);
            let mut last = stream.commit_of(&branch, &plain(C0), &[old], after);
            let head = last;
            let next: Vec<&[String; 2]> = all[n.saturating_sub(AFTER)..n].iter().rev().collect();
            let later = if undone { Vec::new() } else { next };
            for [from, to] in later {
                // Dated before the files came, so that only the real commit is judged.
                last = stream.commit_of(&branch, &plain(C0), &[last], from);
                last = stream.commit_of(&branch, &plain(U1), &[last], to);
            }
            if undone {
                stream.commit_of(&branch, &plain(U1), &[last], before);
            }
            let commit = ids[n].to_owned();
            lines.push(Line {
                commit,
                undone,
                own: [start, made],
                head,
            });
        }
    }
    let pc = Pc::new("d67");
    let repo = pc.nights.home.lab.dir.join("repos/co");
    for (path, bytes) in files_below(&own.join(".git/objects")) {
        put(&repo.join(".git/objects").join(path), bytes);
    }
    let made = stream.import(&repo.join(".git"));
    let mut state = LedgerState::default();
    let worked = days(&["2026-12-15", "2026-12-16", "2026-12-17"]);
    for (row, line) in lines.iter().enumerate() {
        let project = row_project(row + 1);
        state.days.insert(prj(&project), Days(worked.clone()));
        let chat = pc.chat(&project);
        let place = json!({
            "kind": "clone", "state": "ready", "createdAt": STARTED,
            "path": repo.display().to_string(), "checkout": repo.display().to_string(),
        });
        let place = serde_json::from_value(place).expect("a workspace record");
        pc.store.write_workspace(&chat, &place).expect("workspace");
        let [start, commit] = line.own.map(|mark| made[mark - 1].clone());
        let id = tk(100_000 + row);
        pc.task_with(&chat, &id, [STARTED, ENDED], "agent", "P", |record| {
            record["startCommit"] = json!(start);
            record["commit"] = json!(commit);
        });
        let head = &made[line.head - 1];
        pc.record(
            &chat,
            json!({
                "type": "broughtBack", "taskIds": [id], "branch": format!("row/{row}"),
                "headCommit": head, "hashes": {}, "at": BROUGHT, "paths": [],
            }),
        );
    }
    pc.clock.set(NOW);
    let store = pc.reopened();
    let facts = svapna_dream::Facts::read(&store, &state, &*pc.clock).expect("the facts");
    let git = GuardedGit::new(
        Some(real_inner()),
        pc.root().to_path_buf(),
        pc.clock.clone(),
    );
    let looked = look(&store, &state, &facts, &git, &*pc.clock, &Never);
    let found: BTreeMap<_, _> = looked.evidence.undone.iter().cloned().collect();
    assert_eq!(looked.evidence.looked.len(), lines.len());
    let mut counts = [0; 3];
    for (row, line) in lines.iter().enumerate() {
        let by = found.get(&tk(100_000 + row)).copied();
        match (line.undone, by) {
            (true, UNDONE) => counts[0] += 1,
            (true, by) => {
                counts[if by == OLD_LINES { 1 } else { 2 }] += 1;
                println!("(a) {}: {by:?}", line.commit);
            }
            (false, NONE) => {}
            (false, by) => println!("(b) {}: {by:?}", line.commit),
        }
    }
    println!(
        "{counts:?} undone, oldLines and none of {}",
        lines.len() / 2
    );
    let all = lines.len() / 2;
    assert!(counts[0] * 100 >= all * 85, "{counts:?}");
    assert!((counts[0] + counts[1]) * 100 >= all * 95, "{counts:?}");
}
