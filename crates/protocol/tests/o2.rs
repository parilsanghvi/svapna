//! O2 wire tests (T-O2-64, 65), written by the test agent from o2-install-copy-tests.md: the ignored section of the copy report, its skip reasons, the new task flag and the generated types.

use serde_json::{Value, json};
use svapna_protocol::{
    ChatWorkspaceParams, CopyReport, CopySkip, CopySkipReason, IgnoredCopyReport, InstallOutcome,
    InstallReason, InstallResult, TaskFlag, WorkspaceKind, WorkspaceStage, WorkspaceState,
};

fn generated(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(root.join("../../app/src/generated").join(name)).expect(name)
}

fn skip(path: &str, reason: CopySkipReason) -> CopySkip {
    CopySkip::new(path.to_owned(), reason)
}

fn report() -> CopyReport {
    let sized = |path: &str, reason, files, bytes| CopySkip {
        files: Some(files),
        bytes: Some(bytes),
        ..skip(path, reason)
    };
    CopyReport {
        copied: 1,
        deleted: 0,
        bytes: 9,
        skipped: vec![skip(".env.local", CopySkipReason::Secret)],
        ignored: Some(IgnoredCopyReport {
            copied: 2,
            bytes: 40,
            held: false,
            timed_out: true,
            list_failed: false,
            skipped: vec![
                sized("gen-big", CopySkipReason::SizeCap, 2, 188_743_680),
                sized("gen-many", CopySkipReason::CountCap, 20_001, 20_001),
                skip("sub/\u{202e}gpj.\u{1f600}", CopySkipReason::NotIgnored),
                sized("c", CopySkipReason::CopyStopped, 0, 0),
                skip("b", CopySkipReason::IoError),
            ],
            cap_skipped: 2,
            more: 7,
        }),
    }
}

fn golden() -> Value {
    json!({
        "copied": 1, "deleted": 0, "bytes": 9,
        "skipped": [{ "path": ".env.local", "reason": "secret" }],
        "ignored": {
            "copied": 2, "bytes": 40, "held": false, "timedOut": true, "listFailed": false,
            "skipped": [
                { "path": "gen-big", "reason": "sizeCap", "files": 2, "bytes": 188_743_680 },
                { "path": "gen-many", "reason": "countCap", "files": 20_001, "bytes": 20_001 },
                { "path": "sub/\u{202e}gpj.\u{1f600}", "reason": "notIgnored" },
                { "path": "c", "reason": "copyStopped", "files": 0, "bytes": 0 },
                { "path": "b", "reason": "ioError" },
            ],
            "capSkipped": 2, "more": 7,
        },
    })
}

/// T-O2-64: `chat.workspace` with the ignored section as golden JSON, and back; without it the report keeps P2.2's shape (P2).
#[test]
fn t64_ignored_section() {
    let wire = serde_json::to_value(report()).expect("json");
    assert_eq!(wire, golden());
    let back: CopyReport = serde_json::from_value(wire).expect("back");
    assert_eq!(back, report());
    let none = CopyReport {
        ignored: None,
        ..report()
    };
    let mut want = golden();
    want.as_object_mut().expect("object").remove("ignored");
    assert_eq!(serde_json::to_value(none).expect("json"), want);
    let held = IgnoredCopyReport {
        held: true,
        ..IgnoredCopyReport::default()
    };
    assert_eq!(
        serde_json::to_value(held).expect("json"),
        json!({
            "copied": 0, "bytes": 0, "held": true, "timedOut": false, "listFailed": false,
            "skipped": [], "capSkipped": 0, "more": 0,
        })
    );
}

/// T-O2-64: the note carries the section inside `report`.
#[test]
fn t64_note() {
    let params = json!({ "chatId": "c", "state": "ready", "kind": "clone", "report": golden() });
    let note: ChatWorkspaceParams = serde_json::from_value(params.clone()).expect("params");
    assert_eq!(note.state, WorkspaceState::Ready);
    assert_eq!(note.kind, WorkspaceKind::Clone);
    assert_eq!(note.report, Some(report()));
    assert_eq!(serde_json::to_value(note).expect("json"), params);
}

