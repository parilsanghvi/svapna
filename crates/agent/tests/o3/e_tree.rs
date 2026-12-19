//! K1's split into taking a tree and committing it (L2, T1, T2, Z4): T-O3-02, 06, 38 and 54.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_agent::workspace::{self, ChangedPath, TakenTree, WorkspaceEnv};
use svapna_store::ChatId;

use crate::lab::{Lab, TASK, put, read};

fn take(env: &WorkspaceEnv, lab: &Lab, chat: &ChatId, start: &str) -> TakenTree {
    workspace::take_tree(env, &lab.store, chat, Some(start), None).expect("take_tree")
}

fn paths(changes: &[ChangedPath]) -> Vec<String> {
    changes
        .iter()
        .map(|c| format!("{:?} {}", c.status, c.path))
        .collect()
}

/// T-O3-06, 38 (T1, T2, Z4): taking a tree moves nothing the agent sees, uses svapna's kept index each time, and what is committed is the tree taken, not what came after.
#[test]
fn t38_the_tree_taken_is_the_tree_committed() {
    let lab = Lab::new("o3-t38");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let start = rec.baseline_commit.expect("baseline");
    put(&clone, "src/a.txt", "agent\n");
    put(&clone, "src/n.txt", "new\n");
    lab.hg(&clone, &["add", "src/a.txt"]);
    let index = clone.join(".git").join("index");
    let (staged, head) = (read(&index), lab.hg(&clone, &["rev-parse", "HEAD"]));
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let first = take(&env, &lab, &chat, &start);
    assert!(!first.is_start());
    put(&clone, "src/a.txt", "check\n");
    let second = take(&env, &lab, &chat, &start);
    assert_eq!(read(&index), staged, "the clone's own index");
    assert_eq!(lab.hg(&clone, &["rev-parse", "HEAD"]), head);

    let staging: Vec<Value> = spy
        .calls()
        .into_iter()
        .filter(|c| {
            matches!(
                c["sub"].as_str(),
                Some("update-index" | "add" | "write-tree")
            )
        })
        .collect();
    assert!(staging.len() >= 2, "{staging:#?}");
    let used: std::collections::BTreeSet<PathBuf> = staging
        .iter()
        .map(|c| PathBuf::from(c["env"]["GIT_INDEX_FILE"].as_str().expect("an index")))
        .collect();
    assert_eq!(used.len(), 1, "one kept index: {used:?}");
    let kept = used.first().expect("one");
    assert!(kept.exists() && !kept.starts_with(&clone), "{kept:?}");
    let emptied = spy.calls().iter().any(|c| {
        c["sub"] == "read-tree"
            && c["args"]
                .as_array()
                .is_some_and(|a| a.contains(&json!("--empty")))
    });
    assert!(!emptied);

    let between = workspace::changed_between(&env, &lab.store, &chat, &first, &second);
    assert_eq!(paths(&between.expect("diff")), ["Modified src/a.txt"]);
    put(&clone, "src/a.txt", "late\n");
    put(&clone, "late.txt", "late\n");
    let done = workspace::commit_taken(
        &env,
        &lab.store,
        &chat,
        Some(&start),
        TASK,
        "m",
        &second,
        None,
    )
    .expect("commit_taken");
    let commit = done.commit.expect("commit");
    let tree = lab.hg(&clone, &["rev-parse", &format!("{commit}^{{tree}}")]);
    assert_eq!(tree.trim(), second.tree());
    assert_eq!(paths(&done.changed), paths(&second.changes));
    assert_eq!(
        lab.tree(&clone, &commit)["src/a.txt"].1,
        lab.blob_id(b"check\n")
    );
    assert_eq!(read(&clone.join("src/a.txt")), b"late\n");
    let status = lab.hg(&clone, &["status", "--porcelain"]);
    assert_eq!(
        status.lines().map(str::trim).collect::<Vec<_>>(),
        ["M src/a.txt", "?? late.txt"],
        "both are the next task's"
    );
}

/// T-O3-02 (L2): a tree taken and committed gives what K1 gives in one step.
#[test]
fn t02_the_split_equals_k1() {
    let lab = Lab::new("o3-t02");
    let _ = lab.r1();
    let change = |clone: &Path| {
        put(clone, "src/a.txt", "edited\n");
        put(clone, "added.txt", "added\n");
        std::fs::remove_file(clone.join("f.txt")).expect("delete");
    };
    let (one, rec, clone) = lab.ready();
    let start = rec.baseline_commit.expect("baseline");
    change(&clone);
    let whole = lab.commit(&one, Some(&start), "m").expect("commit_task");
    let (two, rec, other) = lab.ready();
    let base = rec.baseline_commit.expect("baseline");
    change(&other);
    let taken = take(&lab.env, &lab, &two, &base);
    let split = workspace::commit_taken(
        &lab.env,
        &lab.store,
        &two,
        Some(&base),
        TASK,
        "m",
        &taken,
        None,
    )
    .expect("commit_taken");
    let tree = |dir: &Path, commit: &Option<String>| {
        let commit = commit.as_ref().expect("commit");
        lab.hg(dir, &["rev-parse", &format!("{commit}^{{tree}}")])
    };
    assert_eq!(tree(&clone, &whole.commit), tree(&other, &split.commit));
    assert_eq!(paths(&whole.changed), paths(&split.changed));
    assert_eq!(whole.patch_id, split.patch_id);
    assert_eq!(whole.flags, split.flags);
}

/// T-O3-02 (L2, N12): the gate starts no process of its own and reads the config only through O1's book.
#[test]
fn t02_the_gates_sources() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.join("run").join("gate.rs")];
    for entry in std::fs::read_dir(src.join("gate")).expect("gate").flatten() {
        files.push(entry.path());
    }
    assert!(files.len() >= 4, "{files:?}");
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        for banned in [
            "Command::new",
            "std::process",
            "project_config_path",
            "project_config_state_path",
            "projects_dir",
            "config.toml",
        ] {
            assert!(!text.contains(banned), "{}: {banned}", file.display());
        }
    }
}

/// T-O3-54 (R1, Z5, K2; SQ3): only git's own lock files that a command can leave are deleted, and only files.
#[test]
fn t54_the_locks_cleared() {
    let lab = Lab::new("o3-t54");
    let _ = lab.r1();
    let (chat, _, clone) = lab.ready();
    let git = clone.join(".git");
    let gone = [
        "index.lock",
        "HEAD.lock",
        "config.lock",
        "packed-refs.lock",
        "refs/heads/svapna/x.lock",
        "refs/tags/a/b.lock",
    ];
    let kept = ["shallow.lock", "logs/HEAD.lock", "objects/info/x.lock"];
    for name in gone.iter().chain(&kept) {
        put(&git, name, "");
    }
    put(&clone, "work.lock", "the user's\n");
    let clear = || workspace::clear_stale_locks(&lab.env, &lab.store, &chat).expect("clear");
    assert_eq!(clear(), gone.len());
    for name in gone {
        assert!(!git.join(name).exists(), "{name}");
    }
    for name in kept {
        assert!(git.join(name).exists(), "{name}");
    }
    assert!(clone.join("work.lock").exists());
    assert_eq!(clear(), 0);
}
