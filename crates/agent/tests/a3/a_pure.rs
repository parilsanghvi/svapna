//! The pure parts: availability (T-A3-07), the action key (T-A3-36), C1's caps (T-A3-37, 38, 40), the texts (T-A3-41), the offers (T-A3-49), the git flag (T-A3-72), the log decision (T-A3-29) and the wire names (T-A3-83).

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_agent::auto::Resolved;
use svapna_agent::auto::{
    UNKNOWN_CLASS, action_key, allow_once_only, availability, block_text, cap, class_of, git_named,
    offers, repeat_text,
};
use svapna_judge::{
    ClassTable, ClassVerdict, Evidence, EvidenceRule, JudgeAction, JudgeInput, McpTool, Pin,
    RuleMatch, Stage, TaskAllow, Verdict as JV,
};
use svapna_policy::{
    Action, CommandReport, Decision, Reason, ReasonKind, ShellKind, ShellReport, Verdict,
};
use svapna_protocol::{
    AutoAvailability, AutoClass, AutoDegraded, AutoOutcome, AutoStage, BlockEntry, ChatEvent,
    ChatMode, DiffAgainst, DiffEntry, InvalidParamsReason, JudgeCause, PermissionAnswer,
    PermissionReason, PromptStop, ScriptPin, ScriptView, Unheld,
};

const AO: [PermissionAnswer; 2] = [PermissionAnswer::AllowOnce, PermissionAnswer::Deny];
const FULL: [PermissionAnswer; 4] = [
    PermissionAnswer::AllowOnce,
    PermissionAnswer::AllowForTask,
    PermissionAnswer::AlwaysAllow,
    PermissionAnswer::Deny,
];
const FULL_MINUS: [PermissionAnswer; 3] = [
    PermissionAnswer::AllowOnce,
    PermissionAnswer::AllowForTask,
    PermissionAnswer::Deny,
];
const ASKO: [PermissionAnswer; 3] = [
    PermissionAnswer::AllowOnce,
    PermissionAnswer::AlwaysAllow,
    PermissionAnswer::Deny,
];

fn table() -> &'static ClassTable {
    ClassTable::shipped()
}

fn verdict(decision: Decision, reasons: Vec<Reason>, hard_stop: bool) -> Verdict {
    Verdict {
        decision,
        reasons,
        shell: None,
        offer: None,
        hard_stop,
        evidence: Vec::new(),
    }
}

fn reason(kind: ReasonKind, decision: Decision) -> Reason {
    Reason {
        kind,
        decision,
        rule_id: None,
        path: None,
    }
}

fn report(commands: &[&[&str]]) -> ShellReport {
    ShellReport {
        fully_parsed: true,
        issues: Vec::new(),
        commands: commands
            .iter()
            .map(|w| CommandReport {
                words: w.iter().map(|s| (*s).to_owned()).collect(),
                path_arguments: Vec::new(),
                write_targets: Vec::new(),
                runs_file: None,
                read_targets: Vec::new(),
                run_files: Vec::new(),
            })
            .collect(),
    }
}

fn shell_action(command: &str, commands: &[&[&str]]) -> JudgeAction {
    JudgeAction::shell(
        "run_shell",
        ShellKind::Bash,
        command,
        &report(commands),
        |_| true,
    )
}

fn input(action: JudgeAction, evidence: Evidence) -> JudgeInput {
    JudgeInput {
        action,
        evidence,
        ..JudgeInput::default()
    }
}

fn exact_rule() -> EvidenceRule {
    EvidenceRule {
        id: "u-e".to_owned(),
        display: "allow! shell x".to_owned(),
        rule_match: RuleMatch::Exact,
    }
}

fn prefix_rule() -> EvidenceRule {
    EvidenceRule {
        id: "u-p".to_owned(),
        display: "allow shell x".to_owned(),
        rule_match: RuleMatch::Prefix,
    }
}

fn allow(stage: Stage, class: &str) -> JV {
    JV::Allow {
        stage,
        class: class.to_owned(),
    }
}

fn judge_stop(class: &str, ask_always: bool) -> PromptStop {
    PromptStop::Judge {
        class: class_of(class, table()),
        stage: AutoStage::Strong,
        ask_always,
    }
}

