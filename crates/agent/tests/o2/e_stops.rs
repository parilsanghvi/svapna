//! Failures and the shared time limit: T-O2-20, 21, 68, 71; an item is whole or absent, and no partial file is ever in the clone.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_agent::workspace::{PrepareRequest, Prepared, prepare_clone};
use svapna_agent::{CancelToken, seams};
use svapna_protocol::{CopySkipReason, WorkspaceState};

use crate::w::*;

/// Long enough for a clone on a busy runner, short enough to wait out once.
const LIMIT: Duration = Duration::from_secs(8);

const LIST: [&str; 4] = ["t-a/", "t-b/", "t-c/", "t-d/"];

fn four(label: &str) -> W {
    let w = W::new(label);
    for dir in ["t-a", "t-b", "t-c", "t-d"] {
        w.fill(dir, 10, 10);
    }
    w
}

fn sleep_until(at: Instant) {
    std::thread::sleep(at.saturating_duration_since(Instant::now()));
}

/// T-O2-20: an I/O error on one file takes its item out whole, lists it as `ioError` and goes on (I10).
#[test]
fn t20_io_error() {
    let w = four("t20");
    seams::set_ignored_copy_fault(Some(Box::new(|src| {
        src.ends_with("t-b/00005")
            .then(|| std::io::ErrorKind::PermissionDenied.into())
    })));
    let done = w.copy(&LIST);
    seams::set_ignored_copy_fault(None);
    assert_eq!(done.items(), ["t-a", "t-c", "t-d"]);
    let skip = &done.ignored().skipped[..];
    assert_eq!(skip.len(), 1);
    assert_eq!(bare(&skip[0]), ("t-b", CopySkipReason::IoError));
    assert_eq!((skip[0].files, skip[0].bytes), (None, None));
    assert_eq!((done.ignored().more, done.ignored().cap_skipped), (0, 0));
    assert!(!done.ignored().timed_out);
    assert!(!done.clone().join("t-b").exists());
}

/// T-O2-20: the limit passing inside an item takes that item out whole as `copyStopped`, counts the later ones and leaves the clone ready (I10, I11).
#[test]
fn t20_limit_inside_an_item() {
    let w = four("t20l");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    seams::set_copy_timeout(Some(LIMIT));
    seams::set_ignored_copy_fault(Some(Box::new({
        let end = Instant::now() + LIMIT;
        move |src| {
            if src.ends_with("t-b/00005") {
                sleep_until(end + Duration::from_secs(2));
            }
            None
        }
    })));
    let done = w.copy_in(&env, &LIST);
    seams::set_ignored_copy_fault(None);
    seams::set_copy_timeout(None);
    assert_eq!(done.items(), ["t-a"]);
    assert_eq!(done.skips(), [("t-b", CopySkipReason::CopyStopped)]);
    assert_eq!((done.ignored().more, done.ignored().timed_out), (2, true));
    assert!(!done.ignored().list_failed);
    assert_eq!(
        calls(&spy, "check-ignore").len(),
        2,
        "a later item was scanned"
    );
    for dir in ["t-b", "t-c", "t-d"] {
        assert!(!done.clone().join(dir).exists(), "{dir}");
    }
}

/// T-O2-20: the limit is the one copy-in runs under: passing before the ignored copy starts it stops that copy, and passing in copy-in fails the clone (I1, P2.2 W7).
#[test]
fn t20_limit_is_shared() {
    let w = four("t20s");
    let end = Instant::now() + LIMIT;
    seams::set_copy_timeout(Some(LIMIT));
    let chat = w.lab.chat();
    let done = w.attempt_for(&w.lab.env, &chat, 0, &|| {
        sleep_until(end + Duration::from_secs(2));
        listing(&LIST)
    });
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    let report = done.ignored();
    assert!(report.timed_out && !report.list_failed, "{report:?}");
    assert_eq!((report.copied, done.items().len()), (0, 0));
    w.lab.put("src/app.js", "changed\n");
    seams::set_copy_timeout(Some(Duration::from_millis(1)));
    let done = w.attempt(&w.lab.env, &listing(&LIST));
    seams::set_copy_timeout(None);
    assert_eq!(done.rec.state, WorkspaceState::Failed);
    assert!(done.rec.path.is_none() && done.rec.copied_items.is_none());
    assert_eq!(w.clones(), [chat.short().to_string()]);
}

