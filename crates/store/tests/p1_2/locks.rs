//! Locked files (T-P1.2-44 to 48; A7, R6, S8).

use std::time::{Duration, Instant};

use serde_json::json;
use svapna_store::layout::{messages_path, meta_path, project_path, usage_totals_path};
use svapna_store::{ChatState, Provider, StoreError};

use super::jsonl::{call, new_chat};
use super::support::{Home, SHARE_READ, SHARE_WRITE, hold, json_file, json_lines, obj, read, s};

fn secs(d: Duration) -> f64 {
    d.as_secs_f64()
}

/// T-P1.2-44 and T-P1.2-45: an append is retried while the file is locked;
/// a 1 s lock succeeds once, a 4 s lock fails with a typed error after about
/// 2 s and leaves the file unchanged (A7, R6).
#[test]
fn t44_t45_append_under_lock() {
    let mut home = Home::new("t44");
    let id = new_chat(&mut home);
    for n in 1..=3 {
        home.store
            .append_message(&id, &obj(json!({ "n": n })))
            .expect("append");
    }
    let file = messages_path(home.root(), &id);
    let h = hold(&file, 0, Duration::from_millis(1000));
    let start = Instant::now();
    home.store
        .append_message(&id, &obj(json!({ "n": 4 })))
        .expect("append through a 1 s lock");
    let took = start.elapsed();
    h.join().expect("lock");
    assert!(
        took >= Duration::from_millis(900),
        "did not wait: {}",
        secs(took)
    );
    assert_eq!(
        json_lines(&file).len(),
        4,
        "a retry duplicated or lost the line"
    );

    let before = read(&file);
    let h = hold(&file, 0, Duration::from_secs(4));
    let start = Instant::now();
    let e = home
        .store
        .append_message(&id, &obj(json!({ "n": 5 })))
        .expect_err("locked past 2 s");
    let took = start.elapsed();
    assert!(
        matches!(&e, StoreError::Locked { file: f } if f == &file),
        "{e:?}"
    );
    assert!(
        took >= Duration::from_millis(1900) && took < Duration::from_millis(3000),
        "failed after {} s",
        secs(took)
    );
    h.join().expect("lock");
    assert_eq!(read(&file), before);
    home.store
        .append_message(&id, &obj(json!({ "n": 5 })))
        .expect("append after release");
}

/// T-P1.2-46: a whole-file write onto a held target, with no sharing or with
/// read sharing but no delete sharing (rename gets access denied, S8): 1 s
/// is retried through, 4 s fails typed with the old content intact (A7, R6).
#[test]
fn t46_whole_file_write_onto_held_target() {
    for share in [0, SHARE_READ | SHARE_WRITE] {
        let mut home = Home::new("t46");
        let id = new_chat(&mut home);
        let p = meta_path(home.root(), &id);
        let h = hold(&p, share, Duration::from_millis(1000));
        home.store
            .set_chat_state(&id, ChatState::Running)
            .unwrap_or_else(|e| panic!("share {share}: 1 s hold not retried through: {e:?}"));
        h.join().expect("lock");
        assert_eq!(json_file(&p)["state"], json!("running"));

        let old = read(&p);
        let h = hold(&p, share, Duration::from_secs(4));
        let start = Instant::now();
        let e = home
            .store
            .set_chat_state(&id, ChatState::Stopped)
            .expect_err("held past 2 s");
        let took = start.elapsed();
        h.join().expect("lock");
        assert!(
            matches!(e, StoreError::Locked { .. }),
            "share {share}: {e:?}"
        );
        assert!(
            took >= Duration::from_millis(1900),
            "share {share}: {}",
            secs(took)
        );
        assert_eq!(read(&p), old, "share {share}: old content not intact");
        let dir = p.parent().expect("dir");
        let tmp: Vec<_> = super::support::names(dir)
            .into_iter()
            .filter(|n| n.contains(".tmp."))
            .collect();
        assert!(tmp.is_empty(), "temp files left: {tmp:?}");
    }
}