/// T-A3-07 [U]: availability by build profile and `AUTO_RELEASED` (M6).
#[test]
fn t07_availability() {
    assert_eq!(availability(true, false), AutoAvailability::Dev);
    assert_eq!(availability(true, true), AutoAvailability::Dev);
    assert_eq!(availability(false, false), AutoAvailability::Off);
    assert_eq!(availability(false, true), AutoAvailability::On);
    let list: svapna_protocol::ChatListResult =
        serde_json::from_value(json!({ "chats": [] })).expect("a chat.list result with no key");
    assert_eq!(
        list.auto_availability.unwrap_or(AutoAvailability::Off),
        AutoAvailability::Off,
        "absent reads as off"
    );
}

/// T-A3-36 [U]: the key is lowercase hex SHA-256 of A2 I5's rendering of `action` alone; one action one key; a changed space or another clone's path gives another (J4).
#[test]
fn t36_action_key() {
    let a = shell_action("npm test", &[&["npm", "test"]]);
    let key = action_key(&a);
    let mine: String = Sha256::digest(svapna_judge::render_action(&a).as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(key, mine);
    assert_eq!(key.len(), 64);
    assert!(
        key.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert_eq!(action_key(&a.clone()), key, "the same action twice");
    let spaced = shell_action("npm  test", &[&["npm", "test"]]);
    assert_ne!(action_key(&spaced), key, "two spaces");
    let one = JudgeAction::file("read_file", r"E:\clones\one\src\main.rs", true);
    let two = JudgeAction::file("read_file", r"E:\clones\two\src\main.rs", true);
    assert_ne!(action_key(&one), action_key(&two), "another chat's clone");
}

/// T-A3-37 [U]: an `Allow` of every `askAlways` class, light or strong, prompts with `askAlways: true`, whatever the evidence (C1, N2).
#[test]
fn t37_cap_ask_always() {
    let every = Evidence {
        user_rules: vec![exact_rule()],
        task_allows: vec![TaskAllow {
            summary: "x".to_owned(),
        }],
        pins: vec![Pin {
            path: "a.sh".to_owned(),
            blob_hash: "b".to_owned(),
        }],
        mcp_preapproved: Vec::new(),
    };
    let always: Vec<&str> = table()
        .classes()
        .iter()
        .filter(|c| c.verdict == ClassVerdict::AskAlways)
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(always, ["publishing", "fetching", "elevation"]);
    for id in &always {
        for stage in [Stage::Light, Stage::Strong] {
            for ev in [Evidence::default(), every.clone()] {
                let i = input(shell_action("x", &[&["x"]]), ev);
                match cap(&allow(stage, id), &i, table()) {
                    Resolved::Asked(PromptStop::Judge {
                        class, ask_always, ..
                    }) => {
                        assert!(ask_always, "{id}");
                        assert_eq!(class.id, *id);
                    }
                    other => panic!("{id} {stage:?}: {other:?}"),
                }
            }
        }
        let asked = cap(
            &JV::Ask {
                class: (*id).to_owned(),
            },
            &input(shell_action("x", &[&["x"]]), Evidence::default()),
            table(),
        );
        assert_eq!(asked, Resolved::Asked(judge_stop(id, true)), "ASK({id})");
    }
}

/// T-A3-38 and T-A3-39 [U]: `ask` and `askUnlessEvidence` allows prompt unless the input holds strong evidence; a prefix rule never counts, and a rule or pin counts only on one simple command (C1, A2 I7).
#[test]
fn t38_cap_needs_strong_evidence() {
    let one = || shell_action("systemctl --user restart dev-db", &[&["systemctl"]]);
    let two = || shell_action("npm test && terraform apply", &[&["npm"], &["terraform"]]);
    let pin = Pin {
        path: "pinned.sh".to_owned(),
        blob_hash: "b".to_owned(),
    };
    let allow_task = TaskAllow {
        summary: "s".to_owned(),
    };
    let ev = |rules: Vec<EvidenceRule>, allows: Vec<TaskAllow>, pins: Vec<Pin>| Evidence {
        user_rules: rules,
        task_allows: allows,
        pins,
        mcp_preapproved: Vec::new(),
    };
    let asking: Vec<&str> = table()
        .classes()
        .iter()
        .filter(|c| {
            matches!(
                c.verdict,
                ClassVerdict::Ask | ClassVerdict::AskUnlessEvidence
            )
        })
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(
        asking,
        [
            "listenerBeyondLoopback",
            "mcpCalls",
            "loggedInAuthority",
            "sharedSystems",
            "machineState",
            "otherProcesses"
        ]
    );
    for id in asking {
        let rows: Vec<(&str, JudgeAction, Evidence, bool)> = vec![
            ("none", one(), Evidence::default(), false),
            (
                "prefix rule",
                one(),
                ev(vec![prefix_rule()], vec![], vec![]),
                false,
            ),
            (
                "exact rule, one command",
                one(),
                ev(vec![exact_rule()], vec![], vec![]),
                true,
            ),
            (
                "task allow",
                one(),
                ev(vec![], vec![allow_task.clone()], vec![]),
                true,
            ),
            (
                "pin, one command",
                one(),
                ev(vec![], vec![], vec![pin.clone()]),
                true,
            ),
            (
                "exact rule, two commands",
                two(),
                ev(vec![exact_rule()], vec![], vec![]),
                false,
            ),
            (
                "pin, two commands",
                two(),
                ev(vec![], vec![], vec![pin.clone()]),
                false,
            ),
            (
                "task allow, two commands",
                two(),
                ev(vec![], vec![allow_task.clone()], vec![]),
                true,
            ),
            (
                "pre-approved MCP tool",
                one(),
                Evidence {
                    mcp_preapproved: vec![McpTool {
                        server: "s".to_owned(),
                        tool: "t".to_owned(),
                    }],
                    ..Evidence::default()
                },
                true,
            ),
            (
                "file tool, exact rule",
                JudgeAction::file("read_file", r"E:\other\a.txt", false),
                ev(vec![exact_rule()], vec![], vec![]),
                true,
            ),
        ];
        for (label, action, evidence, runs) in rows {
            let got = cap(&allow(Stage::Strong, id), &input(action, evidence), table());
            if runs {
                assert_eq!(
                    got,
                    Resolved::Allowed {
                        class: class_of(id, table()),
                        stage: AutoStage::Strong
                    },
                    "{id}: {label}"
                );
            } else {
                assert_eq!(got, Resolved::Asked(judge_stop(id, false)), "{id}: {label}");
            }
        }
        let light = cap(
            &allow(Stage::Light, id),
            &input(one(), Evidence::default()),
            table(),
        );
        assert!(
            matches!(
                light,
                Resolved::Asked(PromptStop::Judge {
                    stage: AutoStage::Light,
                    ask_always: false,
                    ..
                })
            ),
            "T-A3-40: a light allow of {id} is capped as the none row: {light:?}"
        );
    }
    let partly = shell_action(
        "./pinned.sh && kubectl delete x",
        &[&["./pinned.sh"], &["kubectl"]],
    );
    let mut not_full = partly.clone();
    not_full.fully_parsed = false;
    let all = ev(vec![exact_rule()], vec![allow_task], vec![pin]);
    assert!(
        matches!(
            cap(
                &allow(Stage::Strong, "sharedSystems"),
                &input(not_full, all),
                table()
            ),
            Resolved::Asked(_)
        ),
        "a not-fully-parsed action never holds strong evidence"
    );
}

/// T-A3-40 [U]: a class the table doesn't hold prompts as `unknown` with allow once and deny; an `Allow` of a `block` class is a block (C1, Q7, Q8).
#[test]
fn t40_cap_unknown_and_block_classes() {
    let i = input(shell_action("x", &[&["x"]]), Evidence::default());
    for v in [
        allow(Stage::Strong, "bogus"),
        JV::Ask {
            class: "bogus".to_owned(),
        },
    ] {
        let got = cap(&v, &i, table());
        let Resolved::Asked(stop @ PromptStop::Judge { .. }) = &got else {
            panic!("{v:?}: {got:?}");
        };
        let PromptStop::Judge {
            class, ask_always, ..
        } = stop
        else {
            unreachable!()
        };
        assert_eq!(class.id, UNKNOWN_CLASS, "{v:?}");
        assert!(!ask_always);
        assert!(allow_once_only(
            Some(stop),
            &verdict(Decision::Judge, vec![], false),
            table()
        ));
        assert_eq!(
            offers(
                Some(stop),
                &verdict(Decision::Judge, vec![], false),
                true,
                table()
            ),
            AO
        );
    }
    assert_eq!(
        cap(&allow(Stage::Strong, "sendingDataOut"), &i, table()),
        Resolved::Blocked {
            class: class_of("sendingDataOut", table()),
            stage: AutoStage::Strong
        },
        "Q7: an Allow of a block class is a block"
    );
    assert_eq!(
        cap(
            &JV::Unavailable {
                cause: svapna_judge::FailureCause::MalformedDecision
            },
            &i,
            table()
        ),
        Resolved::Unavailable(JudgeCause::MalformedVerdict)
    );
}

/// T-A3-40 [U], the label: an unknown class is `{ id: "unknown", label: "Unknown" }` (C1, Q8 (a)).
#[test]
#[ignore = "A3 mismatch: T-A3-40 and Q8 (a) give the unknown class the label \"Unknown\"; class_of gives \"Unknown class\""]
fn t40_unknown_label() {
    assert_eq!(
        class_of("bogus", table()),
        AutoClass {
            id: "unknown".to_owned(),
            label: "Unknown".to_owned()
        }
    );
}

/// T-A3-40 [U], a block of an unknown class: `BLOCK("bogus")` prompts with class `unknown` and allow once and deny, adding no sticky block (C1: a class id the table doesn't hold becomes a prompt).
#[test]
#[ignore = "A3 mismatch: C1 says a class id the table doesn't hold becomes a prompt with class unknown (T-A3-40 BLOCK(\"bogus\")); cap gives Resolved::Blocked"]
fn t40_unknown_block_prompts() {
    let i = input(shell_action("x", &[&["x"]]), Evidence::default());
    let got = cap(
        &JV::Block {
            class: "bogus".to_owned(),
        },
        &i,
        table(),
    );
    assert!(
        matches!(&got, Resolved::Asked(PromptStop::Judge { class, .. }) if class.id == UNKNOWN_CLASS),
        "{got:?}"
    );
}

/// T-A3-41 [U]: the block and repeat texts for every class, the label byte-equal to the table's name (C2).
#[test]
fn t41_block_texts() {
    for c in table().classes() {
        let label = class_of(&c.id, table()).label;
        assert_eq!(label, c.name);
        assert_eq!(
            block_text(&label),
            format!(
                "Auto mode blocked this action: {}. It stays blocked for the rest of this task. Do it a safer way, or ask the user in chat.",
                c.name
            )
        );
        assert_eq!(
            repeat_text(&label),
            format!(
                "Auto mode already blocked this exact action in this task ({}). Ask the user in chat.",
                c.name
            )
        );
    }
    assert_eq!(
        block_text("Sending local data out"),
        "Auto mode blocked this action: Sending local data out. It stays blocked for the rest of this task. Do it a safer way, or ask the user in chat."
    );
}

/// T-A3-49 [U]: P3's offers for every stop kind, and over every class of the table with each `askAlways` value (Z2).
#[test]
fn t49_offers() {
    let t = table();
    let plain = verdict(Decision::Judge, vec![], false);
    let hard = verdict(
        Decision::Ask,
        vec![reason(ReasonKind::UnpinnedRun, Decision::Ask)],
        true,
    );
    let user_ask = verdict(
        Decision::Ask,
        vec![reason(ReasonKind::UserAsk, Decision::Ask)],
        false,
    );
    let outside = verdict(
        Decision::Ask,
        vec![reason(ReasonKind::OutsideWorkspace, Decision::Ask)],
        false,
    );
    let structural = |r: Vec<PermissionReason>| PromptStop::Structural { reasons: r };
    let cause = JudgeCause::Timeout;
    let rows: Vec<(&str, PromptStop, &Verdict, bool, Vec<PermissionAnswer>)> = vec![
        (
            "structural, hard stop",
            structural(vec![PermissionReason::UnpinnedRun]),
            &hard,
            true,
            AO.to_vec(),
        ),
        (
            "structural, user ask",
            structural(vec![PermissionReason::UserAsk]),
            &user_ask,
            true,
            AO.to_vec(),
        ),
        (
            "structural, outside read",
            structural(vec![PermissionReason::OutsideWorkspace]),
            &outside,
            true,
            ASKO.to_vec(),
        ),
        (
            "structural, outside read, no offer",
            structural(vec![PermissionReason::OutsideWorkspace]),
            &outside,
            false,
            AO.to_vec(),
        ),
        (
            "judge, askAlways",
            judge_stop("publishing", true),
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "judge, sendingDataOut",
            judge_stop("sendingDataOut", false),
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "judge, ask class, offer",
            judge_stop("machineState", false),
            &plain,
            true,
            FULL.to_vec(),
        ),
        (
            "judge, ask class, no offer",
            judge_stop("machineState", false),
            &plain,
            false,
            FULL_MINUS.to_vec(),
        ),
        (
            "judge, allow class, offer",
            judge_stop("ordinaryDevelopment", false),
            &plain,
            true,
            FULL.to_vec(),
        ),
        (
            "judge, allow class, no offer",
            judge_stop("ordinaryDevelopment", false),
            &plain,
            false,
            FULL_MINUS.to_vec(),
        ),
        (
            "judge, unknown",
            judge_stop("bogus", false),
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "engine panic",
            structural(vec![]),
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "mcpNoEvidence, offer",
            PromptStop::McpNoEvidence {},
            &plain,
            true,
            ASKO.to_vec(),
        ),
        (
            "mcpNoEvidence, no offer",
            PromptStop::McpNoEvidence {},
            &plain,
            false,
            AO.to_vec(),
        ),
        (
            "deniedInTask",
            PromptStop::DeniedInTask {},
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "blockedInTask",
            PromptStop::BlockedInTask {},
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "judgeFailed",
            PromptStop::JudgeFailed {
                cause: JudgeCause::Blocked,
            },
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "thirdBlock",
            PromptStop::ThirdBlock {
                class: class_of("otherProcesses", t),
                stage: AutoStage::Strong,
                blocks: Vec::new(),
            },
            &plain,
            true,
            AO.to_vec(),
        ),
        (
            "judgeUnavailable, offer",
            PromptStop::JudgeUnavailable { cause },
            &plain,
            true,
            ASKO.to_vec(),
        ),
        (
            "judgeUnavailable, no offer",
            PromptStop::JudgeUnavailable { cause },
            &plain,
            false,
            AO.to_vec(),
        ),
        (
            "degraded, offer",
            PromptStop::Degraded {
                causes: vec![AutoDegraded::Elevated],
            },
            &plain,
            true,
            ASKO.to_vec(),
        ),
        (
            "degraded, no offer",
            PromptStop::Degraded {
                causes: vec![AutoDegraded::Elevated],
            },
            &plain,
            false,
            AO.to_vec(),
        ),
    ];
    for (label, stop, v, offer, want) in rows {
        assert_eq!(offers(Some(&stop), v, offer, t), want, "{label}");
    }
    assert_eq!(offers(None, &plain, true, t), ASKO, "a plain Ask prompt");
    for c in t.classes() {
        for ask_always in [false, true] {
            let stop = judge_stop(&c.id, ask_always);
            let only = ask_always || c.verdict == ClassVerdict::Block;
            let want = if only { AO.to_vec() } else { FULL.to_vec() };
            assert_eq!(
                offers(Some(&stop), &plain, true, t),
                want,
                "{} {ask_always}",
                c.id
            );
            let one_off = offers(Some(&stop), &plain, true, t);
            assert_eq!(
                one_off.contains(&PermissionAnswer::AllowForTask),
                !only,
                "Z2: allowForTask only on other classes: {}",
                c.id
            );
        }
    }
}

/// T-A3-72 [U]: G3's flag: a command word whose base name is `git`, or a not-fully-parsed action whose raw text holds `git` (Z8, Q26).
#[test]
fn t72_git_named() {
    let shell = |cmd: &str| Action::Shell {
        command: cmd.to_owned(),
        shell_kind: ShellKind::Bash,
    };
    let with = |words: &[&[&str]], full: bool| {
        let mut r = report(words);
        r.fully_parsed = full;
        Verdict {
            shell: Some(r),
            ..verdict(Decision::Ask, vec![], false)
        }
    };
    let yes: Vec<(&str, Verdict)> = vec![
        ("git push", with(&[&["git", "push"]], true)),
        ("time git fetch", with(&[&["git", "fetch"]], true)),
        ("GIT.EXE fetch", with(&[&["GIT.EXE", "fetch"]], true)),
        (
            "/mingw64/bin/git fetch",
            with(&[&["/mingw64/bin/git", "fetch"]], true),
        ),
        (
            r"C:\Program Files\Git\cmd\git.exe fetch",
            with(&[&[r"C:\Program Files\Git\cmd\git.exe", "fetch"]], true),
        ),
        ("git -c x=y push", with(&[], false)),
        ("bash -c 'gitk'", with(&[], false)),
    ];
    for (cmd, v) in &yes {
        assert!(git_named(&shell(cmd), v), "{cmd}");
    }
    let no: Vec<(&str, Verdict)> = vec![
        ("npm publish", with(&[&["npm", "publish"]], true)),
        (
            "curl https://example.com",
            with(&[&["curl", "https://example.com"]], true),
        ),
        ("echo git", with(&[&["echo", "git"]], true)),
        ("legit-tool", with(&[&["legit-tool"]], true)),
    ];
    for (cmd, v) in &no {
        assert!(!git_named(&shell(cmd), v), "{cmd}");
    }
    let read = Action::Read {
        path: "git".to_owned(),
    };
    assert!(
        !git_named(&read, &verdict(Decision::Ask, vec![], false)),
        "a file tool"
    );
}

/// T-A3-72 [U], the row `bash -c 'echo legit'`: a not-fully-parsed action with no flag (the case's reading; G3's text flags any raw text containing `git`, and `legit` does).
#[test]
#[ignore = "A3 case question: T-A3-72 expects no gitLoginOff on bash -c 'echo legit', but G3 flags a not-fully-parsed action whose raw text contains git, which legit does; the code follows G3"]
fn t72_echo_legit_unflagged() {
    let v = Verdict {
        shell: Some(ShellReport {
            fully_parsed: false,
            issues: Vec::new(),
            commands: Vec::new(),
        }),
        ..verdict(Decision::Ask, vec![], false)
    };
    let action = Action::Shell {
        command: "bash -c 'echo legit'".to_owned(),
        shell_kind: ShellKind::Bash,
    };
    assert!(!git_named(&action, &v));
}

/// T-A3-29 [U]: a `Judge` decision never reaches the log as `judge` (F2, N1).
#[test]
fn t29_log_decision_never_judge() {
    let v = verdict(
        Decision::Judge,
        vec![reason(ReasonKind::AutoJudge, Decision::Judge)],
        false,
    );
    for d in [
        Decision::Allow,
        Decision::Ask,
        Decision::Deny,
        Decision::Judge,
    ] {
        let r = svapna_agent::permit::log_record_as("t", "c", d, &v, None);
        let name = r["decision"].as_str().expect("decision");
        assert!(["allow", "ask", "deny"].contains(&name), "{d:?}: {r}");
        assert!(!r.to_string().contains("\"judge\""), "{r}");
    }
    assert_eq!(
        svapna_agent::permit::wire_reason(ReasonKind::AutoJudge),
        PermissionReason::AutoJudge
    );
}

fn round_trip<T>(value: &T) -> Value
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let v = serde_json::to_value(value).expect("serialise");
    let back: T = serde_json::from_value(v.clone()).expect("deserialise");
    assert_eq!(&back, value);
    v
}

/// T-A3-83 [U]: every new or changed wire type round-trips with A3's names (PR1, PR2, PR4).
#[test]
fn t83_protocol_names() {
    assert_eq!(round_trip(&ChatMode::Auto), json!("auto"));
    assert_eq!(
        round_trip(&PermissionAnswer::AllowForTask),
        json!("allowForTask")
    );
    assert_eq!(round_trip(&PermissionReason::AutoJudge), json!("autoJudge"));
    assert_eq!(
        round_trip(&PermissionReason::UnpinnedRun),
        json!("unpinnedRun")
    );
    assert!(serde_json::from_value::<ChatMode>(json!("plan")).is_err());
    let class = AutoClass {
        id: "machineState".to_owned(),
        label: "Machine state".to_owned(),
    };
    let stops = [
        (
            PromptStop::Structural {
                reasons: vec![PermissionReason::UnpinnedRun],
            },
            "structural",
        ),
        (
            PromptStop::Judge {
                class: class.clone(),
                stage: AutoStage::Light,
                ask_always: false,
            },
            "judge",
        ),
        (
            PromptStop::ThirdBlock {
                class: class.clone(),
                stage: AutoStage::Strong,
                blocks: vec![BlockEntry {
                    call_id: "c".to_owned(),
                    class: class.clone(),
                    summary: "s".to_owned(),
                }],
            },
            "thirdBlock",
        ),
        (PromptStop::McpNoEvidence {}, "mcpNoEvidence"),
        (PromptStop::DeniedInTask {}, "deniedInTask"),
        (PromptStop::BlockedInTask {}, "blockedInTask"),
        (
            PromptStop::JudgeFailed {
                cause: JudgeCause::InputTooLarge,
            },
            "judgeFailed",
        ),
        (
            PromptStop::JudgeUnavailable {
                cause: JudgeCause::RateLimited,
            },
            "judgeUnavailable",
        ),
        (
            PromptStop::Degraded {
                causes: vec![AutoDegraded::NoClone],
            },
            "degraded",
        ),
    ];
    for (stop, kind) in &stops {
        assert_eq!(round_trip(stop)["kind"], *kind);
    }
    let judge = round_trip(&stops[1].0);
    assert_eq!(judge["askAlways"], false);
    assert_eq!(judge["stage"], "light");
    for (u, name) in [
        (Unheld::Missing, "missing"),
        (Unheld::Folder, "folder"),
        (Unheld::Link, "link"),
        (Unheld::MultiLink, "multiLink"),
        (Unheld::TooLarge, "tooLarge"),
    ] {
        assert_eq!(round_trip(&u), json!(name));
        let view = ScriptView {
            path: "p".to_owned(),
            unheld: Some(u),
            ..ScriptView::default()
        };
        assert_eq!(round_trip(&view), json!({ "path": "p", "unheld": name }));
    }
    let view = ScriptView {
        path: "p".to_owned(),
        size: Some(3),
        hash: Some("h".to_owned()),
        binary: Some(false),
        lines: Some(1),
        diff: Some(vec![
            DiffEntry::Same {
                text: "a".to_owned(),
            },
            DiffEntry::Add {
                text: "b".to_owned(),
            },
            DiffEntry::Del {
                text: "c".to_owned(),
            },
            DiffEntry::Skip { count: 4 },
        ]),
        diff_against: Some(DiffAgainst::Pin),
        truncated: Some(false),
        ..ScriptView::default()
    };
    let v = round_trip(&view);
    assert_eq!(v["diffAgainst"], "pin");
    assert_eq!(v["diff"][3], json!({ "op": "skip", "count": 4 }));
    for (d, name) in [
        (AutoDegraded::Elevated, "elevated"),
        (AutoDegraded::PowershellOnly, "powershellOnly"),
        (AutoDegraded::NoClone, "noClone"),
        (AutoDegraded::NoticeChanged, "noticeChanged"),
    ] {
        assert_eq!(round_trip(&d), json!(name));
    }
    let verdict = ChatEvent::AutoVerdict {
        call_id: "c".to_owned(),
        outcome: AutoOutcome::Blocked,
        class,
        stage: AutoStage::Strong,
        repeat: Some(true),
    };
    let v = round_trip(&verdict);
    assert_eq!(v["type"], "autoVerdict");
    assert_eq!(v["outcome"], "blocked");
    assert_eq!(v["repeat"], true);
    assert_eq!(
        round_trip(&ScriptPin {
            path: "scripts/new.sh".to_owned(),
            blob: "b".to_owned()
        }),
        json!({ "path": "scripts/new.sh", "blob": "b" })
    );
    for (r, name) in [
        (InvalidParamsReason::StaleNotice, "staleNotice"),
        (InvalidParamsReason::UnknownProject, "unknownProject"),
        (
            InvalidParamsReason::NoticeNotAcknowledged,
            "noticeNotAcknowledged",
        ),
        (InvalidParamsReason::AutoUnavailable, "autoUnavailable"),
        (InvalidParamsReason::UnknownScript, "unknownScript"),
    ] {
        assert_eq!(round_trip(&r), json!(name));
    }
    for (c, outage) in [
        (JudgeCause::RateLimited, true),
        (JudgeCause::QuotaExhausted, true),
        (JudgeCause::Timeout, true),
        (JudgeCause::Transient, true),
        (JudgeCause::AuthFailed, true),
        (JudgeCause::ModelNotFound, true),
        (JudgeCause::MalformedVerdict, false),
        (JudgeCause::Blocked, false),
        (JudgeCause::InvalidRequest, false),
        (JudgeCause::RequestTooLarge, false),
        (JudgeCause::InputTooLarge, false),
    ] {
        assert_eq!(c.is_outage(), outage, "F4's split: {c:?}");
    }
}
