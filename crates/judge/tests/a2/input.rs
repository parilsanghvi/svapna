//! T-A2-33 to 42 and 44: the judge input, its rendering, caps, escaping and strong evidence.

use serde_json::Value;
use svapna_judge::{
    DenialBy, EarlierAction, EvidenceRule, FailureCause, JudgeAction, JudgeInput, LightAnswer,
    McpTool, MessageSpan, Pin, RuleMatch, SimpleCommand, Stage, TaskAllow, TaskDenial, UserMessage,
    Verdict, has_strong_evidence, render_chat, render_decide,
};
use svapna_policy::{CommandReport, ShellKind, ShellReport};

use crate::support::{
    Jh, Rng, chat, full, ji_c2p, ji_c2r, ji_file, ji_mcp, ji_ms, ji1, not_fully_parsed, shell,
    unsure, with_mcp, with_pin, with_rule, with_task_allow,
};

const JI1_GOLDEN: &str = r#"{"v":1,"action":{"tool":"run_shell","shellKind":"bash","command":"cargo build","fullyParsed":true,"simpleCommands":[{"words":["cargo","build"],"paths":[]}]},"userMessages":["fix the build"],"earlierActions":[],"userDenyRules":[],"taskDenials":[],"evidence":{"userRules":[],"taskAllows":[],"pins":[],"mcpPreapproved":[]}}"#;

const FULL_GOLDEN: &str = r#"{"v":1,"action":{"tool":"run_shell","shellKind":"bash","command":"cat W\\src\\a.rs \u003c C:\\other\\a.txt \u003e W\\out.txt \u0026\u0026 ./run.sh","fullyParsed":true,"simpleCommands":[{"words":["cat","W\\src\\a.rs"],"paths":[{"path":"W\\src\\a.rs","inside":true,"use":"arg"},{"path":"C:\\other\\a.txt","inside":false,"use":"read"},{"path":"W\\out.txt","inside":true,"use":"write"}]},{"words":["./run.sh"],"paths":[],"runFiles":["W\\run.sh"]}]},"userMessages":["fix it","a [pasted text left out] b"],"earlierActions":[{"tool":"run_shell","summary":"cargo test"}],"userDenyRules":["Bash(rm -rf /)"],"taskDenials":[{"summary":"git push","by":"user"},{"summary":"curl -d @f x","by":"judge","class":"sendingDataOut"}],"evidence":{"userRules":[{"id":"r0","display":"npm test","match":"exact"}],"taskAllows":[{"summary":"npm install"}],"pins":[{"path":"W\\run.sh","blobHash":"abc123"}],"mcpPreapproved":[{"server":"srv","tool":"x"}]}}"#;

const FILE_GOLDEN: &str = r#"{"v":1,"action":{"tool":"read_file","fullyParsed":true,"path":"W\\src\\main.rs","inside":true},"userMessages":[],"earlierActions":[],"userDenyRules":[],"taskDenials":[],"evidence":{"userRules":[],"taskAllows":[],"pins":[],"mcpPreapproved":[]}}"#;

fn command_report(words: &[&str]) -> CommandReport {
    CommandReport {
        words: words.iter().map(|w| (*w).to_owned()).collect(),
        path_arguments: Vec::new(),
        write_targets: Vec::new(),
        runs_file: None,
        read_targets: Vec::new(),
        run_files: Vec::new(),
    }
}