/// T-O2-20, 64: when git can't list the ignored files nothing is copied, the clone is ready and the report says so (I10, P2).
#[test]
fn t20_listing_fails() {
    let w = four("t20f");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "ls-files", "arg": "--ignored", "real": false, "exit": 128 },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = w.copy_in(&env, &LIST);
    let report = done.ignored();
    assert!(report.list_failed && !report.timed_out && !report.held);
    assert_eq!(
        (report.copied, report.skipped.len(), report.more),
        (0, 0, 0)
    );
    assert_eq!(calls(&spy, "check-ignore").len(), 0);
    let file = w.file(&done.chat);
    assert_eq!(file["report"]["ignored"]["listFailed"], json!(true));
    assert!(file.get("copiedItems").is_none());
}

/// T-O2-21: a file being copied is only ever in the staging folder beside the clone, which is gone at the end and in no commit (L2, AGY 9).
#[test]
fn t21_staging_place() {
    let w = W::new("t21");
    w.lab.put("src/app.js", "changed\n");
    w.lab.put("node_modules/big.bin", vec![7_u8; 300 * 1024]);
    let chat = w.lab.chat();
    let clone = w.lab.svwt.join(chat.short());
    let ignored = Rc::new(Cell::new(false));
    let temps: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let (on, seen) = (Rc::clone(&ignored), Rc::clone(&temps));
    seams::set_copy_temp_hook(Some(Box::new(move |path| {
        if on.get() {
            seen.borrow_mut().push(path.to_path_buf());
        }
    })));
    let checked = Rc::new(Cell::new(0));
    let (on, count) = (Rc::clone(&ignored), Rc::clone(&checked));
    let (repo, root) = (w.lab.repo.clone(), clone.clone());
    seams::set_copy_chunk_hook(Some(Box::new(move |src, _| {
        let watched = ["p0/f0.js", "p5/f59.js", "big.bin"];
        if on.get() && watched.iter().any(|name| src.ends_with(name)) {
            count.set(count.get() + 1);
            for path in sizes(&root, "").keys() {
                let (ours, theirs) = (read(&repo.join(path)), read(&root.join(path)));
                assert!(ours == theirs, "{path} is partial in the clone");
            }
        }
    })));
    let done = w.attempt_for(&w.lab.env, &chat, 0, &|| {
        ignored.set(true);
        listing(&["node_modules/"])
    });
    seams::set_copy_chunk_hook(None);
    seams::set_copy_temp_hook(None);
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    assert!(checked.get() >= 3, "{} reads watched", checked.get());
    let temps = temps.borrow();
    assert_eq!(temps.len() as u64, done.ignored().copied);
    let folder = w.lab.svwt.join(format!("{}.copy", chat.short()));
    for temp in temps.iter() {
        assert!(temp.starts_with(&folder), "{}", temp.display());
    }
    let tracked = w.lab.tree(&clone, "HEAD");
    assert_eq!(tracked.len(), 5, "{:?}", tracked.keys());
}

/// T-O2-21: an old staging folder at the name, with a junction in it, is replaced without touching what it points at (L2, N2).
#[test]
fn t21_old_staging_folder() {
    let w = W::new("t21o");
    let chat = w.lab.chat();
    let folder = w.lab.svwt.join(format!("{}.copy", chat.short()));
    put(&folder, "old.tmp", "old\n");
    junction(&folder.join("away"), &w.lab.victim);
    let before = snap(&w.lab.victim);
    let done = w.attempt_for(&w.lab.env, &chat, 0, &|| listing(&[".env"]));
    w.check(&done);
    assert_eq!(done.items().len(), 2);
    same_snap(&before, &snap(&w.lab.victim), "the victim");
}

