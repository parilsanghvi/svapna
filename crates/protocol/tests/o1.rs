//! The project config on the wire (O1 P4 to P7): T-O1-65, 67, 68 and 69, from o1-project-config-tests.md.

use serde::Serialize;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatMode, ConfigChange, ConfigChangeKind, ConfigProblem, ConfigProblemKind, Escalation,
    InvalidParamsData, InvalidParamsReason, ProjectCheck, ProjectConfig,
    ProjectConfigAcknowledgeResult, ProjectConfigState, ProjectConfigStatusParams, ReviewLevel,
    method,
};

fn wire<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("json")
}

/// T-O1-68 (P6): every type's keys and names on the wire, read back as written.
#[test]
fn t68_shapes() {
    let default_mode: ChatMode = ChatMode::AcceptEdits;
    let config = ProjectConfig {
        test: vec![ProjectCheck {
            name: "n".to_owned(),
            command: "c".to_owned(),
            folder: ".".to_owned(),
            timeout_minutes: 10,
        }],
        default_mode,
        escalation: Escalation::ShowPlan,
        review_minimum: ReviewLevel::Inspect,
        ..ProjectConfig::default()
    };
    let json = json!({
        "test": [{ "name": "n", "command": "c", "folder": ".", "timeoutMinutes": 10 }],
        "constraint": [],
        "criteria": "",
        "testFiles": [],
        "checkConfig": [],
        "criticalPaths": [],
        "copyIgnored": [],
        "install": "",
        "defaultMode": "acceptEdits",
        "gateRetries": 2,
        "escalation": "showPlan",
        "reviewMinimum": "inspect",
    });
    assert_eq!(wire(&config), json);
    assert_eq!(
        serde_json::from_value::<ProjectConfig>(json).expect("reads"),
        config
    );
    let names = |v: Vec<Value>| -> Vec<String> {
        v.iter()
            .map(|v| v.as_str().expect("a name").to_owned())
            .collect()
    };
    assert_eq!(
        names(vec![
            wire(&ReviewLevel::Auto),
            wire(&ReviewLevel::Approve),
            wire(&ReviewLevel::Inspect),
            wire(&Escalation::Ask),
            wire(&Escalation::ShowPlan),
        ]),
        ["auto", "approve", "inspect", "ask", "showPlan"]
    );
    assert_eq!(
        names(vec![
            wire(&ConfigChangeKind::Added),
            wire(&ConfigChangeKind::Removed),
            wire(&ConfigChangeKind::Changed),
            wire(&ProjectConfigState::Ok),
            wire(&ProjectConfigState::ChangedOutside),
            wire(&ProjectConfigState::Unreadable),
        ]),
        [
            "added",
            "removed",
            "changed",
            "ok",
            "changedOutside",
            "unreadable"
        ]
    );
    let kinds = [
        ConfigProblemKind::Syntax,
        ConfigProblemKind::NotUtf8,
        ConfigProblemKind::Empty,
        ConfigProblemKind::Version,
        ConfigProblemKind::WrongType,
        ConfigProblemKind::InvalidValue,
        ConfigProblemKind::TooLarge,
        ConfigProblemKind::Locked,
        ConfigProblemKind::Io,
    ];
    assert_eq!(
        names(kinds.iter().map(wire).collect()),
        [
            "syntax",
            "notUtf8",
            "empty",
            "version",
            "wrongType",
            "invalidValue",
            "tooLarge",
            "locked",
            "io"
        ]
    );
    assert_eq!(wire(&ProjectConfigAcknowledgeResult {}), json!({}));
}

