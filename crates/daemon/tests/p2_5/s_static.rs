//! Protocol, system prompt and static checks (PR1, PR2, M4, R1, Q7): T-P2.5-49 to 51.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// T-P2.5-49 [S]: protocol 6 and every new wire name in the protocol crate and the generated TypeScript (PR1).
#[test]
fn t49_protocol_additions() {
    use svapna_protocol::method;
    assert_eq!(
        svapna_protocol::PROTOCOL_VERSION,
        28,
        "P2.5 PR1 raised it to 6, P2.8 to 7, the handoff note to 8, A3 PR3 to 9, O1 P7 to 10, M4 WT5 to 11, UI-2 to 12, issue 302 to 13, AO3 to 14, issue 304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, V2.5 D10b to 21, V2.6 MCP5 to 22, b2 to 23, #307 to 24, b4 to 25, b7 to 26, b5 to 27 and 28"
    );
    assert_eq!(method::TASK_MARK_DONE, "task.markDone");
    assert_eq!(method::TASK_CLOSE, "task.close");
    assert_eq!(method::TASK_DISCARD, "task.discard");
    let g = repo().join("app").join("src").join("generated");
    for f in [
        "TaskActionParams",
        "TaskActionResult",
        "TaskChecks",
        "TaskClosedAs",
        "TaskClosedBy",
        "TaskFlag",
        "HarnessNoteKind",
    ] {
        assert!(g.join(format!("{f}.ts")).exists(), "{f}.ts");
    }
    let ev = read("app/src/generated/ChatEvent.ts");
    for k in [
        "\"taskFinished\"",
        "\"taskDiscarded\"",
        "filesChanged",
        "filesDiscarded",
        "closedAs",
        "checks",
    ] {
        assert!(ev.contains(k), "ChatEvent.ts: {k}");
    }
    let kinds = read("app/src/generated/HarnessNoteKind.ts");
    for k in ["\"reminder\"", "\"closed\"", "\"discarded\""] {
        assert!(kinds.contains(k), "HarnessNoteKind: {k}");
    }
    let states = read("app/src/generated/TaskRunState.ts");
    assert!(states.contains("\"finished\"") && states.contains("\"discarded\""));
    let reasons = read("app/src/generated/InvalidParamsReason.ts");
    for r in [
        "noOpenTask",
        "workspaceBusy",
        "commitFailed",
        "discardFailed",
        "readOnly",
    ] {
        assert!(
            reasons.contains(&format!("\"{r}\"")),
            "InvalidParamsReason: {r}"
        );
    }
    let stop = read("app/src/generated/StopReason.ts");
    assert!(stop.contains("\"commitFailed\""));
    let info = read("app/src/generated/ChatInfo.ts");
    assert!(info.contains("openTask: boolean"), "ChatInfo.openTask");
    let checks = read("app/src/generated/TaskChecks.ts");
    assert!(checks.contains("\"noneRan\""));
    let closed_as = read("app/src/generated/TaskClosedAs.ts");
    assert!(closed_as.contains("\"done\"") && closed_as.contains("\"abandoned\""));
    assert_eq!(
        closed_as.matches('"').count(),
        4,
        "closedAs has exactly done and abandoned: {closed_as}"
    );
}

/// T-P2.5-50 [S] [R]: the system prompt's new version describes `finish_task`, when to call it and not, the one reminder, and the user's close and discard notes (PR2, Q7, P2.4 SP1, P1.4 C2).
#[test]
fn t50_system_prompt() {
    let text = read("crates/agent/prompts/system.md");
    let version: u32 = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("version: "))
        .and_then(|v| v.trim().parse().ok())
        .expect("version line");
    assert!(version >= 3, "P2.5 raised it past P2.4's 2: {version}");
    let lower = text.to_lowercase();
    for want in [
        "finish_task",
        "summary",
        "question",
        "pause",
        "ask",
        "reminds you once",
        "harness note",
        "discard",
    ] {
        assert!(lower.contains(want), "system prompt: {want}");
    }
}

/// T-P2.5-51 [S]: the reminder and Q7 note texts in the code are the spec's; a discard is never called a correction or a failure; no `outcome` field is written; the relay's allow-list is unchanged here (R1, Q7, M4, spike (d)).
#[test]
fn t51_static_texts() {
    let history = read("crates/agent/src/history.rs");
    for want in [
        crate::h::REMINDER,
        crate::h::CLOSED_NOTE,
        crate::h::DISCARDED_NOTE,
    ] {
        assert!(history.contains(want), "{want}");
    }
    let task = read("crates/agent/src/task.rs");
    assert!(!task.contains("\"outcome\""), "spike (d): no outcome field");
    for rel in ["crates/agent/src/task.rs", "crates/daemon/src/chats.rs"] {
        let lower = read(rel).to_lowercase();
        for line in lower
            .lines()
            .filter(|l| l.contains("discard") && l.contains('"'))
        {
            assert!(
                !line.contains("correction") && !line.contains("rejected"),
                "M4 {rel}: {line}"
            );
        }
    }
    let relay = read("app/src-tauri/src/relay.rs");
    assert!(
        !relay.contains("\"task.markDone\""),
        "the relay's allow-list gains the task methods in P2.6, not here"
    );
}