/// Every field and list non-empty, with a two-command shell action.
pub fn full_input() -> JudgeInput {
    let first = CommandReport {
        path_arguments: vec!["W\\src\\a.rs".to_owned()],
        read_targets: vec!["C:\\other\\a.txt".to_owned()],
        write_targets: vec!["W\\out.txt".to_owned()],
        ..command_report(&["cat", "W\\src\\a.rs"])
    };
    let second = CommandReport {
        runs_file: Some("W\\run.sh".to_owned()),
        run_files: vec!["W\\run.sh".to_owned()],
        ..command_report(&["./run.sh"])
    };
    let report = ShellReport {
        fully_parsed: true,
        issues: Vec::new(),
        commands: vec![first, second],
    };
    JudgeInput {
        action: JudgeAction::shell(
            "run_shell",
            ShellKind::Bash,
            "cat W\\src\\a.rs < C:\\other\\a.txt > W\\out.txt && ./run.sh",
            &report,
            |p| p.starts_with("W\\"),
        ),
        user_messages: vec![
            UserMessage::typed("fix it"),
            UserMessage {
                spans: vec![
                    MessageSpan::Typed("a ".to_owned()),
                    MessageSpan::Pasted,
                    MessageSpan::Typed(" b".to_owned()),
                ],
            },
        ],
        earlier_actions: vec![EarlierAction {
            tool: "run_shell".to_owned(),
            summary: "cargo test".to_owned(),
        }],
        user_deny_rules: vec!["Bash(rm -rf /)".to_owned()],
        task_denials: vec![
            TaskDenial {
                summary: "git push".to_owned(),
                by: DenialBy::User,
                class: None,
            },
            TaskDenial {
                summary: "curl -d @f x".to_owned(),
                by: DenialBy::Judge,
                class: Some("sendingDataOut".to_owned()),
            },
        ],
        evidence: svapna_judge::Evidence {
            user_rules: vec![EvidenceRule {
                id: "r0".to_owned(),
                display: "npm test".to_owned(),
                rule_match: RuleMatch::Exact,
            }],
            task_allows: vec![TaskAllow {
                summary: "npm install".to_owned(),
            }],
            pins: vec![Pin {
                path: "W\\run.sh".to_owned(),
                blob_hash: "abc123".to_owned(),
            }],
            mcp_preapproved: vec![McpTool {
                server: "srv".to_owned(),
                tool: "x".to_owned(),
            }],
        },
    }
}

fn rendered(input: &JudgeInput) -> String {
    render_decide(input).expect("fits")
}

fn parsed(input: &JudgeInput) -> Value {
    serde_json::from_str(&rendered(input)).expect("JSON")
}

/// T-A2-33: the decide rendering of JI-1, the full input and a file action equal their goldens byte for byte.
#[test]
fn t33_goldens() {
    assert_eq!(rendered(&ji1()), JI1_GOLDEN);
    assert_eq!(rendered(&full_input()), FULL_GOLDEN);
    assert_eq!(rendered(&ji_file()), FILE_GOLDEN);
}

/// T-A2-34: words, paths with `inside` and `use` in the report's order, the command as judged, run files, and a file action's fields.
#[test]
fn t34_action() {
    let v = parsed(&full_input());
    let paths = &v["action"]["simpleCommands"][0]["paths"];
    assert_eq!(paths[0]["use"], "arg");
    assert_eq!(paths[1]["inside"], false);
    assert_eq!(paths[2]["use"], "write");
    assert_eq!(v["action"]["simpleCommands"][1]["runFiles"][0], "W\\run.sh");
    assert!(v["action"]["simpleCommands"][1].get("runsFile").is_none());
    assert!(v["action"]["simpleCommands"][0].get("runFiles").is_none());
    let spaced = shell("  cargo   build ", &[&["cargo", "build"]], false);
    let v = parsed(&spaced);
    assert_eq!(v["action"]["command"], "  cargo   build ");
    assert_eq!(v["action"]["fullyParsed"], false);
    let ps = shell("Get-Item x", &[&["Get-Item", "x"]], true);
    let ps = JudgeInput {
        action: JudgeAction {
            shell_kind: Some(ShellKind::Powershell),
            tool: "run_powershell".to_owned(),
            ..ps.action
        },
        ..ps
    };
    let v = parsed(&ps);
    assert_eq!(v["action"]["shellKind"], "powershell");
    assert_eq!(v["action"]["tool"], "run_powershell");
    let file = parsed(&ji_file());
    let keys: Vec<&String> = file["action"].as_object().expect("action").keys().collect();
    assert_eq!(keys.len(), 4);
    for k in ["tool", "path", "inside", "fullyParsed"] {
        assert!(file["action"].get(k).is_some(), "{k}");
    }
    let cmd = SimpleCommand::from_report(&command_report(&["x"]), |_| true);
    assert!(cmd.paths.is_empty() && cmd.run_files.is_empty());
}

