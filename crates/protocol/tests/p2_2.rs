//! P2.2 protocol additions (T-P2.2-42): `chat.workspace`, `chat.deleted`, `chat.delete`, `ChatInfo.workspaceState`, protocol 4.

use serde_json::json;
use svapna_protocol::{
    ChatDeleteResult, ChatWorkspaceParams, CopyReport, CopySkip, CopySkipReason, KeptReason,
    PROTOCOL_VERSION, ReadOnlyReason, WorkspaceKind, WorkspaceState, method,
};

/// T-P2.2-42: the new wire names, their camelCase shapes and the protocol version (PR1).
#[test]
#[expect(clippy::too_many_lines, reason = "one case for everything P2.2 added")]
fn t42_protocol_additions() {
    // P2.4 PR1 raised it to 5, P2.5 PR1 to 6.
    assert_eq!(
        PROTOCOL_VERSION, 29,
        "b5 raised it to 27, then 28, V2.6 MCP6 to 29"
    );
    assert_eq!(method::CHAT_WORKSPACE, "chat.workspace");
    assert_eq!(method::CHAT_DELETE, "chat.delete");
    assert_eq!(method::CHAT_DELETED, "chat.deleted");
    let params = ChatWorkspaceParams {
        chat_id: "c".into(),
        state: WorkspaceState::Ready,
        kind: WorkspaceKind::Clone,
        path: Some("p".into()),
        branch: Some("svapna/12345678".into()),
        start_folder: Some(String::new()),
        source_branch: None,
        base_commit: Some("b".into()),
        report: Some(CopyReport {
            copied: 1,
            deleted: 2,
            bytes: 3,
            skipped: vec![CopySkip::new(".env".into(), CopySkipReason::Secret)],
            ignored: None,
        }),
        reason: None,
        message: None,
        stage: None,
        install_commit: None,
        install: None,
        chat_branch: None,
        folder_branch: None,
        catching_up: false,
    };
    assert_eq!(
        serde_json::to_value(&params).expect("json"),
        json!({
            "chatId": "c", "state": "ready", "kind": "clone", "path": "p",
            "branch": "svapna/12345678", "startFolder": "", "baseCommit": "b",
            "report": { "copied": 1, "deleted": 2, "bytes": 3, "skipped": [{ "path": ".env", "reason": "secret" }] }
        })
    );
    for (state, wire) in [
        (WorkspaceState::Preparing, "preparing"),
        (WorkspaceState::Ready, "ready"),
        (WorkspaceState::ReadOnly, "readOnly"),
        (WorkspaceState::Failed, "failed"),
        (WorkspaceState::Damaged, "damaged"),
    ] {
        assert_eq!(serde_json::to_value(state).expect("json"), json!(wire));
    }
    for (reason, wire) in [
        (ReadOnlyReason::NotGit, "notGit"),
        (ReadOnlyReason::GitMissing, "gitMissing"),
        (ReadOnlyReason::GitRefused, "gitRefused"),
        (ReadOnlyReason::GitTooOld, "gitTooOld"),
        (ReadOnlyReason::MidOperation, "midOperation"),
        (ReadOnlyReason::Submodules, "submodules"),
        (ReadOnlyReason::Filters, "filters"),
        (ReadOnlyReason::ShallowOrPartial, "shallowOrPartial"),
        (ReadOnlyReason::InsideClones, "insideClones"),
        (ReadOnlyReason::SafeDirectoryOnly, "safeDirectoryOnly"),
        (ReadOnlyReason::UnsupportedRepo, "unsupportedRepo"),
    ] {
        assert_eq!(serde_json::to_value(reason).expect("json"), json!(wire));
    }
    let kept = ChatDeleteResult {
        deleted: true,
        clone_deleted: false,
        kept_path: Some("k".into()),
        unbrought_commits: Some(vec!["c2".into()]),
        uncommitted_changes: Some(true),
        kept_reason: Some(KeptReason::UnbroughtWork),
    };
    assert_eq!(
        serde_json::to_value(&kept).expect("json"),
        json!({ "deleted": true, "cloneDeleted": false, "keptPath": "k", "unbroughtCommits": ["c2"], "uncommittedChanges": true, "keptReason": "unbroughtWork" })
    );
    for (reason, wire) in [
        (KeptReason::UnbroughtWork, "unbroughtWork"),
        (KeptReason::CheckUnfinished, "checkUnfinished"),
        (KeptReason::Untrusted, "untrusted"),
        (KeptReason::UnexpectedPath, "unexpectedPath"),
    ] {
        assert_eq!(serde_json::to_value(reason).expect("json"), json!(wire));
    }
    let generated = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("app")
        .join("src")
        .join("generated");
    for name in [
        "ChatWorkspaceParams.ts",
        "ChatDeleteParams.ts",
        "ChatDeleteResult.ts",
        "ChatDeletedParams.ts",
        "WorkspaceState.ts",
        "ReadOnlyReason.ts",
        "CopyReport.ts",
    ] {
        assert!(generated.join(name).is_file(), "{name} not generated");
    }
    let info = std::fs::read_to_string(generated.join("ChatInfo.ts")).expect("ChatInfo.ts");
    assert!(
        info.contains("workspaceState"),
        "ChatInfo.ts lacks workspaceState"
    );
}
