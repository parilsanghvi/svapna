//! The config snapshot (F) and the record around the copy: T-O2-03 to 07, 22, 23, library half.

use std::cell::Cell;

use serde_json::{Value, json};
use svapna_agent::ProjectConfigView;
use svapna_agent::workspace::{Prepared, prepare};
use svapna_protocol::{IgnoredCopyReport, ProjectConfigState, WorkspaceState};

use crate::w::*;

/// A record without what differs between two clones of one checkout.
fn normal(mut file: Value) -> Value {
    for name in ["path", "createdAt", "baselineCommit"] {
        file[name] = Value::Null;
    }
    file
}

/// T-O2-03, 06: no config reader, no config file and an empty list all give P2.2's clone and record, with no question to git about ignored files (F3, F4, D2).
#[test]
fn t03_nothing_set() {
    let w = W::new("t03");
    w.lab.put("src/app.js", "changed\n");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let chat = w.lab.chat();
    let (store, cancel) = (&w.lab.store, svapna_agent::CancelToken::new());
    let made = prepare(&env, store, &chat, &w.lab.repo, 0, &cancel, &mut |_| {});
    assert!(matches!(made, Prepared::Done(_)));
    let gold = w.file(&chat);
    assert_eq!(gold["v"], 1);
    assert_eq!(gold["state"], "ready");
    let no_file = ProjectConfigView {
        exists: false,
        hash: None,
        acknowledged: None,
        ..listing(&[])
    };
    for view in [no_file, listing(&[])] {
        let done = w.attempt(&env, &view);
        assert_eq!(normal(w.file(&done.chat)), normal(gold.clone()));
        let clone = done.clone();
        let tracked = w.lab.tree(&clone, "HEAD");
        assert!(sizes(&clone, "").keys().all(|p| tracked.contains_key(p)));
    }
    assert_eq!(calls(&spy, "check-ignore").len(), 0);
    let listings = calls(&spy, "ls-files");
    assert!(!listings.iter().any(|c| c.contains("--ignored")));
}

/// T-O2-05: a config changed outside the app or unreadable copies nothing, asks git nothing and says `held`, though both its contents name files (F2, N1).
#[test]
fn t05_held() {
    let w = W::new("t05");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let changed = ProjectConfigView {
        state: ProjectConfigState::ChangedOutside,
        ..listing(&[".env", "node_modules/"])
    };
    let unreadable = ProjectConfigView {
        state: ProjectConfigState::Unreadable,
        current: None,
        ..listing(&[".env", "node_modules/"])
    };
    for view in [changed, unreadable] {
        let done = w.attempt(&env, &view);
        assert_eq!(done.rec.state, WorkspaceState::Ready);
        let want = IgnoredCopyReport {
            held: true,
            ..IgnoredCopyReport::default()
        };
        assert_eq!(*done.ignored(), want);
        w.check(&done);
        assert_eq!(w.file(&done.chat)["v"], 2);
    }
    assert_eq!(calls(&spy, "check-ignore").len(), 0);
    let listings = calls(&spy, "ls-files");
    assert!(!listings.iter().any(|c| c.contains("--ignored")));
}

/// T-O2-04, 22, 23: the config is read once, after copy-in; then the listing, one ignore check per item in turn, `copiedItems` written, and only then the baseline commit, which holds no copied file (F1, I1, I6, I12, L4).
#[test]
fn t22_order() {
    let w = W::new("t22");
    w.lab.put("src/app.js", "changed by the user\n");
    let chat = w.lab.chat();
    let seen = w.lab.base().join("at-baseline.json");
    let record = w.record_file(&chat);
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "update-index", "arg": "--add", "before": [{ "copy": [record, seen] }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let reads = Cell::new(0);
    let clone = w.lab.svwt.join(chat.short());
    let done = w.attempt_for(&env, &chat, 0, &|| {
        reads.set(reads.get() + 1);
        let app = read(&clone.join("src/app.js"));
        assert_eq!(app, b"changed by the user\n", "read before copy-in");
        listing(&[".env", "node_modules/", "nomatch/"])
    });
    assert_eq!(reads.get(), 1, "the config's reads");
    assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
    w.check(&done);
    let items = [
        ".env",
        "config/.env",
        "node_modules",
        "packages/a/node_modules",
    ];
    assert_eq!(done.items(), items);
    let at_baseline: Value = serde_json::from_slice(&read(&seen)).expect("json");
    assert_eq!(at_baseline["copiedItems"], json!(items));
    assert_eq!(at_baseline["v"], 2);
    assert_eq!(at_baseline["state"], "preparing");
    assert!(at_baseline.get("baselineCommit").is_none());
    let subs: Vec<String> = spy
        .calls()
        .iter()
        .map(|c| {
            let ignored = c["args"].to_string().contains("--ignored");
            let sub = c["sub"].as_str().expect("sub");
            if ignored { "listing" } else { sub }.to_owned()
        })
        .collect();
    let at = |name: &str| {
        let i = subs.iter().position(|s| s == name);
        i.unwrap_or_else(|| panic!("no {name}: {subs:?}"))
    };
    assert!(at("status") < at("listing"), "{subs:?}");
    assert!(at("listing") < at("check-ignore"), "{subs:?}");
    assert!(at("check-ignore") < at("commit-tree"), "{subs:?}");
    assert_eq!(calls(&spy, "check-ignore").len(), items.len());
    let baseline = done.rec.baseline_commit.as_deref().expect("baseline");
    let base = done.rec.base_commit.as_deref().expect("base");
    assert_eq!(
        w.lab.name_status(&done.clone(), base, baseline),
        ["M src/app.js"]
    );
    w.no_secret_object(&done.clone());
}

/// T-O2-06, 07: a clone that fails holds no O2 field; the next attempt is a new clone that gets the copy (F5, W7).
#[test]
fn t07_second_attempt() {
    let w = W::new("t07");
    let chat = w.lab.chat();
    std::fs::write(&w.lab.svwt, "not a folder").expect("block svwt");
    let view = || listing(&[".env", "node_modules/"]);
    let first = w.attempt_for(&w.lab.env, &chat, 0, &view);
    assert_eq!(first.rec.state, WorkspaceState::Failed);
    let file = w.file(&chat);
    assert_eq!((&file["v"], &file["attempts"]), (&json!(1), &json!(1)));
    assert!(file.get("copiedItems").is_none() && file.get("report").is_none());
    std::fs::remove_file(&w.lab.svwt).expect("unblock svwt");
    let second = w.attempt_for(&w.lab.env, &chat, 1, &view);
    assert_eq!(second.rec.state, WorkspaceState::Ready, "{:?}", second.rec);
    w.check(&second);
    assert_eq!(second.items().len(), 4);
}