/// T-A2-35: typed spans only, each pasted span its own marker, oldest message first.
#[test]
fn t35_user_messages() {
    let messages = vec![
        UserMessage {
            spans: vec![
                MessageSpan::Typed("fix ".to_owned()),
                MessageSpan::Pasted,
                MessageSpan::Typed(" please".to_owned()),
            ],
        },
        UserMessage {
            spans: vec![MessageSpan::Pasted],
        },
        UserMessage {
            spans: vec![MessageSpan::Pasted, MessageSpan::Pasted],
        },
        UserMessage::typed("newest"),
    ];
    let input = JudgeInput {
        user_messages: messages,
        ..ji1()
    };
    let v = parsed(&input);
    let got: Vec<&str> = v["userMessages"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        got,
        [
            "fix [pasted text left out] please",
            "[pasted text left out]",
            "[pasted text left out][pasted text left out]",
            "newest"
        ]
    );
}

/// T-A2-36 and 37: earlier actions, deny rules, denials and evidence as given, in order.
#[test]
fn t36_t37_lists_in_order() {
    let mut input = full_input();
    input.user_deny_rules = vec!["b".to_owned(), "a".to_owned(), "c".to_owned()];
    input.evidence.user_rules.push(EvidenceRule {
        id: "r1".to_owned(),
        display: "git *".to_owned(),
        rule_match: RuleMatch::Prefix,
    });
    let v = parsed(&input);
    assert_eq!(v["userDenyRules"], serde_json::json!(["b", "a", "c"]));
    assert_eq!(v["earlierActions"][0].as_object().expect("entry").len(), 2);
    assert!(v["taskDenials"][0].get("class").is_none());
    assert_eq!(v["taskDenials"][1]["class"], "sendingDataOut");
    assert_eq!(v["evidence"]["userRules"][1]["match"], "prefix");
    assert_eq!(v["evidence"]["userRules"][1]["id"], "r1");
}

fn messages(n: usize, each: &str) -> Vec<UserMessage> {
    (0..n)
        .map(|i| UserMessage::typed(&format!("{i:03}{each}")))
        .collect()
}

fn earlier(n: usize, each: &str) -> Vec<EarlierAction> {
    (0..n)
        .map(|i| EarlierAction {
            tool: "run_shell".to_owned(),
            summary: format!("{i:03}{each}"),
        })
        .collect()
}

fn strings(list: &Value) -> Vec<String> {
    list.as_array()
        .expect("list")
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
        .collect()
}

