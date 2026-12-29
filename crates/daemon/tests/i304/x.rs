//! What the cases share on top of O6's harness: presses with choices, and what a refused one must leave alone.

use serde_json::{Value, json};

pub use crate::l::*;

pub const APP: &str = "src/app.rs";
pub const UTIL: &str = "src/util.rs";
pub const LOGIN: &str = "src/auth/login.rs";
pub const README: &str = "README.md";

/// Everything a refused press must leave as it is: the folder, the records, the copy's refs and files, and the backups.
pub type State = (Snap, Vec<Value>, Vec<Value>, String, usize);

/// A choice for each clash of the newest list, as `keep` picks by path.
#[track_caller]
pub fn choices(l: &L, keep: impl Fn(&str) -> &'static str) -> Value {
    let held = l.recs("taskBringBackHeld");
    let list = held
        .iter()
        .rev()
        .find_map(|h| h["clashes"].as_array())
        .unwrap_or_else(|| panic!("no list: {held:#?}"));
    list.iter()
        .map(|c| {
            let path = c["path"].as_str().expect("path");
            json!({ "path": path, "keep": keep(path), "mine": c["mine"], "theirs": c["theirs"] })
        })
        .collect()
}

pub fn mine(l: &L) -> Value {
    choices(l, |_| "mine")
}

pub fn svapnas(l: &L) -> Value {
    choices(l, |_| "svapna")
}

/// `task.bringBack` with `choices`, as answered.
pub async fn press(l: &L, choices: &Value) -> Value {
    let params = json!({ "chatId": l.id(), "choices": choices });
    l.call("task.bringBack", params).await
}

/// A press that brings `tasks` back.
pub async fn brings(l: &L, choices: &Value, tasks: &[&String]) {
    let r = press(l, choices).await;
    assert_eq!(
        r["result"],
        json!({ "taskIds": tasks, "broughtBack": true }),
        "{r}"
    );
}

/// A task that makes `parts` and closes done, its card answered Bring back when it has one.
pub async fn through(l: &L, parts: &[Value]) -> String {
    let cards = l.cards().len();
    let task = l.done(parts).await;
    if l.cards().len() > cards {
        l.bring().await;
    }
    task
}

/// As [`through`], the user changing the folder while the task is open.
pub async fn through_over(l: &L, parts: &[Value], user: impl FnOnce(&L)) -> String {
    let cards = l.cards().len();
    let task = l.done_over(parts, user).await;
    if l.cards().len() > cards {
        l.bring().await;
    }
    task
}

pub fn in_copy(l: &L, rel: &str) -> Option<String> {
    std::fs::read_to_string(l.chat().clone.join(rel)).ok()
}

pub fn copy_head(l: &L) -> String {
    gout(&l.chat().clone, &["rev-parse", "HEAD"])
}

pub fn backups(l: &L) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let dir = svapna_store::layout::backups_dir(l.g.d.home());
    if dir.is_dir() {
        all_files(&dir)
    } else {
        Vec::new()
    }
}

/// Whether some backup of `rel` holds `text`.
pub fn backed_up(l: &L, rel: &str, text: &str) -> bool {
    backups(l)
        .iter()
        .any(|(path, bytes)| path.ends_with(rel) && bytes == text.as_bytes())
}

pub fn state(l: &L) -> State {
    let clone = &l.chat().clone;
    let copy = [
        gout(clone, &["for-each-ref"]),
        copy_head(l),
        gout(clone, &["status", "--porcelain"]),
    ];
    (
        l.snap(),
        l.tasks(),
        l.messages(),
        copy.join("\n"),
        backups(l).len(),
    )
}

/// The `base` of the last `broughtBack`: the kept commit.
#[track_caller]
pub fn base(l: &L) -> Value {
    let base = l.trecs("broughtBack").pop().expect("broughtBack")["base"].clone();
    assert!(base.is_string(), "a kept commit");
    base
}

pub fn notes(l: &L) -> Vec<String> {
    l.recs("harnessNote")
        .iter()
        .filter(|r| r["kind"] == "kept")
        .map(|r| word(&r["text"]))
        .collect()
}

/// A chat whose T1 edits `src/app.rs` and `src/util.rs` and is held: the user edited both.
pub async fn two(label: &str) -> (L, String) {
    let l = L::new(label).await;
    let t1 = l.leave(&[m(APP), m(UTIL)]).await;
    l.user(APP, "mine\n");
    l.user(UTIL, "util by the user\n");
    let ev = l.run(vec![calls(&[finish("did it")])]).await;
    assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    l.settled(&t1).await;
    assert_eq!(l.trail(), ["held clash"]);
    (l, t1)
}

/// As [`two`] with only `src/app.rs`.
pub async fn one(label: &str) -> (L, String) {
    let l = L::new(label).await;
    let t1 = l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    assert_eq!(l.trail(), ["held clash"]);
    (l, t1)
}
