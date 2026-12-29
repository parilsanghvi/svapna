//! Failures and the shared time limit: T-O2-20, 21, 68, 71; an item is whole or absent, and no partial file is ever in the clone.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use serde_json::json;
use svapna_agent::workspace::{PrepareRequest, Prepared, prepare_clone};
use svapna_agent::{CancelToken, seams};
use svapna_protocol::{CopySkipReason, WorkspaceState};

use crate::w::*;

/// The limit's clock starts before the clone, so a clone too slow for one is made again under the next.
const LIMITS: [Duration; 3] = [
    Duration::from_secs(8),
    Duration::from_secs(40),
    Duration::from_secs(200),
];

const LIST: [&str; 4] = ["t-a/", "t-b/", "t-c/", "t-d/"];

fn four(label: &str) -> W {
    let w = W::new(label);
    for dir in ["t-a", "t-b", "t-c", "t-d"] {
        w.fill(dir, 10, 10);
    }
    w
}

/// Makes clones under longer and longer limits until one gets to the point where the case lets its limit pass.
fn under_limit(run: impl Fn(Duration) -> (bool, Done)) -> Done {
    let mut last = None;
    for limit in LIMITS {
        seams::set_copy_timeout(Some(limit));
        let (reached, done) = run(limit);
        seams::set_copy_timeout(None);
        last = Some(done);
        if reached {
            break;
        }
    }
    last.expect("a clone")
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
    let before = Cell::new(0);
    let done = under_limit(|limit| {
        before.set(calls(&spy, "check-ignore").len());
        let reached = Rc::new(Cell::new(false));
        let inside = reached.clone();
        seams::set_ignored_copy_fault(Some(Box::new(move |src| {
            if src.ends_with("t-b/00005") {
                inside.set(true);
                std::thread::sleep(limit);
            }
            None
        })));
        let done = w.attempt(&env, &listing(&LIST));
        seams::set_ignored_copy_fault(None);
        (reached.get(), done)
    });
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    assert_eq!(done.items(), ["t-a"]);
    assert_eq!(done.skips(), [("t-b", CopySkipReason::CopyStopped)]);
    assert_eq!((done.ignored().more, done.ignored().timed_out), (2, true));
    assert!(!done.ignored().list_failed);
    let checks = calls(&spy, "check-ignore").len() - before.get();
    assert_eq!(checks, 2, "a later item was scanned");
    for dir in ["t-b", "t-c", "t-d"] {
        assert!(!done.clone().join(dir).exists(), "{dir}");
    }
}

/// T-O2-20: the limit is the one copy-in runs under: passing before the ignored copy starts it stops that copy, and passing in copy-in fails the clone (I1, P2.2 W7).
#[test]
fn t20_limit_is_shared() {
    let w = four("t20s");
    let done = under_limit(|limit| {
        let reached = Cell::new(false);
        let done = w.attempt_for(&w.lab.env, &w.lab.chat(), 0, &|| {
            reached.set(true);
            std::thread::sleep(limit);
            listing(&LIST)
        });
        (reached.get(), done)
    });
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    let report = done.ignored();
    assert!(report.timed_out && !report.list_failed, "{report:?}");
    assert_eq!((report.copied, done.items().len()), (0, 0));
    w.lab.put("src/app.js", "changed\n");
    seams::set_copy_timeout(Some(Duration::from_millis(1)));
    let late = w.attempt(&w.lab.env, &listing(&LIST));
    seams::set_copy_timeout(None);
    assert_eq!(late.rec.state, WorkspaceState::Failed);
    assert!(late.rec.path.is_none() && late.rec.copied_items.is_none());
    assert_eq!(w.clones(), [done.chat.short().to_string()]);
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
    let name = format!("{}.copy", chat.short());
    let real = |dir: &Path| dir.canonicalize().expect("a real path");
    for temp in temps.iter() {
        let folder = temp.parent().expect("a staging folder");
        assert!(folder.ends_with(&name), "{}", temp.display());
        assert_eq!(real(folder.parent().expect("svwt")), real(&w.lab.svwt));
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
    let file = spy.dir.join("spy.json");
    let plain = String::from_utf8(read(&file)).expect("utf-8");
    let checks = Cell::new(0);
    let done = under_limit(|_| {
        std::fs::write(&file, &plain).expect("spy config");
        let before = calls(&spy, "check-ignore").len();
        let hang = plain.replacen('{', r#"{"hang":"check-ignore","#, 1);
        let config = file.clone();
        seams::set_ignored_copy_fault(Some(Box::new(move |src: &Path| {
            if src.ends_with("t-a/00009") {
                std::fs::write(&config, &hang).expect("spy config");
            }
            None
        })));
        let done = w.attempt(&env, &listing(&LIST));
        seams::set_ignored_copy_fault(None);
        checks.set(calls(&spy, "check-ignore").len() - before);
        (checks.get() == 2, done)
    });
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    assert_eq!(done.items(), ["t-a"]);
    assert_eq!(done.skips(), [("t-b", CopySkipReason::CopyStopped)]);
    assert_eq!((done.ignored().more, done.ignored().timed_out), (2, true));
    assert_eq!(checks.get(), 2);
}