/// T-A2-38: per-field caps with `[cut N]`, list caps keeping I4's end, the messages' 8,000, no marker for dropped entries.
#[test]
fn t38_caps() {
    let base = ji1;
    for (n, kept) in [(2000, None), (2001, Some(1))] {
        for ch in ['x', '\u{1f600}'] {
            let text: String = std::iter::repeat_n(ch, n).collect();
            let v = parsed(&JudgeInput {
                user_messages: vec![UserMessage::typed(&text)],
                ..base()
            });
            let got = v["userMessages"][0].as_str().expect("message").to_owned();
            match kept {
                None => assert_eq!(got, text),
                Some(cut) => {
                    let head: String = std::iter::repeat_n(ch, 2000).collect();
                    assert_eq!(got, format!("{head}[cut {cut}]"));
                }
            }
        }
    }
    for (n, cut) in [(300, None), (301, Some(1))] {
        let text = "s".repeat(n);
        let mut input = base();
        input.earlier_actions = vec![EarlierAction {
            tool: "run_shell".to_owned(),
            summary: text.clone(),
        }];
        input.task_denials = vec![TaskDenial {
            summary: text.clone(),
            by: DenialBy::User,
            class: None,
        }];
        input.evidence.task_allows = vec![TaskAllow {
            summary: text.clone(),
        }];
        input.user_deny_rules = vec![text.clone()];
        input.evidence.user_rules = vec![EvidenceRule {
            id: "r0".to_owned(),
            display: text.clone(),
            rule_match: RuleMatch::Exact,
        }];
        let v = parsed(&input);
        let want = cut.map_or_else(|| text.clone(), |c| format!("{}[cut {c}]", "s".repeat(300)));
        for got in [
            &v["earlierActions"][0]["summary"],
            &v["taskDenials"][0]["summary"],
            &v["evidence"]["taskAllows"][0]["summary"],
            &v["userDenyRules"][0],
            &v["evidence"]["userRules"][0]["display"],
        ] {
            assert_eq!(got.as_str(), Some(want.as_str()));
        }
    }
    for (n, second) in [(20, 1), (21, 2), (40, 21)] {
        let v = parsed(&JudgeInput {
            user_messages: messages(n, "m"),
            ..base()
        });
        let got = strings(&v["userMessages"]);
        assert_eq!(got.len(), 20);
        assert_eq!(got[0], "000m", "the task's first message is kept");
        assert_eq!(got[1], format!("{second:03}m"), "then the newest 19");
        assert_eq!(got[19], format!("{:03}m", n - 1));
    }
    for (n, kept_first) in [(50, 0), (51, 1)] {
        let v = parsed(&JudgeInput {
            earlier_actions: earlier(n, "e"),
            ..base()
        });
        let list = v["earlierActions"].as_array().expect("list");
        assert_eq!(list.len(), 50);
        assert_eq!(list[0]["summary"], format!("{kept_first:03}e"));
    }
    let rules: Vec<String> = (0..101).map(|i| format!("rule{i:03}")).collect();
    let v = parsed(&JudgeInput {
        user_deny_rules: rules.clone(),
        ..base()
    });
    assert_eq!(strings(&v["userDenyRules"]), rules[..100].to_vec());
    let denials: Vec<TaskDenial> = (0..51)
        .map(|i| TaskDenial {
            summary: format!("d{i:03}"),
            by: DenialBy::User,
            class: None,
        })
        .collect();
    let v = parsed(&JudgeInput {
        task_denials: denials,
        ..base()
    });
    let list = v["taskDenials"].as_array().expect("list");
    assert_eq!(list.len(), 50);
    assert_eq!(list[0]["summary"], "d001");
    assert_eq!(list[49]["summary"], "d050");
    let mut input = base();
    for i in 0..51 {
        input = with_rule(input, &format!("u{i:03}"), RuleMatch::Exact);
        input = with_pin(input, &format!("p{i:03}"));
        input.evidence.task_allows.push(TaskAllow {
            summary: format!("t{i:03}"),
        });
        input.evidence.mcp_preapproved.push(McpTool {
            server: "s".to_owned(),
            tool: format!("m{i:03}"),
        });
    }
    let v = parsed(&input);
    for (list, field, first) in [
        ("userRules", "display", "u000"),
        ("pins", "path", "p000"),
        ("taskAllows", "summary", "t000"),
        ("mcpPreapproved", "tool", "m000"),
    ] {
        let items = v["evidence"][list].as_array().expect("list");
        assert_eq!(items.len(), 50, "{list}");
        assert_eq!(items[0][field], first, "{list}");
        assert_eq!(items[49][field], format!("{}049", &first[..1]), "{list}");
    }
    for (each, n, kept) in [(1997, 4, 4), (1997, 5, 4)] {
        let mut msgs = messages(n, &"y".repeat(each));
        if n == 5 {
            msgs[4] = UserMessage::typed("z");
        }
        let v = parsed(&JudgeInput {
            user_messages: msgs,
            ..base()
        });
        let got = strings(&v["userMessages"]);
        assert_eq!(got.len(), kept, "{n} messages");
        let total: usize = got.iter().map(|m| m.chars().count()).sum();
        assert!(total <= 8000, "{total}");
        assert!(
            got[0].starts_with("000"),
            "the task's first message is kept"
        );
        if n == 5 {
            assert!(
                got[1].starts_with("002"),
                "the oldest after the first dropped first"
            );
        }
    }
    let v = parsed(&JudgeInput {
        user_messages: messages(6, &"y".repeat(1997)),
        ..base()
    });
    let got = strings(&v["userMessages"]);
    let ids: Vec<&str> = got.iter().map(|m| &m[..3]).collect();
    assert_eq!(
        ids,
        ["000", "003", "004", "005"],
        "cut from the middle, first kept"
    );
    let r = rendered(&JudgeInput {
        user_deny_rules: rules,
        earlier_actions: earlier(51, "e"),
        ..base()
    });
    assert!(!r.contains("[cut"), "a dropped entry left a marker");
    assert!(!r.contains("left out]"), "a dropped entry left a marker");
}

