//! The place a bring-back lands on, `headCommit` beside the branch (T-D2-61), and a chat's own clone read by the nightly look (T-D2-77), of d2-task-labels-tests.md.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger};
use svapna_protocol::BringBackHeldReason;
use svapna_store::SystemClock;
use svapna_store::git::history::{History, Oid};
use svapna_store::git::modes::GuardedGit;

use crate::c_write::cut_last_task;
use crate::h::git_exe;
use crate::w::*;

fn edit(clone: &Path) {
    put(clone, "src/b.txt", numbered("B", 10));
}

fn head(w: &W) -> String {
    w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"])
}

/// A commit after `HEAD` that no branch has yet.
fn next(w: &W, text: &str) -> String {
    let args = ["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", text];
    w.lab.hg(&w.lab.repo, &args)
}

fn last(w: &W, kind: &str) -> serde_json::Map<String, Value> {
    w.recs(kind).pop().unwrap_or_else(|| panic!("no {kind}"))
}

/// Both records of the newest bring-back name this commit, and the second this branch.
fn landed(w: &W, o: &BringOutcome, branch: Option<&str>, commit: Option<&str>) {
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
    for kind in ["bringBackStarted", "broughtBack"] {
        let rec = last(w, kind);
        assert_eq!(rec.get("headCommit"), Some(&json!(commit)), "{kind}");
    }
    assert_eq!(last(w, "broughtBack")["branch"], json!(branch));
}

/// T-D2-61 a, b: the full id of `HEAD`, on a branch and detached.
#[test]
fn t61_a_branch_and_a_detached_head() {
    let w = world("d61a");
    w.task(T1, "done", edit).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    landed(&w, &o, Some("main"), Some(&head(&w)));
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "--detach"]);
    w.lab.hg(&w.lab.repo, &["commit", "-qam", "u1"]);
    let detached = head(&w);
    let w = again(w);
    w.task(T2, "done", |c| {
        put(c, "src/c.txt", "c\n");
    });
    let o = w.bring(BringTrigger::Closed(T2));
    landed(&w, &o, None, Some(&detached));
}

/// T-D2-61 c: before the first commit there is no id.
#[test]
fn t61_c_no_commit_yet() {
    let w = world("d61c");
    w.lab
        .hg(&w.lab.repo, &["symbolic-ref", "HEAD", "refs/heads/new"]);
    let w = again(w);
    w.task(T1, "done", edit).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    landed(&w, &o, Some("new"), None);
}

