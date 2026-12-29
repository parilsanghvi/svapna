//! What the cases share on top of O6's harness: the user's edits and branches, and what a take, a skip and a hold leave behind.

use std::time::Duration;

use serde_json::{Value, json};

pub use crate::hold::*;
pub use crate::l::*;

pub const X: &str = "feature-x";
pub const APP: &str = "src/app.rs";
pub const UTIL: &str = "src/util.rs";
pub const LOGIN: &str = "src/auth/login.rs";
pub const DOC: &str = "docs/x.md";
pub const NEW: &str = "src/new.txt";
pub const GONE: &str = "tools/readme.txt";
pub const MARK: &str = "[svapna harness note, not from the user] ";
const RECORDS: [&str; 5] = [
    "catchUpStarted",
    "caughtUp",
    "catchUpSkipped",
    "folderBranch",
    "chatMoved",
];

/// Everything a look that takes nothing leaves as it is: the folder, the records, and the copy's refs and state.
pub type State = (Snap, Vec<Value>, Vec<Value>, String);

pub fn git(l: &L, args: &[&str]) -> String {
    gout(&l.g.w.repo, args)
}

/// Where the folder is now.
pub fn here(l: &L) -> Value {
    let repo = &l.g.w.repo;
    json!({
        "branch": gtry(repo, &["symbolic-ref", "-q", "--short", "HEAD"]),
        "headCommit": gtry(repo, &["rev-parse", "-q", "--verify", "HEAD"]),
    })
}

pub fn name(at: &Value) -> String {
    word(&at["branch"])
}

pub fn goes_to(l: &L, branch: &str) {
    git(l, &["switch", "-q", branch]);
}

pub fn goes_to_new(l: &L, branch: &str) {
    git(l, &["switch", "-q", "-c", branch]);
}

pub fn commit(l: &L, title: &str) {
    git(l, &["add", "-A"]);
    git(l, &["commit", "-q", "-m", title]);
}

pub fn remove(l: &L, rel: &str) {
    std::fs::remove_file(l.g.w.repo.join(rel)).expect("remove");
}

/// The user's edits: one file changed, one new, one gone.
pub fn edits(l: &L) {
    l.user(DOC, "by the user\n");
    l.user(NEW, "new by the user\n");
    remove(l, GONE);
}

pub fn in_copy(l: &L, rel: &str) -> Option<String> {
    std::fs::read_to_string(l.chat().clone.join(rel)).ok()
}

pub fn copy_head(l: &L) -> String {
    gout(&l.chat().clone, &["rev-parse", "HEAD"])
}

pub fn state(l: &L) -> State {
    let clone = &l.chat().clone;
    let copy = [
        gout(clone, &["for-each-ref"]),
        copy_head(l),
        gout(clone, &["status", "--porcelain", "--untracked-files=all"]),
    ];
    (l.snap(), l.tasks(), l.messages(), copy.join("\n"))
}

/// Waits, however busy the PC is, until the chat has `n` finished tasks and no run.
pub async fn ended(l: &L, chat: &str, n: usize) {
    eventually_within(120, "the task's end", || {
        let state = l.g.d.meta(chat)["state"].clone();
        recs(&l.g.d, chat, "taskFinished").len() == n && state == "idle"
    })
    .await;
}

/// The message that opens the next task, which changes nothing.
pub async fn open(l: &L) -> String {
    l.done(&[]).await
}

/// How many records of a catch-up, a branch or a move there are.
pub fn told(l: &L) -> usize {
    let tasks = l.tasks();
    let ours = |r: &&Value| RECORDS.iter().any(|k| r["type"] == *k);
    tasks.iter().filter(ours).count()
}

pub fn notes(l: &L, kind: &str) -> Vec<String> {
    l.recs("harnessNote")
        .iter()
        .filter(|r| r["kind"] == kind)
        .map(|r| word(&r["text"]))
        .collect()
}

/// The types of the messages after `seq`, a note as its kind.
pub fn order(l: &L, seq: u64) -> Vec<String> {
    l.messages()
        .iter()
        .filter(|r| r["seq"].as_u64().is_some_and(|s| s > seq))
        .map(|r| {
            word(
                &r[if r["type"] == "harnessNote" {
                    "kind"
                } else {
                    "type"
                }],
            )
        })
        .collect()
}

pub fn start_commit(l: &L, task: &str) -> String {
    word(&start_of(&l.g.d, l.id(), task).expect("a start commit"))
}