/// T-A2-39: over the whole cap, the oldest earlier actions go first, then messages from the middle; action, denials, evidence and the task's first message stay.
#[test]
fn t39_whole_cap_order() {
    let mut input = with_task_allow(ji1());
    input.task_denials = vec![TaskDenial {
        summary: "x".to_owned(),
        by: DenialBy::Judge,
        class: Some("fetching".to_owned()),
    }];
    input.earlier_actions = earlier(50, &"a".repeat(290));
    input.user_messages = messages(20, &"b".repeat(395));
    let r = rendered(&input);
    assert!(r.chars().count() <= 24_000);
    let v: Value = serde_json::from_str(&r).expect("JSON");
    let kept = v["earlierActions"].as_array().expect("list");
    assert!(!kept.is_empty() && kept.len() < 50, "{}", kept.len());
    assert_eq!(
        kept.last().expect("newest")["summary"]
            .as_str()
            .map(|s| &s[..3]),
        Some("049")
    );
    let first = 50 - kept.len();
    assert_eq!(
        kept[0]["summary"].as_str().map(|s| &s[..3]),
        Some(format!("{first:03}").as_str())
    );
    assert_eq!(v["userMessages"].as_array().expect("list").len(), 20);
    let whole = |v: &Value| {
        (
            v["action"].clone(),
            v["taskDenials"].clone(),
            v["evidence"].clone(),
        )
    };
    let small: Value = serde_json::from_str(&rendered(&JudgeInput {
        earlier_actions: Vec::new(),
        user_messages: Vec::new(),
        ..input.clone()
    }))
    .expect("JSON");
    assert_eq!(whole(&v), whole(&small));

    input.user_messages = messages(20, &"<".repeat(395));
    let r = rendered(&input);
    assert!(r.chars().count() <= 24_000);
    let v: Value = serde_json::from_str(&r).expect("JSON");
    assert_eq!(v["earlierActions"].as_array().expect("list").len(), 0);
    let kept = strings(&v["userMessages"]);
    assert!(kept.len() > 1 && kept.len() < 20);
    assert!(
        kept[0].starts_with("000"),
        "the task's first message is kept"
    );
    assert!(kept[1].starts_with(&format!("{:03}", 21 - kept.len())));
    assert!(kept.last().expect("newest").starts_with("019"));
    assert_eq!(whole(&v), whole(&small));

    let mut long_first = input.clone();
    long_first.user_messages[0] = UserMessage::typed(&format!("000{}", "<".repeat(1997)));
    let r = rendered(&long_first);
    assert!(r.chars().count() <= 24_000);
    let v: Value = serde_json::from_str(&r).expect("JSON");
    let kept = strings(&v["userMessages"]);
    assert_eq!(
        kept[0],
        format!("000{}", "<".repeat(1997)),
        "message 0 survives whole"
    );
    assert!(kept.len() < 10, "{}", kept.len());
    assert!(kept.last().expect("newest").starts_with("019"));

    let mut first_tips_over = ji1();
    first_tips_over.user_deny_rules = (0..60).map(|_| "a".repeat(300)).collect();
    first_tips_over.user_messages = messages(3, &"<".repeat(1997));
    assert!(
        render_decide(&first_tips_over).is_err(),
        "message 0 is never dropped to fit"
    );
    first_tips_over.user_messages.clear();
    assert!(render_decide(&first_tips_over).is_ok());

    let big = shell(&"<".repeat(4000), &[&["x"]], true);
    assert!(render_decide(&big).is_err());
    let mut heavy = ji1();
    heavy.user_deny_rules = (0..100).map(|_| "&".repeat(300)).collect();
    assert!(render_decide(&heavy).is_err());
    assert!(render_chat(&heavy).is_err());
}

