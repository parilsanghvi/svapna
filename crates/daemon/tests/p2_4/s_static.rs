//! Static checks (SP1, PR1, L10, N5): T-P2.4-39, 93 to 95.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// T-P2.4-39, 95 [S]: the diagnostics log drops every `brush_parser` event, whatever its level, since they can carry command text (L10).
#[test]
fn t39_parser_events_kept_out_of_diagnostics() {
    use svapna_daemon_lib::log::is_parser_target;
    assert!(is_parser_target("brush_parser"));
    assert!(is_parser_target("brush_parser::parser"));
    assert!(!is_parser_target("brush_parserx"));
    assert!(!is_parser_target("svapna_policy"));
    let log = read("crates/daemon/src/log.rs");
    assert!(
        log.contains("!is_parser_target(metadata.target())"),
        "the filter is applied"
    );
}

/// T-P2.4-93 [S] [R]: the system prompt has a new version describing the coding tools, permission waits, raising denials in chat and the private copy; it never calls the permissions a security boundary (SP1, N5).
#[test]
fn t93_system_prompt() {
    let text = read("crates/agent/prompts/system.md");
    let version: u32 = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("version: "))
        .and_then(|v| v.trim().parse().ok())
        .expect("version line");
    assert!(version >= 2, "a version above P1.4's 1: {version}");
    for word in [
        "edit_file",
        "write_file",
        "run_shell",
        "permission",
        "private copy",
    ] {
        assert!(text.contains(word), "{word}");
    }
    assert!(
        text.contains("deni") && text.contains("chat"),
        "raise a denied action in chat"
    );
    let lower = text.to_lowercase();
    assert!(
        !lower.contains("security boundary") && !lower.contains("sandbox"),
        "N5"
    );
}

/// T-P2.4-94 [S]: protocol 5 (6 since P2.5) and every new wire name in the generated TypeScript (PR1).
#[test]
fn t94_protocol_additions() {
    assert_eq!(
        svapna_protocol::PROTOCOL_VERSION,
        28,
        "P2.4 raised it to 5, P2.5 to 6, P2.8 to 7, the handoff note to 8, A3 PR3 to 9, O1 P7 to 10, M4 WT5 to 11, UI-2 to 12, issue 302 to 13, AO3 to 14, issue 304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, V2.5 D10b to 21, V2.6 MCP5 to 22, b2 to 23, #307 to 24, b4 to 25, b7 to 26, b5 to 27 and 28"
    );
    let generated = repo().join("app").join("src").join("generated");
    for file in [
        "ChatMode",
        "ChatSetModeParams",
        "PermissionAnswer",
        "PermissionAnswerParams",
        "PermissionAnswerResult",
        "PermissionReason",
        "RuleChange",
        "RulesAcknowledgeParams",
        "RulesRemoveParams",
        "RulesState",
        "RulesStatusParams",
    ] {
        assert!(generated.join(format!("{file}.ts")).exists(), "{file}.ts");
    }
    let event = std::fs::read_to_string(generated.join("ChatEvent.ts")).expect("ChatEvent.ts");
    for kind in [
        "permissionAsked",
        "permissionAnswered",
        "permissionCancelled",
        "permissionRuleUndone",
        "initGitOffered",
        "modeChanged",
    ] {
        assert!(event.contains(&format!("\"{kind}\"")), "{kind}");
    }
    let info = std::fs::read_to_string(generated.join("ChatInfo.ts")).expect("ChatInfo.ts");
    assert!(info.contains("mode: ChatMode") && info.contains("pendingAsk: boolean"));
    let state = std::fs::read_to_string(generated.join("ChatStateChangedParams.ts")).expect("ts");
    assert!(state.contains("pendingAsk"));
    for (name, wire) in [
        (
            svapna_protocol::method::PERMISSION_ANSWER,
            "permission.answer",
        ),
        (svapna_protocol::method::RULES_REMOVE, "rules.remove"),
        (
            svapna_protocol::method::RULES_ACKNOWLEDGE,
            "rules.acknowledge",
        ),
        (svapna_protocol::method::CHAT_SET_MODE, "chat.setMode"),
        (svapna_protocol::method::RULES_STATUS, "rules.status"),
    ] {
        assert_eq!(name, wire);
    }
}

/// T-P2.4-95 [S]: no P2.4 copy, error or doc calls the permission system a security boundary or a sandbox (N5).
#[test]
fn t95_no_boundary_claims() {
    for rel in [
        "crates/agent/src/permit.rs",
        "crates/agent/src/rules.rs",
        "crates/agent/src/run/call.rs",
        "crates/agent/src/tools/edit.rs",
        "crates/agent/src/tools/files.rs",
        "crates/agent/src/tools/write.rs",
        "crates/agent/src/tools/run_shell.rs",
        "crates/protocol/src/permission.rs",
    ] {
        let lower = read(rel).to_lowercase();
        assert!(!lower.contains("security boundary"), "{rel}");
        for line in lower.lines().filter(|l| l.contains('"')) {
            assert!(
                !line.contains("sandbox") || !line.contains("svapna"),
                "{rel}: {line}"
            );
            assert!(
                !line.contains(" is secure") && !line.contains("safe from"),
                "{rel}: {line}"
            );
        }
    }
}
