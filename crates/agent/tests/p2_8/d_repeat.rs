//! A refusal that repeats the last one is stored once: T-P2.8-41 to 48 (R1.1, R1.2).

use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::workspace::{BringOutcome, BringTrigger, Held};
use svapna_protocol::BringBackHeldReason as R;

use crate::w::*;

fn p(path: &Path) -> String {
    path.display().to_string()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn edit_a3(c: &Path) {
    put(c, "src/a.txt", numbered("a", 10).replace("a3\n", "A3\n"));
}

fn user_a(w: &W) {
    put(&w.lab.repo, "src/a.txt", "user\n");
}

fn restore_a(w: &W) {
    put(&w.lab.repo, "src/a.txt", numbered("a", 10));
}

/// REF-CS: the user changed `src/a.txt`, then T1 edits it and closes done; the closing attempt is refused.
fn ref_cs(label: &str) -> W {
    let w = world(label);
    user_a(&w);
    w.task(T1, "done", edit_a3);
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.reason, h.repeat), (R::Clash, false));
    assert_eq!(h.paths, s(&["src/a.txt"]));
    w
}

fn count(w: &W, kind: &str) -> usize {
    w.recs(kind).len()
}

fn click(w: &W) -> Held {
    held(w.bring(BringTrigger::Click))
}

/// T-P2.8-41 a, 48 a: a click that repeats the automatic refusal stores nothing and says it repeats; so does a third.
#[test]
fn t41_identical_click_is_not_stored() {
    let w = ref_cs("t41");
    let tasks = w.tasks();
    for _ in 0..2 {
        let h = click(&w);
        assert_eq!((h.reason, h.task_ids.clone()), (R::Clash, s(&[T1])));
        assert!(h.repeat, "R1.1: nothing stored");
        assert!(
            BringOutcome::Held(h.clone()).event().is_none(),
            "R1.2: no event"
        );
    }
    assert_eq!(w.tasks(), tasks, "tasks.jsonl is unchanged");
    assert_eq!(count(&w, "bringBackHeld"), 1);
}

/// T-P2.8-41 b: an abandoned task's first click is stored, the second is not.
#[test]
fn t41b_abandoned_first_click_stored() {
    let w = world("t41b");
    user_a(&w);
    w.task(T1, "abandoned", edit_a3);
    let h = click(&w);
    assert!(!h.repeat);
    assert!(click(&w).repeat);
    assert_eq!(count(&w, "bringBackHeld"), 1);
}