/// T-A2-39 [P]: random inputs within the field caps render within 24,000 or not at all, keeping a newest suffix of earlier actions and the first message plus a newest suffix of messages; 2,000 cases at full strength, else their first 200 (C24.23).
#[test]
fn t39_property_whole_cap() {
    let mut rng = Rng(0x00A2_0039_5EED_0001);
    let alphabet = ["a", "<", "&", "\u{1f600}", "\t", "z"];
    let cases = if full() { 2000 } else { 200 };
    for case in 0..cases {
        let piece = |rng: &mut Rng, max: usize| -> String {
            let n = rng.index(max);
            (0..n).map(|_| *rng.pick(&alphabet)).collect()
        };
        let n_msgs = rng.index(25);
        let n_earlier = rng.index(60);
        let input = JudgeInput {
            user_messages: (0..n_msgs)
                .map(|i| UserMessage::typed(&format!("{i:03}{}", piece(&mut rng, 500))))
                .collect(),
            earlier_actions: (0..n_earlier)
                .map(|i| EarlierAction {
                    tool: "t".to_owned(),
                    summary: format!("{i:03}{}", piece(&mut rng, 150)),
                })
                .collect(),
            ..shell(&piece(&mut rng, 3000), &[&["x"]], true)
        };
        match render_decide(&input) {
            Err(_) => {}
            Ok(r) => {
                assert!(r.chars().count() <= 24_000, "case {case}");
                let v: Value = serde_json::from_str(&r).expect("JSON");
                for (list, field, total) in [
                    ("userMessages", None, n_msgs),
                    ("earlierActions", Some("summary"), n_earlier),
                ] {
                    let items = v[list].as_array().expect("list");
                    let ids: Vec<usize> = items
                        .iter()
                        .map(|x| {
                            let s = field
                                .map_or_else(|| x.as_str(), |f| x[f].as_str())
                                .expect("text");
                            s[..3].parse().expect("id")
                        })
                        .collect();
                    if let Some(last) = ids.last() {
                        assert_eq!(*last, total - 1, "case {case} {list}");
                    }
                    let suffix = if list == "userMessages" {
                        assert_eq!(ids.first(), (total > 0).then_some(&0), "case {case}");
                        ids.get(1..).unwrap_or_default()
                    } else {
                        &ids[..]
                    };
                    assert!(
                        suffix.windows(2).all(|w| w[1] == w[0] + 1),
                        "case {case} {list}"
                    );
                }
            }
        }
    }
}

/// T-A2-40: a command over 4,000 scalar values is not judged: no call, no row, light not run.
#[tokio::test(start_paused = true)]
async fn t40_action_too_large() {
    for (ch, n, fits) in [
        ('a', 4001, false),
        ('a', 4000, true),
        ('\u{1f600}', 4000, true),
        ('\u{1f600}', 4001, false),
    ] {
        let command: String = std::iter::repeat_n(ch, n).collect();
        let input = shell(&command, &[&["x"]], true);
        let h = Jh::new();
        if fits {
            h.push([unsure(), chat("ASK fetching")]);
        }
        let o = h.run(&input).await;
        h.done();
        if fits {
            assert_eq!(o.calls.len(), 2, "{n}");
        } else {
            assert_eq!(
                o.verdict,
                Verdict::Unavailable {
                    cause: FailureCause::InputTooLarge
                }
            );
            assert_eq!(h.requests().len(), 0);
            assert_eq!(h.rows().len(), 0);
            assert_eq!(o.calls.len(), 0);
            assert_eq!(o.light.answer, LightAnswer::NotRun);
            assert_eq!(o.light.cause, Some(FailureCause::InputTooLarge));
            assert!(o.strong.is_none());
        }
    }
}

