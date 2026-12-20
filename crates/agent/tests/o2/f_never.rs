//! A copied file is never in a tree svapna takes, whatever the agent does to the ignore rules: T-O2-25, 26, library half (I12).

use serde_json::json;
use svapna_agent::workspace::{Unbrought, check_unbrought};
use svapna_protocol::TaskFlag;

use crate::w::*;

const LIST: [&str; 2] = [".env", "node_modules/"];

/// The clone's `.gitignore` without the rules that hide the copied items.
fn unignore(clone: &std::path::Path) {
    let text = String::from_utf8(read(&clone.join(".gitignore"))).expect("utf-8");
    let kept: String = text
        .lines()
        .filter(|l| !LIST.contains(l))
        .fold(String::new(), |all, l| all + l + "\n");
    put(clone, ".gitignore", kept);
}

/// T-O2-25: a task that un-ignores the copied items, renames one in letter case and adds a file inside another commits none of them and says so (I12, P4).
#[test]
fn t25_unignored() {
    let w = W::new("t25");
    let done = w.copy(&LIST);
    let clone = done.clone();
    unignore(&clone);
    let (env, upper) = (clone.join("config/.env"), clone.join("config/.ENV"));
    std::fs::rename(env, clone.join("config/t")).expect("rename");
    std::fs::rename(clone.join("config/t"), upper).expect("rename");
    put(&clone, ".env.example", "API=\n");
    put(&clone, "node_modules/new.js", "SECRET-NEW\n");
    put(
        &clone,
        "packages/a/NODE_MODULES/deep/new.js",
        "SECRET-NEW\n",
    );
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    let changed: Vec<&str> = task.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(changed, [".env.example", ".gitignore"]);
    assert!(task.flags.contains(&TaskFlag::CopiedPathLeftOut));
    let commit = task.commit.expect("a commit");
    let status = w.lab.name_status(&clone, start.expect("start"), &commit);
    assert_eq!(status, ["A .env.example", "M .gitignore"]);
    w.no_secret_object(&clone);
    assert_eq!(read(&clone.join(".env")), ENV.as_bytes());
}

/// T-O2-25: while the copied items stay ignored, an edit elsewhere, or a new file inside one, raises no flag (I12, SQ4).
#[test]
fn t25_still_ignored() {
    let w = W::new("t25i");
    let done = w.copy(&LIST);
    let clone = done.clone();
    put(&clone, "src/app.js", "the agent\n");
    put(&clone, "node_modules/new.js", "new\n");
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    let changed: Vec<&str> = task.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(changed, ["src/app.js"]);
    assert_eq!(task.flags, []);
}

/// T-O2-25: the agent's own forced add and commit don't bring a copied file into the task's commit (I12, N3).
#[test]
fn t25_forced_add() {
    let w = W::new("t25f");
    let done = w.copy(&LIST);
    let clone = done.clone();
    put(&clone, "src/app.js", "the agent\n");
    w.lab.hg(&clone, &["add", "-f", ".env", "src/app.js"]);
    w.lab.hg(&clone, &["commit", "-q", "-m", "mine"]);
    w.lab.hg(&clone, &["add", "-f", "config/.env"]);
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    let commit = task.commit.expect("a commit");
    let tree = w.lab.tree(&clone, &commit);
    assert!(!tree.contains_key(".env") && !tree.contains_key("config/.env"));
    let start = start.expect("start");
    assert_eq!(w.lab.name_status(&clone, start, &commit), ["M src/app.js"]);
    for (path, text) in [(".env", ENV), ("config/.env", ENV_2)] {
        assert_eq!(read(&clone.join(path)), text.as_bytes(), "{path}");
    }
}

/// T-O2-26: a discard gives the ignore rules back and keeps the copied files, though they weren't ignored when it ran, or were in the index (I12, D1).
#[test]
fn t26_discard() {
    let w = W::new("t26");
    let done = w.copy(&LIST);
    let clone = done.clone();
    let start = done.rec.baseline_commit.as_deref();
    let rules = read(&clone.join(".gitignore"));
    let modules = sizes(&clone, "node_modules");
    for force in [false, true] {
        unignore(&clone);
        put(&clone, "mine.txt", "mine\n");
        if force {
            w.lab.hg(&clone, &["add", "-f", ".env", "node_modules"]);
        }
        w.lab.discard(&done.chat, start).expect("discard");
        assert_eq!(read(&clone.join(".gitignore")), rules);
        assert!(!clone.join("mine.txt").exists());
        for (path, text) in [(".env", ENV), ("config/.env", ENV_2)] {
            assert_eq!(read(&clone.join(path)), text.as_bytes(), "{path} {force}");
        }
        assert_eq!(sizes(&clone, "node_modules"), modules, "{force}");
    }
}

/// T-O2-26: copied files that are no longer ignored and in no commit don't count as uncommitted work at a delete, and other files still do (I12, X2).
#[test]
fn t26_delete_check() {
    let w = W::new("t26d");
    let done = w.copy(&LIST);
    let clone = done.clone();
    let check = || check_unbrought(&w.lab.env, &w.lab.store, &done.chat);
    unignore(&clone);
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    assert!(task.flags.contains(&TaskFlag::CopiedPathLeftOut));
    w.lab.record_task(&done.chat, TASK, start, &task);
    let brought = json!({ "type": "broughtBack", "taskId": TASK, "taskIds": [TASK] });
    let brought = brought.as_object().expect("object");
    w.lab
        .store
        .append_task(&done.chat, brought)
        .expect("append");
    assert_eq!(check(), Unbrought::Clear);
    put(&clone, "mine.txt", "mine\n");
    let Unbrought::Kept {
        commits,
        uncommitted,
    } = check()
    else {
        panic!("the user's other work was not counted");
    };
    assert!(commits.is_empty() && uncommitted);
}