/// T-D2-61 d: a commit made after `HEAD` was read is history since, so neither record names it.
#[test]
fn t61_d_a_commit_in_between() {
    let w = world("d61d");
    w.task(T1, "done", edit).expect("commit");
    let (first, second) = (head(&w), next(&w, "between"));
    let main = w.co(".git/refs/heads/main").display().to_string();
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "apply", "before": [{ "write": main, "text": format!("{second}\n") }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let o = w.bring_with(&env, BringTrigger::Closed(T1));
    assert_eq!(head(&w), second, "the control: the user's commit is there");
    landed(&w, &o, Some("main"), Some(&first));
}

/// T-D2-61 e, g: a repair takes the id of `bringBackStarted`, not today's `HEAD`, and none from a record of before.
#[test]
fn t61_e_repaired_after_a_crash() {
    for old in [false, true] {
        let w = world(&format!("d61e{old}"));
        w.task(T1, "done", edit).expect("commit");
        let before = head(&w);
        let o = w.bring(BringTrigger::Closed(T1));
        landed(&w, &o, Some("main"), Some(&before));
        cut_last_task(&w);
        if old {
            without_head(&w);
        }
        w.lab.hg(&w.lab.repo, &["commit", "-qam", "u1"]);
        assert_ne!(head(&w), before);
        let o = workspace::repair_bring_back(&w.lab.env, &w.lab.store, &w.chat).expect("repair");
        assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
        let want = if old { Value::Null } else { json!(before) };
        assert_eq!(last(&w, "broughtBack")["headCommit"], want, "old: {old}");
    }
}

/// Makes every record one of before the field.
fn without_head(w: &W) {
    let path = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let text = std::fs::read_to_string(&path).expect("tasks");
    let strip = |line: &str| {
        let mut record: Value = serde_json::from_str(line).expect("json");
        record.as_object_mut().expect("object").remove("headCommit");
        format!("{record}\n")
    };
    let lines: Vec<String> = text.lines().map(strip).collect();
    std::fs::write(&path, lines.concat()).expect("write");
}

/// T-D2-61 f: a held bring-back names no commit.
#[test]
fn t61_f_held() {
    let w = world("d61f");
    w.task(T1, "done", edit).expect("commit");
    std::fs::write(w.co("src/b.txt"), "the user's\n").expect("edit");
    held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(last(&w, "bringBackHeld").get("headCommit"), None);
}

/// T-D2-61 (N15, catch-up B7): the branch and its commit come from one call, so the two belong together, and a switch before the write holds the task.
#[test]
fn t61_the_reading() {
    for (row, switched) in [("still", None), ("before", Some(2)), ("after", Some(3))] {
        let w = world(&format!("d61r{row}"));
        w.task(T1, "done", edit).expect("commit");
        let (first, second) = (head(&w), next(&w, "side"));
        w.lab.hg(&w.lab.repo, &["branch", "side", &second]);
        let folder = w.work_snap();
        let file = w.co(".git/HEAD").display().to_string();
        let hooks: Vec<Value> = switched
            .iter()
            .map(|nth| {
                json!({ "sub": "rev-parse", "arg": "--symbolic-full-name", "nth": nth,
                    "before": [{ "write": file, "text": "ref: refs/heads/side\n" }] })
            })
            .collect();
        let spy = w.lab.spy(&json!({ "hooks": hooks }));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = w.bring_with(&env, BringTrigger::Closed(T1));
        let calls = spy.calls();
        let alone = calls.iter().any(|c| c["sub"] == "symbolic-ref");
        assert!(!alone, "{row}: a branch read without its commit");
        if switched.is_none() {
            landed(&w, &o, Some("main"), Some(&first));
            continue;
        }
        let h = held(o);
        assert_eq!(h.reason, BringBackHeldReason::OtherBranch, "{row}");
        let (now, _) = h.branches.expect("both branches");
        let now = (now.branch.as_deref(), now.head_commit.as_deref());
        assert_eq!(now, (Some("side"), Some(second.as_str())), "{row}");
        assert_eq!(w.work_snap(), folder, "{row}: nothing is written");
    }
}

const READ: [&str; 4] = ["rev-parse", "HEAD^{commit}", "--symbolic-full-name", "HEAD"];

/// T-D2-61 (N15, catch-up B7): one call gives the commit and the branch's own name, before `bringBackStarted` and again right before the write; `symbolic-ref` is asked only when that call names no branch.
fn t61_reading_row(row: &str) {
    let commands: &[&[&str]] = match row {
        "slash" => &[&["checkout", "-q", "-b", "feat/x"]],
        "detached" => &[&["checkout", "-q", "--detach"]],
        "unborn" => &[&["symbolic-ref", "HEAD", "refs/heads/new"]],
        "tag-head" => &[&["update-ref", "refs/tags/HEAD", "HEAD"]],
        "branch-head" => &[&["update-ref", "refs/heads/HEAD", "HEAD"]],
        "on-branch-head" => &[
            &["update-ref", "refs/heads/HEAD", "HEAD"],
            &["symbolic-ref", "HEAD", "refs/heads/HEAD"],
        ],
        "tag-main" | "tag-main-later" => &[&["tag", "main"]],
        _ => &[],
    };
    let (branch, asks_again) = match row {
        "slash" => (Some("feat/x"), 0),
        "detached" => (None, 0),
        "unborn" => (Some("new"), 1),
        "tag-head" | "branch-head" => (Some("main"), 1),
        "on-branch-head" => (Some("HEAD"), 1),
        _ => (Some("main"), 0),
    };
    let mut w = world(&format!("d61n{row}"));
    let commit = head(&w);
    for command in commands {
        w.lab.hg(&w.lab.repo, command);
    }
    if row != "tag-main-later" {
        w = again(w);
    }
    w.task(T1, "done", edit).expect("commit");
    let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let at_write = w.lab.base().join("at-write");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "apply", "before": [{ "copy": [&tasks, &at_write] }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let o = w.bring_with(&env, BringTrigger::Closed(T1));
    landed(&w, &o, branch, (row != "unborn").then_some(commit.as_str()));
    let text = std::fs::read_to_string(&at_write).expect("the tasks then");
    assert!(text.contains("bringBackStarted"), "{row}");
    let calls = spy.calls();
    let is_read = |call: &Value| {
        let args = call["args"].as_array().expect("args");
        args.ends_with(&READ.map(Value::from))
    };
    let reads: Vec<usize> = (0..calls.len()).filter(|n| is_read(&calls[*n])).collect();
    let subs: Vec<&str> = calls.iter().filter_map(|c| c["sub"].as_str()).collect();
    assert!(!reads.is_empty(), "{row}: {subs:?}");
    for read in &reads {
        let after = &subs[read + 1..];
        let asked = after
            .iter()
            .take_while(|sub| **sub == "symbolic-ref")
            .count();
        assert_eq!(asked, asks_again, "{row}: {subs:?}");
    }
    let last = reads[reads.len() - 1];
    assert_eq!(subs[last + 1 + asks_again], "apply", "{row}: {subs:?}");
}

rows! { t61_reading_row:
    t61_reads_main("main");
    t61_reads_a_slash("slash");
    t61_reads_a_detached_head("detached");
    t61_reads_no_commit_yet("unborn");
    t61_reads_beside_a_tag_head("tag-head");
    t61_reads_beside_a_branch_head("branch-head");
    t61_reads_a_branch_called_head("on-branch-head");
    t61_reads_beside_a_tag_main("tag-main");
    t61_reads_beside_a_later_tag_main("tag-main-later");
}

/// A task on the clone's own start commit, and its change asked as the nightly look asks it.
fn change(w: &W) -> String {
    let start = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    edit(&w.clone);
    let (env, store) = (&w.lab.env, &w.lab.store);
    let made = workspace::commit_task(env, store, &w.chat, Some(&start), T1, "task", None);
    let commit = made.expect("task commit").commit.expect("a commit");
    let id = |text: &str| Oid::parse(text).expect("an id");
    let git = GuardedGit::new(Some(git_exe()), w.lab.home.clone(), Arc::new(SystemClock));
    let question = History::Change {
        from: Some(&id(&start)),
        to: &id(&commit),
    };
    let limit = Duration::from_secs(10);
    let said = git.history(&w.clone.join(".git"), &question, limit, None);
    String::from_utf8(said.expect("not refused").expect("bytes")).expect("text")
}

/// T-D2-77: a clone svapna makes keeps its git data to itself, so the nightly look may read it.
#[test]
fn t77_a_chats_own_clone_is_read() {
    let one = world("d77a");
    let more = world_with("d77b", |lab| {
        lab.put("old.txt", "old\n");
        lab.hg(&lab.repo, &["add", "-A"]);
        lab.hg(&lab.repo, &["commit", "-q", "-m", "c0"]);
    });
    let web = world_with("d77c", |lab| {
        let url = "https://example.invalid/r.git";
        lab.hg(&lab.repo, &["remote", "add", "origin", url]);
    });
    let mut linked = world("d77d");
    let tree = linked.lab.base().join("linked");
    let at = tree.display().to_string();
    let add = ["worktree", "add", "-q", "-b", "side", &at];
    linked.lab.hg(&linked.lab.repo, &add);
    let chat = linked.lab.chat_on(&tree);
    let rec = linked.lab.prepare(&chat, &tree);
    linked.clone = rec.path.expect("a clone").into();
    linked.chat = chat;
    for (row, w) in [
        ("one", one),
        ("more", more),
        ("web", web),
        ("linked", linked),
    ] {
        let said = change(&w);
        assert!(
            said.starts_with("diff --git a/src/b.txt b/src/b.txt\n"),
            "{row}: {said}"
        );
        assert!(
            said.contains("\n-b1\n") && said.ends_with("\n+B10\n"),
            "{row}: {said}"
        );
    }
}