/// T-O2-21, 68: a half-copied item that can't be taken out fails the preparation before the baseline commit, with the clone and staging folders deleted; the next attempt starts over (L2, W7).
#[test]
fn t21_item_not_removable() {
    let w = four("t21r");
    w.lab.put("src/app.js", "changed\n");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let chat = w.lab.chat();
    seams::set_ignored_copy_fault(Some(Box::new(|src| {
        src.ends_with("t-b/00005")
            .then(|| std::io::ErrorKind::PermissionDenied.into())
    })));
    seams::set_item_remove_fault(Some(Box::new(|path| {
        path.ends_with("t-b/00002")
            .then(|| std::io::ErrorKind::PermissionDenied.into())
    })));
    let failed = w.attempt_for(&env, &chat, 0, &|| listing(&LIST));
    seams::set_ignored_copy_fault(None);
    seams::set_item_remove_fault(None);
    assert_eq!(failed.rec.state, WorkspaceState::Failed);
    assert_eq!(failed.rec.attempts, 1);
    assert!(failed.rec.path.is_none() && failed.rec.copied_items.is_none());
    assert_eq!(calls(&spy, "commit-tree").len(), 0);
    assert!(w.clones().is_empty(), "{:?}", w.clones());
    let done = w.attempt_for(&env, &chat, 1, &|| listing(&LIST));
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    assert_eq!(done.items().len(), 4);
}

/// T-O2-53, library half: a cancel during the ignored copy ends it with neither folder left (P2.2 X1).
#[test]
fn t53_cancelled_inside() {
    let w = four("t53");
    let chat = w.lab.chat();
    let cancel = std::sync::Arc::new(CancelToken::new());
    let stop = cancel.clone();
    seams::set_ignored_copy_fault(Some(Box::new(move |src: &Path| {
        if src.ends_with("t-b/00005") {
            stop.cancel();
        }
        None
    })));
    let request = PrepareRequest {
        folder: &w.lab.repo,
        attempts: 0,
        cancel: &cancel,
        config: Some(&|| listing(&LIST)),
        install: None,
    };
    let store = &w.lab.store;
    let out = prepare_clone(&w.lab.env, store, &chat, &request, &mut |_| {});
    seams::set_ignored_copy_fault(None);
    assert!(matches!(out, Prepared::Cancelled));
    assert!(w.clones().is_empty(), "{:?}", w.clones());
}

/// T-O2-71: an ignore check that fails leaves out its own item only (I6).
#[test]
fn t71_check_fails() {
    let w = four("t71");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "check-ignore", "nth": 2, "real": false, "exit": 128 },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = w.copy_in(&env, &LIST);
    assert_eq!(done.items(), ["t-a", "t-c", "t-d"]);
    assert_eq!(done.skips(), [("t-b", CopySkipReason::IoError)]);
    assert!(!done.clone().join("t-b").exists());
    assert_eq!(calls(&spy, "check-ignore").len(), 4);
}

/// T-O2-71: an ignore check that hangs is stopped when the shared limit passes; the rest is counted and never asked about (I1, I6, I10).
#[test]
fn t71_check_hangs() {
    let w = four("t71h");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let config = spy.dir.join("spy.json");
    seams::set_copy_timeout(Some(LIMIT));
    seams::set_ignored_copy_fault(Some(Box::new(move |src: &Path| {
        if src.ends_with("t-a/00009") {
            let text = String::from_utf8(read(&config)).expect("utf-8");
            let text = text.replacen('{', r#"{"hang":"check-ignore","#, 1);
            std::fs::write(&config, text).expect("spy config");
        }
        None
    })));
    let done = w.copy_in(&env, &LIST);
    seams::set_ignored_copy_fault(None);
    seams::set_copy_timeout(None);
    assert_eq!(done.items(), ["t-a"]);
    assert_eq!(done.skips(), [("t-b", CopySkipReason::CopyStopped)]);
    assert_eq!((done.ignored().more, done.ignored().timed_out), (2, true));
    assert_eq!(calls(&spy, "check-ignore").len(), 2);
}