/// TAKEN as the records, the event and the copy show it; answers the new commit.
#[track_caller]
pub fn taken(l: &L, on: &str, added: &[&str], changed: &[&str], deleted: &[&str]) -> String {
    let record = l
        .tasks()
        .into_iter()
        .rfind(|r| r["type"] == "caughtUp" || r["type"] == "catchUpSkipped");
    let record = record.unwrap_or_else(|| panic!("no take: {:#?}", l.tasks()));
    assert_eq!(record["type"], "caughtUp", "{record}");
    for (key, want) in [("added", added), ("changed", changed), ("deleted", deleted)] {
        assert_eq!(record[key], json!(want), "{key}: {record}");
        assert_eq!(record["totals"][key], json!(want.len()), "{key}: {record}");
    }
    let mut event = l.recs("caughtUp").pop().expect("the event");
    assert!(event.get("base").is_none(), "{event}");
    event["base"] = record["base"].clone();
    for key in record.as_object().expect("record").keys() {
        assert_eq!(event[key], record[key], "{key}");
    }
    let base = word(&record["base"]);
    let clone = &l.chat().clone;
    assert_eq!(parents(clone, &base), [on], "its parent");
    let paths: Vec<String> = changed_paths(l, &base);
    let mut want: Vec<&str> = [added, changed, deleted].concat();
    want.sort_unstable();
    assert_eq!(paths, want, "what the commit changes");
    assert_eq!(gout(clone, &["for-each-ref", "refs/svapna"]), "", "no ref");
    base
}

fn changed_paths(l: &L, commit: &str) -> Vec<String> {
    let set = crate::h::changed(&l.chat().clone, commit);
    let mut paths: Vec<String> = set.into_iter().map(|(path, _)| path).collect();
    paths.sort_unstable();
    paths
}

/// The last record is a skip with `reason`, and its event is stored; answers it.
#[track_caller]
pub fn skipped(l: &L, reason: &str) -> Value {
    let record = l.trecs("catchUpSkipped").pop();
    let record = record.unwrap_or_else(|| panic!("no skip: {:#?}", l.tasks()));
    assert_eq!(record["reason"], reason, "{record}");
    let event = l.recs("catchUpSkipped").pop().expect("the event");
    assert_eq!(event["reason"], reason, "{event}");
    assert_eq!(event["since"], record["since"], "{event}");
    record
}

/// ELSEWHERE: the last `folderBranch` names where the folder is and the chat's branch.
#[track_caller]
pub fn elsewhere(l: &L, chat: &Value) {
    let now = here(l);
    for list in [l.trecs("folderBranch"), l.recs("folderBranch")] {
        let last = list.last().unwrap_or_else(|| panic!("no folderBranch"));
        assert_eq!(last["branch"], now["branch"], "{last}");
        assert_eq!(last["headCommit"], now["headCommit"], "{last}");
        assert_eq!(last["chatBranch"], *chat, "{last}");
    }
}

/// HELD-B: the last hold is for the branch and names both.
#[track_caller]
pub fn held_b(l: &L, tasks: &[&String], chat: &Value) {
    for list in [l.trecs("bringBackHeld"), l.recs("taskBringBackHeld")] {
        let last = list.last().unwrap_or_else(|| panic!("no hold"));
        assert_eq!(last["reason"], "otherBranch", "{last}");
        assert_eq!(last["taskIds"], json!(tasks), "{last}");
        assert_eq!(last["folderBranch"], here(l), "{last}");
        assert_eq!(last["chatBranch"], *chat, "{last}");
    }
}

/// `chat.moveBranch` to `at`, as answered.
pub async fn press(l: &L, at: &Value) -> Value {
    let mut params = at.clone();
    params["chatId"] = json!(l.id());
    l.call("chat.moveBranch", params).await
}

/// A press that moves the chat to where the folder is; answers its result.
pub async fn moves(l: &L) -> Value {
    let r = press(l, &here(l)).await;
    assert_eq!(r["result"]["moved"], true, "{r}");
    r["result"].clone()
}

/// The chat's newest `chat.workspace` as a new connection gets it.
pub async fn workspace(l: &L) -> Value {
    let mut c = l.listen().await;
    let mut last = Value::Null;
    while let Some(note) = c.next_note(Duration::from_millis(500)).await {
        if note["method"] == "chat.workspace" && note["params"]["chatId"] == l.id() {
            last = note["params"].clone();
        }
    }
    last
}

/// The texts of a request to the model, one line each.
pub fn texts(req: &Req) -> String {
    req.body["contents"].to_string()
}

pub const MANY: usize = 1_000;

/// So many new files that a look at them takes a while.
pub fn many(l: &L) {
    let dir = l.g.w.repo.join("many");
    for n in 0..MANY {
        let dir = dir.join(format!("{}", n / 500));
        if n % 500 == 0 {
            std::fs::create_dir_all(&dir).expect("mkdir");
        }
        std::fs::write(dir.join(format!("{n}.txt")), format!("{n}\n")).expect("write");
    }
}

/// Waits until a look that is under way was announced (A2).
pub async fn announced(c: &mut Client, id: &str) {
    loop {
        let note = c.next_note(Duration::from_secs(60)).await.expect("a look");
        let ours = note["method"] == "chat.workspace" && note["params"]["chatId"] == id;
        if ours && note["params"]["catchingUp"] == true {
            return;
        }
    }
}