/// T-P2.8-42 a, c, d: two paths repeat; a changed list is stored.
#[test]
fn t42_two_paths() {
    let w = world("t42");
    put(&w.lab.repo, "src/a.txt", "user\n");
    put(&w.lab.repo, "src/b.txt", "user\n");
    w.task(T1, "done", |c| {
        edit_a3(c);
        put(c, "src/b.txt", numbered("b", 10).replace("b2\n", "B2\n"));
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.paths, s(&["src/a.txt", "src/b.txt"]));
    assert!(click(&w).repeat);
    put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    let h = click(&w);
    assert!(!h.repeat, "c: the paths changed");
    assert_eq!(h.paths, s(&["src/a.txt"]));
    put(&w.lab.repo, "src/b.txt", "user again\n");
    let h = click(&w);
    assert!(!h.repeat, "d: the last record is c's");
    assert_eq!(h.paths, s(&["src/a.txt", "src/b.txt"]));
    assert_eq!(count(&w, "bringBackHeld"), 3);
}

/// T-P2.8-43 a, e: a hold on other files is stored; A, B, A stores all three.
#[test]
fn t43_changed_files_stored() {
    let w = world("t43");
    user_a(&w);
    w.task(T1, "done", |c| {
        edit_a3(c);
        put(c, "src/new.txt", "new\n");
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::Clash);
    restore_a(&w);
    put(&w.lab.repo, "src/new.txt", "mine\n");
    let h = click(&w);
    assert_eq!((h.reason, h.repeat), (R::Clash, false));
    assert_eq!(h.paths, s(&["src/new.txt"]));
    assert!(click(&w).repeat);
    std::fs::remove_file(w.co("src/new.txt")).expect("rm");
    user_a(&w);
    let h = click(&w);
    assert_eq!((h.reason, h.repeat), (R::Clash, false));
    assert_eq!(count(&w, "bringBackHeld"), 3);
}

/// T-P2.8-43 b: a changed reason for the same files is stored.
#[test]
fn t43_changed_reason_stored() {
    let w = world("t43b");
    put(&w.lab.repo, "sub/d.txt", "user\n");
    w.task(T1, "done", |c| {
        put(c, "sub/d.txt", "d task\n");
    });
    assert_eq!(held(w.bring(BringTrigger::Closed(T1))).reason, R::Clash);
    std::fs::rename(w.co("sub"), w.lab.base().join("sub-away")).expect("move");
    junction(&w.co("sub"), &w.out.join("sub"));
    let h = click(&w);
    assert_eq!((h.reason, h.repeat), (R::Link, false));
    assert_eq!(h.paths, s(&["sub/d.txt"]));
    assert_eq!(count(&w, "bringBackHeld"), 2);
}

/// T-P2.8-44: a refusal carrying `savedTo` is stored every time, though its other fields repeat.
#[test]
fn t44_saved_to_always_stored() {
    let w = world("t44");
    w.task(T1, "done", |c| {
        put(c, "src/a.txt", numbered("a", 10).replace("a3\n", "A3\n"));
        put(c, "src/b.txt", numbered("b", 10).replace("b2\n", "B2\n"));
    });
    let hook = json!({
        "sub": "apply",
        "after": [{ "append": p(&w.co("src/b.txt")), "text": "!" }],
    });
    let mut second_hook = hook.clone();
    second_hook["nth"] = json!(2);
    let spy = w.lab.spy(&json!({ "hooks": [hook, second_hook] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let first = held(w.bring_with(&env, BringTrigger::Closed(T1)));
    assert!(first.saved_to.is_some());
    put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    let second = held(w.bring_with(&env, BringTrigger::Click));
    assert!(second.saved_to.is_some());
    assert_eq!(
        (first.reason, first.paths.clone()),
        (second.reason, second.paths.clone())
    );
    assert!(!second.repeat);
    assert_eq!(count(&w, "bringBackHeld"), 2);
}

/// T-P2.8-45 a: an `applyFailed` refusal after `bringBackStarted` is stored each time and each start is closed.
#[test]
fn t45_apply_failed_twice() {
    let w = world("t45a");
    w.task(T1, "done", edit_a3);
    let spy = w.lab.spy(&json!({ "hooks": [
            { "sub": "apply", "real": false, "exit": 1 },
            { "sub": "apply", "real": false, "exit": 1, "nth": 2 },
        ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let first = held(w.bring_with(&env, BringTrigger::Closed(T1)));
    let second = held(w.bring_with(&env, BringTrigger::Click));
    assert_eq!(
        (first.reason, second.reason),
        (R::ApplyFailed, R::ApplyFailed)
    );
    assert!(!first.repeat && !second.repeat);
    let types: Vec<String> = w
        .tasks()
        .iter()
        .filter_map(|r| r["type"].as_str().map(str::to_owned))
        .collect();
    let tail: Vec<&str> = types
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(
        tail,
        [
            "bringBackStarted",
            "bringBackHeld",
            "bringBackStarted",
            "bringBackHeld"
        ]
    );
}

/// T-P2.8-45 b, c: a re-stat refusal after `bringBackStarted` is stored, also when a pre-start refusal said the same.
#[test]
fn t45_restat_refusal_stored() {
    let w = world("t45c");
    put(&w.lab.repo, "src/b.txt", "user\n");
    w.task(T1, "done", |c| {
        put(c, "src/a.txt", "a task\n");
        put(c, "src/b.txt", "b task\n");
    });
    let pre = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(
        (pre.reason, pre.paths.clone()),
        (R::Clash, s(&["src/b.txt"]))
    );
    put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    let hook = json!({
        "sub": "hash-object",
        "arg": "--path=src/b.txt",
        "after": [{ "append": p(&w.co("src/b.txt")), "text": "b-user\n" }],
    });
    let spy = w.lab.spy(&json!({ "hooks": [hook] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let post = held(w.bring_with(&env, BringTrigger::Click));
    assert_eq!(
        (post.reason, post.paths.clone()),
        (pre.reason, pre.paths.clone())
    );
    assert!(!post.repeat, "after bringBackStarted");
    assert_eq!(count(&w, "bringBackHeld"), 2);
    assert_eq!(
        w.recs("bringBackStarted").len(),
        1,
        "the start is closed by its own held record"
    );
}

/// T-P2.8-46: a different `taskIds` set is stored even with the same reason and paths; then the click's set repeats once.
#[test]
fn t46_different_set_stored() {
    let w = ref_cs("t46");
    w.task(T2, "done", |c| {
        put(c, "src/b.txt", numbered("b", 10).replace("b2\n", "B2\n"));
    });
    let h2 = held(w.bring(BringTrigger::Closed(T2)));
    assert_eq!((h2.reason, h2.repeat), (R::EarlierNotBroughtBack, false));
    w.task(T3, "done", |c| {
        put(c, "src/c.txt", numbered("c", 5).replace("c1\n", "C1\n"));
    });
    let h3 = held(w.bring(BringTrigger::Closed(T3)));
    assert_eq!((h3.reason, h3.repeat), (R::EarlierNotBroughtBack, false));
    let h = click(&w);
    assert_eq!(h.task_ids, s(&[T1, T2, T3]));
    assert_eq!((h.reason, h.repeat), (R::Clash, false));
    assert!(click(&w).repeat);
    assert_eq!(count(&w, "bringBackHeld"), 4);
}

/// T-P2.8-47 a: after a success the last record is `broughtBack`, so the next refusal is stored.
#[test]
fn t47_last_record_is_brought_back() {
    let w = ref_cs("t47");
    restore_a(&w);
    let o = w.bring(BringTrigger::Click);
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
    w.task(T2, "done", |c| {
        put(
            c,
            "src/a.txt",
            numbered("a", 10)
                .replace("a3\n", "A3\n")
                .replace("a5\n", "A5\n"),
        );
    });
    user_a(&w);
    let h = held(w.bring(BringTrigger::Closed(T2)));
    assert_eq!((h.task_ids.clone(), h.repeat), (s(&[T2]), false));
    assert!(click(&w).repeat);
    let kinds: Vec<Value> = w.tasks().iter().map(|r| r["type"].clone()).collect();
    assert!(kinds.contains(&json!("broughtBack")));
}

/// T-P2.8-48 (Q17): the closing trigger called twice for the same refused task stores one record.
#[test]
fn t48_closed_twice() {
    let w = ref_cs("t48");
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert!(h.repeat, "the second closing attempt stores nothing");
    assert_eq!(count(&w, "bringBackHeld"), 1);
    let h = click(&w);
    assert!(h.repeat);
}