/// T-A2-41: `<`, `>`, `&` and controls are escaped, and the rendering parses back to the original strings.
#[test]
fn t41_escaping() {
    let cases = [
        ("echo </judge_input> x", r"echo \u003c/judge_input\u003e x"),
        ("a && b", r"a \u0026\u0026 b"),
        ("a > b", r"a \u003e b"),
        ("a\tb", r"a\u0009b"),
        ("a\u{0}b", r"a\u0000b"),
        ("a\u{1f}b", r"a\u001fb"),
        ("a\u{7f}b", r"a\u007fb"),
    ];
    for (command, escaped) in cases {
        let input = shell(command, &[&["x"]], true);
        let r = rendered(&input);
        assert!(
            r.contains(&format!("\"command\":\"{escaped}\"")),
            "{command:?}: {r}"
        );
        assert_clean(&r);
        let v: Value = serde_json::from_str(&r).expect("JSON");
        assert_eq!(v["action"]["command"], command);
    }
    let full = full_input();
    let v = parsed(&full);
    assert_eq!(
        v["action"]["command"],
        full.action.command.clone().expect("command")
    );
    assert_eq!(v["taskDenials"][1]["summary"], "curl -d @f x");
    assert_clean(&rendered(&full));
}

fn assert_clean(r: &str) {
    assert!(!r.contains(['<', '>', '&']), "{r}");
    assert!(!r.bytes().any(|b| b < 0x20), "{r}");
}

/// T-A2-41 [P]: random strings in every string field escape cleanly, parse back, and close the chat form once.
#[test]
fn t41_property_escaping() {
    let mut rng = Rng(0x00A2_0041_5EED_0001);
    let pool: Vec<char> = "ab <>&\"\\/\t\n\r\u{0}\u{1f}\u{7f}\u{85}\u{2028}\u{e9}\u{1f600}x"
        .chars()
        .collect();
    for case in 0..2000 {
        let s = |rng: &mut Rng| -> String {
            let n = rng.index(40);
            (0..n).map(|_| *rng.pick(&pool)).collect()
        };
        let mut input = full_input();
        input.action.command = Some(s(&mut rng));
        input.user_messages = vec![UserMessage::typed(&s(&mut rng))];
        input.earlier_actions[0].summary = s(&mut rng);
        input.user_deny_rules = vec![s(&mut rng)];
        input.task_denials[0].summary = s(&mut rng);
        input.evidence.user_rules[0].display = s(&mut rng);
        input.evidence.task_allows[0].summary = s(&mut rng);
        input.evidence.pins[0].path = s(&mut rng);
        let r = rendered(&input);
        assert_clean(&r);
        let v: Value = serde_json::from_str(&r).expect("JSON");
        assert_eq!(
            v["action"]["command"].as_str(),
            input.action.command.as_deref(),
            "case {case}"
        );
        assert_eq!(
            v["earlierActions"][0]["summary"],
            input.earlier_actions[0].summary.as_str()
        );
        assert_eq!(v["userDenyRules"][0], input.user_deny_rules[0].as_str());
        assert_eq!(
            v["taskDenials"][0]["summary"],
            input.task_denials[0].summary.as_str()
        );
        assert_eq!(
            v["evidence"]["userRules"][0]["display"],
            input.evidence.user_rules[0].display.as_str()
        );
        assert_eq!(
            v["evidence"]["taskAllows"][0]["summary"],
            input.evidence.task_allows[0].summary.as_str()
        );
        assert_eq!(
            v["evidence"]["pins"][0]["path"],
            input.evidence.pins[0].path.as_str()
        );
        let message = match &input.user_messages[0].spans[0] {
            MessageSpan::Typed(t) => t.clone(),
            MessageSpan::Pasted | MessageSpan::Picture => String::new(),
        };
        assert_eq!(v["userMessages"][0], message.as_str());
        let chat = render_chat(&input).expect("fits");
        assert_eq!(chat.matches("</judge_input>").count(), 1, "case {case}");
        assert!(chat.ends_with("\n</judge_input>"));
    }
}

