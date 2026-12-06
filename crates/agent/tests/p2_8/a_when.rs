//! When tasks come back, and never touching `.git`: T-P2.8-01 to 07, 09, 10.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringError, BringOutcome, BringTrigger};
use svapna_protocol::BringBackHeldReason;

use crate::w::*;

fn edit_a3(clone: &Path) {
    put(
        clone,
        "src/a.txt",
        numbered("a", 10).replace("a3\n", "A3\n"),
    );
}

/// The usual T1: modifies `src/a.txt`, adds `src/new.txt`, deletes `src/c.txt`.
fn t1_three(clone: &Path) {
    edit_a3(clone);
    put(clone, "src/new.txt", "new\n");
    std::fs::remove_file(clone.join("src/c.txt")).expect("delete c");
}

/// T-P2.8-01 a: a done task arrives as uncommitted changes; the checkout's `.git` is untouched (B1, B4, W1, W3, A-1).
#[test]
fn t01_done_task_arrives() {
    let w = world("t01");
    let git = w.git_snap();
    let tip = w.task(T1, "done", t1_three).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(
        &w,
        &o,
        &[T1],
        &["src/a.txt", "src/c.txt", "src/new.txt"],
        Some("main"),
        &tip,
    );
    same_snap(&git, &w.git_snap(), "the checkout's .git");
    assert_eq!(
        w.status(),
        vec![" D src/c.txt", " M src/a.txt", "?? src/new.txt"]
    );
    let types: Vec<String> = w
        .tasks()
        .iter()
        .filter_map(|r| r.get("type").and_then(Value::as_str).map(str::to_owned))
        .collect();
    let fin = types
        .iter()
        .position(|t| t == "finished")
        .expect("finished");
    let start = types
        .iter()
        .position(|t| t == "bringBackStarted")
        .expect("started");
    assert!(
        fin < start,
        "bringBackStarted after the task's finished record"
    );
    assert_eq!(&types[start + 1..], ["broughtBack"]);
}

/// T-P2.8-01 c: long and non-ASCII paths come back (B4).
#[test]
fn t01c_long_and_unicode_paths() {
    let w = world_with("t01c", |lab| {
        lab.hg(&lab.repo, &["config", "core.longpaths", "true"]);
    });
    let base = w.lab.repo.display().to_string().len();
    let deep: String = (0..=((300 - base) / 11))
        .map(|i| format!("folder{i:04}/"))
        .collect();
    let long = format!("{deep}f.txt");
    let uni = "docs/ünï cødé file.md";
    let tip = w
        .task(T1, "done", |c| {
            put(c, &long, "long\n");
            put(c, uni, "unicode\n");
        })
        .expect("commit");
    assert!(w.co(&long).display().to_string().len() > 260);
    let o = w.bring(BringTrigger::Closed(T1));
    let mut paths = vec![long.as_str(), uni];
    paths.sort_unstable();
    brought(&w, &o, &[T1], &paths, Some("main"), &tip);
}

/// T-P2.8-02: a second done task applies on top of the first (B2, B4, A-2).
#[test]
fn t02_second_task_on_top() {
    let w = world("t02");
    w.task(T1, "done", edit_a3);
    w.bring(BringTrigger::Closed(T1));
    let tip = w
        .task(T2, "done", |c| {
            put(
                c,
                "src/a.txt",
                numbered("a", 10)
                    .replace("a3\n", "A3\n")
                    .replace("a5\n", "A5\n"),
            );
            put(c, "src/b.txt", numbered("b", 10).replace("b1\n", "B1\n"));
        })
        .expect("commit");
    let o = w.bring(BringTrigger::Closed(T2));
    brought(
        &w,
        &o,
        &[T2],
        &["src/a.txt", "src/b.txt"],
        Some("main"),
        &tip,
    );
    let a = String::from_utf8(read(&w.co("src/a.txt"))).expect("utf8");
    assert!(a.contains("A3\n") && a.contains("A5\n"), "{a}");
}