/// T-O1-65 (P4): `changes`, `problem` and the parts of a change are left out when there are none; `hash` is `null`.
#[test]
fn t65_status_json() {
    let mut status = ProjectConfigStatusParams {
        project_id: "p".to_owned(),
        state: ProjectConfigState::Ok,
        exists: false,
        hash: None,
        file: "f".to_owned(),
        changes: None,
        problem: None,
        unknown_keys: Vec::new(),
    };
    let bare = json!({
        "projectId": "p", "state": "ok", "exists": false, "hash": null, "file": "f", "unknownKeys": [],
    });
    assert_eq!(wire(&status), bare);
    status.changes = Some(vec![ConfigChange {
        field: "criteria".to_owned(),
        check: None,
        attribute: None,
        change: ConfigChangeKind::Added,
        before: None,
        after: Some("x".to_owned()),
    }]);
    status.problem = Some(ConfigProblem {
        kind: ConfigProblemKind::Io,
        field: None,
    });
    let full = wire(&status);
    assert_eq!(
        full["changes"],
        json!([{ "field": "criteria", "change": "added", "after": "x" }])
    );
    assert_eq!(full["problem"], json!({ "kind": "io" }));
}

/// T-O1-67 (P5): the new reasons beside the old ones, and `field` only when there is one.
#[test]
fn t67_errors() {
    for (reason, name) in [
        (InvalidParamsReason::ConfigHeld, "configHeld"),
        (InvalidParamsReason::ConfigUnreadable, "configUnreadable"),
        (InvalidParamsReason::InvalidConfig, "invalidConfig"),
        (InvalidParamsReason::HashMismatch, "hashMismatch"),
        (InvalidParamsReason::UnknownProject, "unknownProject"),
    ] {
        assert_eq!(wire(&reason), name);
        let data = InvalidParamsData {
            reason,
            ask_id: None,
            last_seq: None,
            message: None,
            field: None,
        };
        assert_eq!(wire(&data), json!({ "reason": name }));
    }
    let data = InvalidParamsData {
        reason: InvalidParamsReason::InvalidConfig,
        ask_id: None,
        last_seq: None,
        message: None,
        field: Some("test[0].name".to_owned()),
    };
    assert_eq!(
        wire(&data),
        json!({ "reason": "invalidConfig", "field": "test[0].name" })
    );
}

/// T-O1-68 (P6, C3, C4): the caps and defaults.
#[test]
fn t68_caps() {
    use svapna_protocol as p;
    assert_eq!(p::MAX_CHECKS, 20);
    assert_eq!(p::MAX_CHECK_NAME_CHARS, 80);
    assert_eq!((p::MAX_COMMAND_CHARS, p::MAX_INSTALL_CHARS), (500, 500));
    assert_eq!(p::MAX_FOLDER_CHARS, 260);
    assert_eq!((p::MIN_TIMEOUT_MINUTES, p::MAX_TIMEOUT_MINUTES), (1, 60));
    assert_eq!(p::MAX_CRITERIA_CHARS, 1_000);
    assert_eq!((p::MAX_GLOB_CHARS, p::MAX_GLOBS), (300, 200));
    assert_eq!(p::MAX_GATE_RETRIES, 10);
    assert_eq!(p::DEFAULT_GATE_RETRIES, 2);
    assert_eq!(p::DEFAULT_TIMEOUT_MINUTES, 10);
    assert_eq!(p::DEFAULT_FOLDER, ".");
}

/// T-O1-68 (P6, P1.1 P2): each type has its generated TypeScript.
#[test]
fn t68_generated() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/generated");
    for name in [
        "ProjectConfig",
        "ProjectCheck",
        "ReviewLevel",
        "Escalation",
        "ProjectConfigState",
        "ProjectConfigStatusParams",
        "ConfigChange",
        "ConfigProblem",
        "ProjectConfigGetParams",
        "ProjectConfigGetResult",
        "ProjectConfigSetParams",
        "ProjectConfigSetResult",
        "ProjectConfigAcknowledgeParams",
        "ProjectConfigAcknowledgeResult",
        "ProjectConfigConstants",
    ] {
        assert!(dir.join(format!("{name}.ts")).is_file(), "{name}.ts");
    }
}

/// T-O1-69 (P7): the wire names.
#[test]
fn t69_names() {
    assert_eq!(method::PROJECT_CONFIG_GET, "projectConfig.get");
    assert_eq!(method::PROJECT_CONFIG_SET, "projectConfig.set");
    assert_eq!(
        method::PROJECT_CONFIG_ACKNOWLEDGE,
        "projectConfig.acknowledge"
    );
    assert_eq!(method::PROJECT_CONFIG_STATUS, "projectConfig.status");
}