/// T-P1.2-47 (store reads): reads are retried under a lock; past 2 s they
/// fail with a typed lock error (R6).
#[test]
fn t47_reads_under_lock() {
    let mut home = Home::new("t47");
    let id = new_chat(&mut home);
    home.store
        .append_message(&id, &obj(json!({ "n": 1 })))
        .expect("append");
    home.store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
        .expect("record");
    let folder = home.dir.dir("plainfolder");
    let r = super::support::resolver(&home.store);
    let svapna_store::Resolution::Project { project_id, .. } =
        r.resolve(&s(&folder)).expect("resolve")
    else {
        panic!("ask");
    };
    let msgs = messages_path(home.root(), &id);
    let project = project_path(home.root(), &project_id);
    let totals = usage_totals_path(home.root(), Provider::Gemini);
    for (name, file) in [
        ("messages", &msgs),
        ("project", &project),
        ("totals", &totals),
    ] {
        for (hold_for, ok) in [
            (Duration::from_millis(1000), true),
            (Duration::from_secs(4), false),
        ] {
            home.reopen();
            let h = hold(file, 0, hold_for);
            let outcome: Result<(), StoreError> = match name {
                "messages" => home.store.load_chat(&id).map(|_| ()),
                "project" => home.store.load_project(&project_id).map(|_| ()),
                _ => home.store.usage_totals(Provider::Gemini).map(|_| ()),
            };
            h.join().expect("lock");
            if ok {
                outcome.unwrap_or_else(|e| panic!("{name}: 1 s lock not retried: {e:?}"));
            } else {
                let e = outcome.expect_err(name);
                assert!(matches!(e, StoreError::Locked { .. }), "{name}: {e:?}");
            }
        }
    }
}

/// T-P1.2-48: errors that are not locks fail fast; a real permission error
/// on rename is retried for about 2 s (accepted by S8).
#[test]
fn t48_which_errors_are_retried() {
    // (a) messages.jsonl is a folder; (b) a missing project file.
    let mut home = Home::new("t48");
    let id = new_chat(&mut home);
    std::fs::create_dir_all(messages_path(home.root(), &id)).expect("dir in the way");
    let start = Instant::now();
    let e = home
        .store
        .append_message(&id, &obj(json!({ "n": 1 })))
        .expect_err("a folder");
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "non-lock error retried"
    );
    assert!(!matches!(e, StoreError::Locked { .. }), "{e:?}");
    let start = Instant::now();
    let pid = svapna_store::ProjectId::parse("019ad000-0000-7000-8000-00000000dead").expect("id");
    let e = home.store.load_project(&pid).expect_err("missing");
    assert!(start.elapsed() < Duration::from_millis(500));
    assert!(matches!(e, StoreError::Damaged { .. }), "{e:?}");

    // (c) a read-only meta.json: replacing it by rename is access denied,
    // which S8 retries for the whole window.
    let mut home = Home::new("t48c");
    let id = new_chat(&mut home);
    let meta = meta_path(home.root(), &id);
    let set_ro = |p: &std::path::Path, ro: bool| {
        let mut perm = std::fs::metadata(p).expect("meta").permissions();
        perm.set_readonly(ro);
        std::fs::set_permissions(p, perm).expect("set attribute");
    };
    set_ro(&meta, true);
    let old = read(&meta);
    let start = Instant::now();
    let e = home.store.set_chat_state(&id, ChatState::Running);
    let took = start.elapsed();
    set_ro(&meta, false);
    let e = e.expect_err("rename over a read-only file");
    assert!(matches!(e, StoreError::Locked { .. }), "{e:?}");
    assert!(took >= Duration::from_millis(1900), "{}", secs(took));
    assert_eq!(read(&meta), old);
    // A delete-time permission error is not set up here: std's remove_file
    // deletes read-only files, and a deny ACE is overridden by the owner's
    // rights on the folder. T-P1.2-51 covers delete retries with a held file.
}