/// T-P2.8-03 a, b: an abandoned task comes back only on the click; a later done task waits behind it (B1, B2, Q1, A-4, N3).
#[test]
fn t03_abandoned_waits_for_click() {
    let w = world("t03a");
    let before = w.work_snap();
    let tip = w.task(T1, "abandoned", edit_a3).expect("commit");
    assert_eq!(w.bring(BringTrigger::Closed(T1)), BringOutcome::Nothing);
    assert_eq!(w.work_snap(), before, "NOWRITE");
    assert!(w.recs("bringBackStarted").is_empty() && w.recs("bringBackHeld").is_empty());
    let o = w.bring(BringTrigger::Click);
    brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);

    let w = world("t03b");
    let before = w.work_snap();
    w.task(T1, "abandoned", edit_a3);
    assert_eq!(w.bring(BringTrigger::Closed(T1)), BringOutcome::Nothing);
    let tip = w
        .task(T2, "done", |c| {
            put(c, "src/b.txt", "b changed\n");
        })
        .expect("commit");
    let h = held(w.bring(BringTrigger::Closed(T2)));
    assert_eq!(h.task_ids, vec![T2.to_owned()]);
    assert_eq!(h.reason, BringBackHeldReason::EarlierNotBroughtBack);
    assert!(h.paths.is_empty());
    assert_eq!(
        w.work_snap(),
        before,
        "Q1: nothing written without the click"
    );
    let o = w.bring(BringTrigger::Click);
    brought(
        &w,
        &o,
        &[T1, T2],
        &["src/a.txt", "src/b.txt"],
        Some("main"),
        &tip,
    );
}

/// T-P2.8-04 b, c: a task with no commit brings nothing and never holds a later one (B1, B4).
#[test]
fn t04_empty_task() {
    let w = world("t04");
    let before = w.work_snap();
    w.finished(T1, "done", None);
    assert_eq!(w.bring(BringTrigger::Closed(T1)), BringOutcome::Nothing);
    assert_eq!(w.work_snap(), before);
    let tip = w.task(T2, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["src/a.txt"], Some("main"), &tip);
}

/// T-P2.8-05: a read-only chat has nothing to bring back (B3, H3).
#[test]
fn t05_read_only() {
    let lab = Lab::new("p28-t05");
    let folder = lab.base().join("plain");
    put(&folder, "a.txt", "a\n");
    let chat = lab.chat_on(&folder);
    lab.prepare(&chat, &folder);
    let got = workspace::bring_back(&lab.env, &lab.store, &chat, BringTrigger::Click);
    assert!(matches!(got, Err(BringError::ReadOnly)), "{got:?}");
    assert_eq!(read(&folder.join("a.txt")), b"a\n");
}

/// T-P2.8-06: a held task holds every later task; one click after the fix brings them all as one change (B2, H1, H3, N3, A-3).
#[test]
fn t06_held_holds_later_tasks() {
    let w = world("t06");
    let user = numbered("a", 10).replace("a1\n", "a1-user\n");
    put(&w.lab.repo, "src/a.txt", &user);
    w.task(T1, "done", edit_a3);
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, BringBackHeldReason::ChangedSince);
    assert_eq!(h.paths, vec!["src/a.txt".to_owned()]);
    assert_eq!(read(&w.co("src/a.txt")), user.as_bytes());
    for (id, text) in [(T2, "b two\n"), (T3, "b three\n")] {
        w.task(id, "done", |c| {
            put(c, "src/b.txt", text);
        });
        let h = held(w.bring(BringTrigger::Closed(id)));
        assert_eq!(h.reason, BringBackHeldReason::EarlierNotBroughtBack);
        assert_eq!(read(&w.co("src/b.txt")), numbered("b", 10).as_bytes());
    }
    assert_eq!(w.recs("bringBackHeld").len(), 3);
    assert!(w.recs("broughtBack").is_empty());
    put(&w.lab.repo, "src/a.txt", numbered("a", 10));
    let tip = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    let o = w.bring(BringTrigger::Click);
    brought(
        &w,
        &o,
        &[T1, T2, T3],
        &["src/a.txt", "src/b.txt"],
        Some("main"),
        &tip,
    );
    assert_eq!(w.bring(BringTrigger::Click), BringOutcome::Nothing);
}

/// T-P2.8-07 d: the click brings back finished tasks only, never the open task's uncommitted edits (H3, B2).
#[test]
fn t07d_open_task_not_included() {
    let w = world("t07d");
    put(&w.lab.repo, "src/a.txt", "user\n");
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    held(w.bring(BringTrigger::Closed(T1)));
    put(&w.lab.repo, "src/a.txt", numbered("a", 10));
    w.append(&json!({ "type": "task", "taskId": T2 }));
    put(&w.clone, "src/b.txt", "open task edit\n");
    let o = w.bring(BringTrigger::Click);
    brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);
    assert_eq!(read(&w.co("src/b.txt")), numbered("b", 10).as_bytes());
}

