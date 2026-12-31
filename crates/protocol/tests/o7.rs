//! The onboarding run on the wire (O7 P2 to P5): T-O7-70, from o7-onboarding-run-tests.md.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, ChatInfo, ChatKind, HarnessNoteKind, InvalidParamsReason, ProjectConfigProposal,
    ProposedCheck, ShellName, StopReason,
};

fn wire<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("json")
}

fn binding(name: &str) -> String {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../app/src/generated/{name}.ts"));
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// T-O7-70 (P2 to P5): each new value's spelling, read back as written.
#[test]
fn t70_spellings() {
    let names = [
        (wire(&ChatKind::Chat), "chat"),
        (wire(&ChatKind::Onboarding), "onboarding"),
        (
            wire(&HarnessNoteKind::OnboardingListing),
            "onboardingListing",
        ),
        (
            wire(&HarnessNoteKind::OnboardingLastCall),
            "onboardingLastCall",
        ),
        (wire(&StopReason::OnboardingLimit), "onboardingLimit"),
        (wire(&InvalidParamsReason::OnboardingChat), "onboardingChat"),
        (
            wire(&InvalidParamsReason::OnboardingRunning),
            "onboardingRunning",
        ),
        (wire(&ShellName::GitBash), "gitBash"),
        (wire(&ShellName::Powershell), "powershell"),
    ];
    for (value, name) in names {
        assert_eq!(value, name);
    }
    assert!(serde_json::from_value::<ChatKind>(json!("mystery")).is_err());
}

/// T-O7-70 (T2, P4): a proposal's shape, with `install` as `null` when there is none.
#[test]
fn t70_the_proposal() {
    let check = |name: &str, command: &str| ProposedCheck {
        name: name.to_owned(),
        command: command.to_owned(),
    };
    let proposal = ProjectConfigProposal {
        test: vec![check("unit", "npm test")],
        constraint: vec![check("lint", "npm run lint")],
        test_files: vec!["test/**".to_owned()],
        check_config: vec![".eslintrc.json".to_owned()],
        critical_paths: vec!["src/auth/**".to_owned()],
        install: None,
        copy_ignored: vec![".env.local".to_owned()],
    };
    let shape = json!({
        "test": [{ "name": "unit", "command": "npm test" }],
        "constraint": [{ "name": "lint", "command": "npm run lint" }],
        "testFiles": ["test/**"],
        "checkConfig": [".eslintrc.json"],
        "criticalPaths": ["src/auth/**"],
        "install": null,
        "copyIgnored": [".env.local"],
    });
    assert_eq!(wire(&proposal), shape);
    let event = ChatEvent::OnboardingProposal {
        task_id: "t".to_owned(),
        call_id: "c".to_owned(),
        proposal: proposal.clone(),
    };
    let sent =
        json!({ "type": "onboardingProposal", "taskId": "t", "callId": "c", "proposal": shape });
    assert_eq!(wire(&event), sent);
    assert_eq!(
        wire(&serde_json::from_value::<ChatEvent>(sent).expect("reads")),
        wire(&event)
    );
    let with = ProjectConfigProposal {
        install: Some("npm ci".to_owned()),
        ..proposal
    };
    assert_eq!(wire(&with)["install"], "npm ci");
    assert_eq!(
        serde_json::from_value::<ProjectConfigProposal>(wire(&with)).expect("reads"),
        with
    );
}

/// T-O7-70 (P2): a `ChatInfo` always says its kind, and one from an older daemon is a plain chat.
#[test]
fn t70_chat_info() {
    let old = json!({
        "chatId": "c", "projectId": "p", "folder": "f", "state": "idle",
        "createdAt": "2026-12-19T10:00:00Z", "lastSeq": 0, "mode": "ask",
        "pendingAsk": false, "openTask": false, "autoNoticeVersion": null, "autoDegraded": []
    });
    let info: ChatInfo = serde_json::from_value(old).expect("an older daemon's chat");
    assert_eq!(info.kind, ChatKind::Chat);
    assert_eq!(wire(&info)["kind"], "chat");
}

/// T-O7-70 (P4, N2): the generated TypeScript, and that no removed name is left.
#[test]
fn t70_the_bindings() {
    assert!(binding("ProjectConfigProposal").contains("install: string | null"));
    let check = binding("ProposedCheck");
    let body = check.split_once("ProposedCheck = {").expect("a type").1;
    let fields: Vec<&str> = body
        .split(['\n', ',', '{', '}'])
        .map(str::trim)
        .filter(|l| l.ends_with(": string"))
        .collect();
    assert_eq!(fields, ["name: string", "command: string"]);
    assert!(binding("ChatKind").contains(r#""chat" | "onboarding""#));
    assert!(binding("ChatEvent").contains("onboardingProposal"));

    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let removed = ["modelCall", "Cap"].concat();
    for dir in [
        "protocol/src",
        "../app/src/generated",
        "agent/src",
        "agent/src/run",
        "store/src",
        "daemon/src",
    ] {
        for e in std::fs::read_dir(crates.join(dir)).expect(dir).flatten() {
            if e.path().is_file() {
                let text = std::fs::read_to_string(e.path()).expect("text");
                assert!(!text.contains(&removed), "{}", e.path().display());
            }
        }
    }
}
