//! O2's workspace record fields and format version (D1, D2, N12): T-O2-03, 23, 61 and 64, from o2-install-copy-tests.md.

use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_protocol::{
    CopyReport, CopySkip, CopySkipReason, IgnoredCopyReport, InstallResult, WorkspaceKind,
    WorkspaceStage, WorkspaceState,
};
use svapna_store::{ChatId, ProjectId, Store, StoreError, WorkspaceRecord};

use crate::support;

const P: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

struct Lab {
    dir: support::TempDir,
    store: Store,
    chat: ChatId,
}

impl Lab {
    fn new(label: &str) -> Self {
        let dir = support::TempDir::new(label);
        let store = Store::open(&dir.path);
        let project = ProjectId::parse(P).expect("project");
        let chat = store.create_chat(&project, r"C:\x").expect("chat").chat_id;
        Self { dir, store, chat }
    }

    fn file(&self) -> PathBuf {
        self.dir
            .join("chats")
            .join(self.chat.as_str())
            .join("workspace.json")
    }

    /// Writes the record, reads it back equal and returns the file.
    fn round_trip(&self, record: &WorkspaceRecord) -> Value {
        self.store
            .write_workspace(&self.chat, record)
            .expect("write");
        let back = self.store.read_workspace(&self.chat).expect("read");
        assert_eq!(back.as_ref(), Some(record));
        support::json_file(&self.file())
    }
}

fn record() -> WorkspaceRecord {
    let mut r = WorkspaceRecord::new(
        WorkspaceKind::Clone,
        WorkspaceState::Ready,
        "2026-12-19T09:00:00Z".to_owned(),
    );
    r.path = Some(r"C:\svwt\12345678".to_owned());
    r.report = Some(CopyReport::default());
    r
}

/// T-O2-03, 61: a record with no O2 field keeps `v` 1 and names none of them; each O2 field alone makes it `v` 2 (D2).
#[test]
fn t61_version_per_field() {
    let lab = Lab::new("o2-v");
    let plain = lab.round_trip(&record());
    assert_eq!(plain["v"], 1);
    let text = plain.to_string();
    for name in ["copiedItems", "ignored", "stage", "install", "configHash"] {
        assert!(!text.contains(name), "{name}: {text}");
    }
    let mut items = record();
    items.copied_items = Some(vec![
        ".env".to_owned(),
        "packages/a/node_modules".to_owned(),
    ]);
    let file = lab.round_trip(&items);
    assert_eq!(file["v"], 2);
    assert_eq!(
        file["copiedItems"],
        json!([".env", "packages/a/node_modules"])
    );
    let mut ignored = record();
    ignored.report = Some(CopyReport {
        ignored: Some(IgnoredCopyReport::default()),
        ..CopyReport::default()
    });
    assert_eq!(lab.round_trip(&ignored)["v"], 2);
    assert_eq!(lab.round_trip(&record()), plain, "back to v 1");
}

/// T-O2-61: `v` 1 without the new fields reads as before, `v` 2 reads, and a newer one is a typed error that leaves the file alone (D2, P2.2 B1).
#[test]
fn t61_readers() {
    let lab = Lab::new("o2-read");
    let body = |v: u64| json!({ "v": v, "kind": "clone", "state": "ready", "path": r"C:\svwt\a", "createdAt": "x" });
    for v in [1, 2] {
        support::write(&lab.file(), body(v).to_string());
        let r = lab.store.read_workspace(&lab.chat).expect("read");
        let r = r.expect("a record");
        assert_eq!((r.copied_items, r.report), (None, None));
    }
    let newer = body(3).to_string();
    support::write(&lab.file(), &newer);
    let err = lab.store.read_workspace(&lab.chat).expect_err("v 3");
    assert!(
        matches!(err, StoreError::NewerFormat { version: 3, .. }),
        "{err:?}"
    );
    assert_eq!(support::read_str(&lab.file()), newer);
}

/// T-O2-61: the other whole files stay at `v` 1; a `v` 2 list of pending deletes is refused (D2).
#[test]
fn t61_other_files_keep_v1() {
    let lab = Lab::new("o2-pending");
    lab.store.add_pending_delete(r"C:\svwt\a").expect("add");
    let file = lab.dir.join("workspaces").join("pending-delete.json");
    let mut value = support::json_file(&file);
    assert_eq!(value["v"], 1);
    value["v"] = json!(2);
    support::write(&file, value.to_string());
    let err = lab.store.read_pending_deletes().expect_err("v 2");
    assert!(
        matches!(err, StoreError::NewerFormat { version: 2, .. }),
        "{err:?}"
    );
}

/// T-O2-64: the stored ignored section, with a path no ordinary terminal shows as it is, and a record without `listFailed` reads false (P2).
#[test]
fn t64_stored_report() {
    let lab = Lab::new("o2-report");
    let path = "odd/\u{202e}gpj.\u{1f600}".to_owned();
    let mut r = record();
    r.report = Some(CopyReport {
        ignored: Some(IgnoredCopyReport {
            copied: 3,
            bytes: 12,
            list_failed: true,
            skipped: vec![CopySkip::new(path.clone(), CopySkipReason::NotIgnored)],
            ..IgnoredCopyReport::default()
        }),
        ..CopyReport::default()
    });
    let mut file = lab.round_trip(&r);
    let section = &mut file["report"]["ignored"];
    assert_eq!(
        *section,
        json!({
            "copied": 3, "bytes": 12, "held": false, "timedOut": false, "listFailed": true,
            "skipped": [{ "path": path, "reason": "notIgnored" }], "capSkipped": 0, "more": 0,
        })
    );
    section
        .as_object_mut()
        .expect("object")
        .remove("listFailed");
    support::write(&lab.file(), file.to_string());
    let back = lab.store.read_workspace(&lab.chat).expect("read");
    let ignored = back.and_then(|r| r.report).and_then(|r| r.ignored);
    assert!(!ignored.expect("ignored").list_failed);
}

/// T-O2-61: each of the install's fields alone makes the record `v` 2, and work starts at the install's commit when there is one (D1, D2, E1).
#[test]
fn t61_install_fields() {
    let lab = Lab::new("o2-install");
    let result = json!({
        "outcome": "notRun", "reason": "autoPending",
        "changed": [], "changedMore": 0, "reset": [], "resetMore": 0, "flags": [],
    });
    let install: InstallResult = serde_json::from_value(result.clone()).expect("a result");
    for (name, value) in [
        ("stage", json!("installing")),
        ("configHash", json!("h")),
        ("installCommit", json!("abc")),
        ("install", result),
    ] {
        let mut r = record();
        match name {
            "stage" => r.stage = Some(WorkspaceStage::Installing),
            "configHash" => r.config_hash = Some("h".to_owned()),
            "installCommit" => r.install_commit = Some("abc".to_owned()),
            _ => r.install = Some(install.clone()),
        }
        let file = lab.round_trip(&r);
        assert_eq!((&file["v"], &file[name]), (&json!(2), &value));
    }
    let mut r = record();
    assert_eq!(r.start_base(), None);
    r.baseline_commit = Some("base".to_owned());
    assert_eq!(r.start_base(), Some("base"));
    r.install_commit = Some("abc".to_owned());
    assert_eq!(r.start_base(), Some("abc"));
}