/// T-O2-64, 65: every new name is in the generated types with its wire spelling (P2, P4, P6).
#[test]
fn t65_new_names() {
    let reasons = generated("CopySkipReason.ts");
    for (reason, name) in [
        (CopySkipReason::SizeCap, "sizeCap"),
        (CopySkipReason::CountCap, "countCap"),
        (CopySkipReason::NotIgnored, "notIgnored"),
        (CopySkipReason::CopyStopped, "copyStopped"),
        (CopySkipReason::IoError, "ioError"),
    ] {
        let wire = serde_json::to_value(reason).expect("json");
        assert_eq!(wire, json!(name));
        let back: CopySkipReason = serde_json::from_value(wire).expect("back");
        assert_eq!(back, reason);
        assert!(reasons.contains(&format!("\"{name}\"")), "{name}");
    }
    let flag = serde_json::to_value(TaskFlag::CopiedPathLeftOut).expect("json");
    assert_eq!(flag, json!("copiedPathLeftOut"));
    assert!(generated("TaskFlag.ts").contains("\"copiedPathLeftOut\""));
    assert!(generated("CopyReport.ts").contains("ignored"));
    let section = generated("IgnoredCopyReport.ts");
    for name in [
        "copied",
        "bytes",
        "held",
        "timedOut",
        "listFailed",
        "skipped",
        "capSkipped",
        "more",
    ] {
        assert!(section.contains(name), "{name}");
    }
}

const OUTCOMES: [(InstallOutcome, &str); 7] = [
    (InstallOutcome::Passed, "passed"),
    (InstallOutcome::Failed, "failed"),
    (InstallOutcome::TimedOut, "timedOut"),
    (InstallOutcome::CouldNotStart, "couldNotStart"),
    (InstallOutcome::Stopped, "stopped"),
    (InstallOutcome::CutOff, "cutOff"),
    (InstallOutcome::NotRun, "notRun"),
];

const REASONS: [(InstallReason, &str); 7] = [
    (InstallReason::JobNotEmpty, "jobNotEmpty"),
    (InstallReason::KeysUnreadable, "keysUnreadable"),
    (InstallReason::CommandTooLong, "commandTooLong"),
    (InstallReason::NoShell, "noShell"),
    (InstallReason::LaunchFailed, "launchFailed"),
    (InstallReason::ConfigHeld, "configHeld"),
    (InstallReason::AutoPending, "autoPending"),
];

/// T-O2-64: `chat.workspace` with the install's fields as golden JSON, for every outcome and reason, and back (P1, P3).
#[test]
fn t64_install_fields() {
    let (outcomes, reasons) = (
        generated("InstallOutcome.ts"),
        generated("InstallReason.ts"),
    );
    for ((outcome, o), (reason, r)) in OUTCOMES.into_iter().zip(REASONS) {
        assert!(outcomes.contains(&format!("\"{o}\"")), "{o}");
        assert!(reasons.contains(&format!("\"{r}\"")), "{r}");
        let params = json!({
            "chatId": "c", "state": "ready", "kind": "clone", "installCommit": "abc",
            "install": {
                "outcome": o, "reason": r, "exitCode": -1, "durationMs": 5,
                "changed": [
                    { "path": "gen.txt", "status": "added" },
                    { "path": "package-lock.json", "status": "modified" },
                ],
                "changedMore": 1,
                "reset": [
                    { "path": "a", "status": "deleted" },
                    { "path": "b", "status": "typeChanged" },
                ],
                "resetMore": 2, "flags": ["copiedPathLeftOut"],
            },
        });
        let note: ChatWorkspaceParams = serde_json::from_value(params.clone()).expect("params");
        assert_eq!(note.stage, None);
        let install = note.install.as_ref().expect("install");
        assert_eq!((install.outcome, install.reason), (outcome, Some(reason)));
        assert_eq!(serde_json::to_value(note).expect("json"), params);
    }
    let params =
        json!({ "chatId": "c", "state": "preparing", "kind": "clone", "stage": "installing" });
    let note: ChatWorkspaceParams = serde_json::from_value(params.clone()).expect("params");
    assert_eq!(note.stage, Some(WorkspaceStage::Installing));
    assert_eq!(serde_json::to_value(note).expect("json"), params);
    let file = generated("ChatWorkspaceParams.ts");
    for name in ["stage", "installCommit", "install"] {
        assert!(file.contains(name), "{name}");
    }
    let bare = json!({
        "outcome": "notRun", "changed": [], "changedMore": 0, "reset": [], "resetMore": 0, "flags": [],
    });
    let result: InstallResult = serde_json::from_value(bare.clone()).expect("a result");
    assert_eq!(serde_json::to_value(result).expect("json"), bare);
}