/// T-P2.8-09: the checkout's `.git` is never written and no hook runs, through success, a hold and a restore; git calls in the checkout are reads, `hash-object` without `-w` and `apply --whitespace=nowarn` (B5, N2, W1).
#[test]
fn t09_dot_git_untouched() {
    for row in ["a-brought", "b-held", "c-restored"] {
        let w = world(&format!("t09{}", &row[..1]));
        w.lab.plant_checkout_hooks();
        w.lab
            .hg(&w.lab.repo, &["config", "alias.apply", "!echo pwned"]);
        let git = w.git_snap();
        w.task(T1, "done", t1_three);
        let spy = w.lab.spy(&json!({}));
        if row.starts_with('b') {
            put(&w.lab.repo, "src/a.txt", "user\n");
        }
        if row.starts_with('c') {
            spy.set(&json!({ "hooks": [{ "sub": "apply", "exit": 1 }] }));
        }
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = w.bring_with(&env, BringTrigger::Closed(T1));
        match row {
            "a-brought" => assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}"),
            "b-held" => assert_eq!(held(o).reason, BringBackHeldReason::ChangedSince),
            _ => assert_eq!(held(o).reason, BringBackHeldReason::ApplyFailed),
        }
        w.lab.no_marker();
        same_snap(&git, &w.git_snap(), row);
        let repo = w.lab.repo.display().to_string();
        for call in spy.calls() {
            let args: Vec<String> = call["args"].as_array().map_or_else(Vec::new, |a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            });
            let in_checkout = args
                .windows(2)
                .any(|p| p[0] == "-C" && same_dir(&p[1], &repo));
            if !in_checkout {
                continue;
            }
            let sub = call["sub"].as_str().unwrap_or("");
            assert!(
                [
                    "rev-parse",
                    "status",
                    "config",
                    "ls-files",
                    "check-ignore",
                    "hash-object",
                    "apply",
                    "symbolic-ref",
                    "cat-file",
                    "for-each-ref",
                    "check-attr",
                    "ls-tree",
                    "show-ref",
                    "--version",
                    "version",
                    "var",
                ]
                .contains(&sub),
                "{row}: git {sub} in the checkout: {args:?}"
            );
            if sub == "hash-object" {
                assert!(
                    !args.iter().any(|a| a == "-w" || a == "--stdin-paths"),
                    "{args:?}"
                );
            }
            if sub == "apply" {
                assert!(args.iter().any(|a| a == "--whitespace=nowarn"), "{args:?}");
                for bad in [
                    "--index",
                    "--cached",
                    "--3way",
                    "--reject",
                    "--unsafe-paths",
                    "-3",
                ] {
                    assert!(!args.iter().any(|a| a == bad), "{args:?}");
                }
            }
            assert_eq!(call["env"]["GIT_OPTIONAL_LOCKS"], json!("0"), "{args:?}");
            for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
                assert!(call["env"].get(k).is_none(), "{k} set: {args:?}");
            }
        }
    }
}

fn same_dir(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

/// T-P2.8-10: files the change doesn't touch are never read or written, even one locked by another process (G2, N1).
#[test]
fn t10_untouched_files() {
    let w = world("t10");
    put(&w.lab.repo, "notes.txt", "user notes\n");
    put(&w.lab.repo, "build/out.bin", "ignored\n");
    put(&w.lab.repo, "x.log", "log\n");
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let mtimes = |names: &[&str]| -> Vec<std::time::SystemTime> {
        names
            .iter()
            .map(|n| {
                std::fs::metadata(w.co(n))
                    .and_then(|m| m.modified())
                    .expect("mtime")
            })
            .collect()
    };
    let others = [
        "notes.txt",
        "build/out.bin",
        "x.log",
        "src/b.txt",
        "src/c.txt",
    ];
    let before = mtimes(&others);
    let snap_before = w.work_snap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(w.co("src/b.txt"))
        .expect("lock b");
    let o = w.bring(BringTrigger::Closed(T1));
    drop(lock);
    brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);
    assert_eq!(mtimes(&others), before);
    let after = w.work_snap();
    for n in others {
        assert_eq!(after.get(n), snap_before.get(n), "{n}");
    }
    let backups = files_but_git(&svapna_store::layout::backups_dir(&w.lab.home));
    let names: Vec<&String> = backups.keys().collect();
    assert_eq!(names.len(), 1, "one backup: {names:?}");
    assert!(names[0].ends_with("files/src/a.txt"), "{names:?}");
}