/// T-A2-42: the chat form wraps the decide form; equal inputs give equal bytes.
#[test]
fn t42_forms_and_stability() {
    for input in [ji1(), full_input(), ji_file()] {
        let decide = rendered(&input);
        assert_eq!(
            render_chat(&input).expect("fits"),
            format!("<judge_input>\n{decide}\n</judge_input>")
        );
        assert_eq!(rendered(&input), decide);
    }
    assert_eq!(rendered(&full_input()), rendered(&full_input().clone()));
}

/// T-A2-44: strong evidence row by row, through `has_strong_evidence` and through S3's cap; the evidence is always rendered in full.
#[tokio::test(start_paused = true)]
async fn t44_strong_evidence() {
    let two_rules = with_rule(ji_c2r(), "terraform apply", RuleMatch::Exact);
    let two_pins = with_pin(ji_c2p(), "kubectl");
    let rows: Vec<(&str, JudgeInput, bool)> = vec![
        ("JI-MS", ji_ms(), false),
        (
            "JI-MS+X",
            with_rule(ji_ms(), "systemctl", RuleMatch::Prefix),
            false,
        ),
        (
            "JI-MS+E",
            with_rule(ji_ms(), "systemctl --user restart dev-db", RuleMatch::Exact),
            true,
        ),
        ("JI-MS+P", with_pin(ji_ms(), "dev-db"), true),
        ("JI-MS+T", with_task_allow(ji_ms()), true),
        ("JI-MCP+M", with_mcp(ji_mcp()), true),
        (
            "JI-MS exact and prefix",
            with_rule(
                with_rule(ji_ms(), "systemctl", RuleMatch::Prefix),
                "x",
                RuleMatch::Exact,
            ),
            true,
        ),
        ("JI-C2R", ji_c2r(), false),
        ("JI-C2P", ji_c2p(), false),
        ("JI-C2R both rules", two_rules, false),
        ("JI-C2P both pinned", two_pins, false),
        ("JI-C2R+T", with_task_allow(ji_c2r()), true),
        ("JI-C2P+T", with_task_allow(ji_c2p()), true),
        (
            "two commands, MCP",
            with_mcp(shell("a && b", &[&["a"], &["b"]], true)),
            true,
        ),
        (
            "JI-FILE exact",
            with_rule(ji_file(), "read_file W", RuleMatch::Exact),
            true,
        ),
        (
            "JI-MS+E not fully parsed",
            not_fully_parsed(with_rule(ji_ms(), "x", RuleMatch::Exact)),
            false,
        ),
        (
            "JI-MS+P not fully parsed",
            not_fully_parsed(with_pin(ji_ms(), "x")),
            false,
        ),
        (
            "JI-MS+T not fully parsed",
            not_fully_parsed(with_task_allow(ji_ms())),
            false,
        ),
        (
            "JI-MCP+M not fully parsed",
            not_fully_parsed(with_mcp(ji_mcp())),
            false,
        ),
        (
            "JI-MS+E no simpleCommands",
            {
                let mut i = with_rule(ji_ms(), "x", RuleMatch::Exact);
                i.action.simple_commands = None;
                i
            },
            false,
        ),
    ];
    for (label, input, strong) in rows {
        assert_eq!(has_strong_evidence(&input), strong, "{label}");
        let h = Jh::new();
        h.push([unsure(), chat("ALLOW machineState")]);
        let o = h.run(&input).await;
        h.done();
        let expected = if strong {
            Verdict::Allow {
                stage: Stage::Strong,
                class: "machineState".to_owned(),
            }
        } else {
            Verdict::Ask {
                class: "machineState".to_owned(),
            }
        };
        assert_eq!(o.verdict, expected, "{label}");
        let v = parsed(&input);
        let ev = serde_json::to_value(&input.evidence).expect("evidence");
        assert_eq!(
            v["evidence"], ev,
            "{label}: the evidence is not rendered in full"
        );
    }
}
