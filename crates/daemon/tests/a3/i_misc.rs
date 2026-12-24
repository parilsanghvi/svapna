//! Descriptions, logs, rebuilt state, rules and must-nots: T-A3-73, 74, 75, 78, 82, 85, 86, 87.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::FailureCause;

use crate::h::*;

fn finish_task() -> Reply {
    one("finish_task", &json!({ "summary": "done" }))
}

async fn end_task(a: &A, c: &mut Client, chat: &str) {
    a.tt.push_all(vec![finish_task()]);
    let _ = run(a, c, chat, never).await;
}

fn declarations(body: &Value) -> Vec<Value> {
    body["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| {
            t["functionDeclarations"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

/// The action tools with arguments that prompt in Ask, given the outside folder.
fn prompting_calls(o: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("read_file", json!({ "path": format!("{o}\\a.txt") })),
        ("list", json!({ "path": o })),
        ("search", json!({ "pattern": "other", "path": o })),
        (
            "edit_file",
            json!({ "path": "README.md", "oldString": "Readme", "newString": "Read" }),
        ),
        ("write_file", json!({ "path": "src/n.rs", "content": "x" })),
        ("run_shell", json!({ "command": "python -c 1" })),
    ]
}

/// T-A3-73 [D]: every action tool has an optional `description`; the schemas are the same in every mode; 200 scalar values pass and 201 is a layer-1 error; the text reaches the prompt and the log.
#[tokio::test]
async fn t73_description_on_every_tool() {
    let w = World::new("t73");
    let a = A::start(&w, "t73", &Opts::default());
    let mut c = a.ready().await;
    let mut tools = Vec::new();
    for mode in ["ask", "acceptEdits", "auto"] {
        let ch = chat_in(&a, &mut c, &w, mode).await;
        let before = a.tt.model_requests().len();
        a.tt.push(say("hi"));
        let _ = run(&a, &mut c, &ch.id, never).await;
        let req = &a.tt.model_requests()[before];
        tools.push(serde_json::to_string(&req.body["tools"]).expect("tools"));
        if mode == "ask" {
            let decl = declarations(&req.body);
            for name in [
                "read_file",
                "list",
                "search",
                "edit_file",
                "write_file",
                "run_shell",
            ] {
                let d = decl
                    .iter()
                    .find(|d| d["name"] == name)
                    .unwrap_or_else(|| panic!("{name}"));
                let params = &d["parametersJsonSchema"];
                assert_eq!(
                    params["properties"]["description"]["type"]
                        .as_str()
                        .map(str::to_lowercase)
                        .as_deref(),
                    Some("string"),
                    "{name}: {d}"
                );
                let required: Vec<&str> = params["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                assert!(!required.contains(&"description"), "{name}");
            }
        }
    }
    assert!(
        tools.iter().all(|t| *t == tools[0]),
        "byte-identical in every mode"
    );
    let ck = chat_in(&a, &mut c, &w, "ask").await;
    let o = w.other.display().to_string();
    let at_limit: String = "\u{1F600}".repeat(200);
    let over: String = "\u{1F600}".repeat(201);
    for (name, args) in prompting_calls(&o) {
        let mut ok = args.clone();
        ok["description"] = json!(at_limit);
        script(&a, vec![one(name, &ok)]);
        let p = to_prompt(&a, &mut c, &ck.id).await;
        assert_eq!(p["description"], json!(at_limit), "{name}");
        answered(&mut c, &ck.id, &p, "deny").await;
        let _ = finish(&a, &mut c, &ck.id).await;
        let mut bad = args.clone();
        bad["description"] = json!(over);
        script(&a, vec![one(name, &bad)]);
        let ev = run(&a, &mut c, &ck.id, always("allowOnce")).await;
        assert!(
            events_of(&ev, "permissionAsked").is_empty(),
            "{name}: 201 never prompts"
        );
        assert_eq!(results(&a, &ck.id).pop().expect("r").0, "error", "{name}");
    }
    let log = serde_json::to_string(&a.log(&ck.id)).expect("log");
    assert!(
        log.matches(&at_limit).count() >= 6,
        "each tool's description in the log"
    );
    a.fj.done();
}

/// T-A3-74 [D]: a file tool's description reaches the prompt and the log, never FJ.
#[tokio::test]
async fn t74_description_never_reaches_the_judge() {
    let w = World::new("t74");
    let a = A::start(&w, "t74", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let glob = format!("{}/**", w.other.display().to_string().replace('\\', "/"));
    rules(
        &a,
        &mut c,
        &ca.project,
        &path_rule(1, "read", "allow", &glob),
    )
    .await;
    a.fj.out(ask("machineState"));
    script(
        &a,
        vec![one(
            "read_file",
            &json!({ "path": w.other.join("a.txt").display().to_string(), "description": "DESC-CANARY" }),
        )],
    );
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["description"], "DESC-CANARY");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let input = serde_json::to_string(&a.fj.last()).expect("input");
    assert!(!input.contains("DESC-CANARY"));
    assert!(
        !svapna_judge::render_decide(&a.fj.last())
            .expect("r")
            .contains("DESC-CANARY")
    );
    assert!(
        serde_json::to_string(&a.log(&ca.id))
            .expect("log")
            .contains("DESC-CANARY")
    );
    a.fj.done();
}

/// T-A3-75 [D]: the system instruction is byte-identical in Ask, Accept edits and Auto chats.
#[tokio::test]
async fn t75_system_prompt_same_in_every_mode() {
    let w = World::new("t75d");
    let a = A::start(&w, "t75d", &Opts::default());
    let mut c = a.ready().await;
    let mut seen = Vec::new();
    for mode in ["ask", "acceptEdits", "auto"] {
        let ch = chat_in(&a, &mut c, &w, mode).await;
        let before = a.tt.model_requests().len();
        a.tt.push(say("hi"));
        let _ = run(&a, &mut c, &ch.id, never).await;
        seen.push(a.tt.model_requests()[before].body["systemInstruction"].clone());
    }
    assert!(seen[0].is_object(), "{}", seen[0]);
    assert!(seen.iter().all(|s| *s == seen[0]));
}

fn auto_of(r: &Value) -> &Value {
    &r["auto"]
}

/// T-A3-78 [D]: the `permission` record's `auto` part for each step, with `actionKey`, `capped` and `evidence`; `decision` is allow, ask or deny; no `auto` in Ask without a task-check stop.
#[tokio::test]
async fn t78_permission_log_record() {
    let w = World::new("t78");
    let a = A::start(&w, "t78", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let text = format!(
        "{}{}",
        shell_rule(1, "deny", &["echo", "denied-78"], false),
        shell_rule(2, "allow", &["echo", "exact-78"], true)
    );
    rules(&a, &mut c, &ca.project, &text).await;
    a.fj.out(allow_l());
    a.fj.out(ask("machineState"));
    a.fj.out(block("otherProcesses"));
    a.fj.out(unav(FailureCause::Timeout));
    a.fj.out(unav(FailureCause::Blocked));
    a.fj.out(allow_s("publishing"));
    script(
        &a,
        vec![
            rs("echo denied-78"),
            one("write_file", &json!({ "path": "src/n.rs", "content": "x" })),
            rs("python -c 1"),
            rs("echo exact-78"),
            rs("echo ask-78"),
            rs("echo block-78"),
            rs("echo block-78"),
            rs("echo outage-78"),
            rs("echo failed-78"),
            rs("echo capped-78"),
        ],
    );
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    let v = verdicts(&a, &ca.id);
    assert_eq!(v.len(), 10, "{v:#?}");
    for r in &v {
        assert!(
            ["allow", "ask", "deny"].contains(&r["decision"].as_str().unwrap_or_default()),
            "{r}"
        );
        let au = auto_of(r);
        assert!(
            au["actionKey"].as_str().is_some_and(|k| k.len() == 64),
            "{r}"
        );
        assert_eq!(
            au["capped"],
            r["callId"] == v[9]["callId"],
            "capped only on the capped row: {r}"
        );
    }
    let step = |i: usize| auto_of(&v[i])["step"].clone();
    assert_eq!(
        (step(0), v[0]["decision"].clone()),
        (json!("code"), json!("deny")),
        "engine deny"
    );
    assert_eq!(
        (step(1), v[1]["decision"].clone()),
        (json!("code"), json!("allow")),
        "in-clone allow"
    );
    assert_eq!(
        (step(2), v[2]["decision"].clone()),
        (json!("code"), json!("ask")),
        "structural"
    );
    assert_eq!(step(3), "judge");
    assert_eq!(
        auto_of(&v[3])["evidence"],
        json!([rid(2)]),
        "the exact rule as evidence"
    );
    assert_eq!(
        (
            auto_of(&v[4])["judge"].clone(),
            auto_of(&v[4])["class"]["id"].clone(),
            auto_of(&v[4])["stage"].clone()
        ),
        (json!("ask"), json!("machineState"), json!("strong"))
    );
    assert_eq!(
        (step(5), auto_of(&v[5])["judge"].clone()),
        (json!("judge"), json!("block"))
    );
    assert_eq!(step(6), "sticky", "the repeat block");
    assert_eq!(auto_of(&v[5])["actionKey"], auto_of(&v[6])["actionKey"]);
    assert_eq!(
        (
            step(7),
            auto_of(&v[7])["judge"].clone(),
            auto_of(&v[7])["cause"].clone()
        ),
        (json!("fallback"), json!("unavailable"), json!("timeout"))
    );
    assert_eq!(
        (
            step(8),
            auto_of(&v[8])["judge"].clone(),
            auto_of(&v[8])["cause"].clone()
        ),
        (json!("judge"), json!("unavailable"), json!("blocked"))
    );
    end_task(&a, &mut c, &ca.id).await;
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    let n = verdicts(&a, &ca.id).len();
    script(&a, vec![rs("echo plain-78"), rs("echo plain-78")]);
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    let v = verdicts(&a, &ca.id);
    assert!(
        v[n].get("auto").is_none(),
        "Ask with no task-check stop: {}",
        v[n]
    );
    assert_eq!(
        auto_of(&v[n + 1])["step"],
        "sticky",
        "deniedInTask in Ask: {}",
        v[n + 1]
    );
    drop(c);
    let a = a
        .restart(
            &w,
            &Opts {
                elevated: Some(true),
                ..Opts::default()
            },
        )
        .await;
    let mut c = a.ready().await;
    assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
    script(&a, vec![rs("echo degraded-78")]);
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(
        auto_of(&verdicts(&a, &ca.id).pop().expect("v"))["step"],
        "degraded"
    );
    a.fj.done();
}

/// T-A3-82 [D], [P]: the live task book equals the one rebuilt from the records after a restart, and behaviour matches.
#[tokio::test]
async fn t82_rebuilt_state_equals_live() {
    let w = World::new("t82");
    let a = A::start(&w, "t82", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    for (i, f) in ["p1.sh", "p2.sh"].iter().enumerate() {
        std::fs::write(ca.clone.join(f), format!("echo pin-{i}\n")).expect("w");
    }
    a.fj.out(ask("machineState"));
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("sendingDataOut"));
    a.fj.out(ask("publishing"));
    a.fj.out(ask("publishing"));
    script(
        &a,
        vec![
            rs("./p1.sh"),
            rs("./p2.sh"),
            rs("echo task-82"),
            rs("echo b1"),
            rs("echo b2"),
            rs("echo b2"),
            rs("echo d1"),
            rs("echo d2"),
            rs("echo d2"),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, |p| {
        let s = p["summary"].as_str().unwrap_or_default();
        Some(match (p["stop"]["kind"].as_str().unwrap_or_default(), s) {
            ("judge", "echo task-82") => "allowForTask",
            ("blockedInTask" | "deniedInTask" | "structural", _) => "allowOnce",
            _ => "deny",
        })
    })
    .await;
    assert!(!events_of(&ev, "permissionAsked").is_empty());
    let live = a.live_book().expect("live book");
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    a.tt.push(say("hi"));
    let _ = run(&a, &mut c, &ca.id, never).await;
    let rebuilt = a.live_book().expect("rebuilt book");
    let (l, r) = (&live.current, &rebuilt.current);
    assert_eq!(
        format!("{:?}", &r.messages[..l.messages.len()]),
        format!("{:?}", l.messages),
        "the old messages, then the new one"
    );
    assert_eq!(r.messages.len(), l.messages.len() + 1);
    for (name, lv, rv) in [
        (
            "earlier",
            format!("{:?}", l.earlier),
            format!("{:?}", r.earlier),
        ),
        (
            "denied",
            format!("{:?}", l.denied),
            format!("{:?}", r.denied),
        ),
        (
            "sticky",
            format!("{:?}", l.sticky),
            format!("{:?}", r.sticky),
        ),
        (
            "allows",
            format!("{:?}", l.allows),
            format!("{:?}", r.allows),
        ),
        (
            "denials",
            format!("{:?}", l.denials),
            format!("{:?}", r.denials),
        ),
        (
            "blocks",
            format!("{:?}", l.blocks),
            format!("{:?}", r.blocks),
        ),
        (
            "pins",
            format!("{:?}", live.pins),
            format!("{:?}", rebuilt.pins),
        ),
    ] {
        assert_eq!(rv, lv, "{name}");
    }
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo b1"), rs("echo d1"), rs("echo b3")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let kinds: Vec<Value> = events_of(&ev, "permissionAsked")
        .iter()
        .map(|p| p["stop"]["kind"].clone())
        .collect();
    assert_eq!(
        kinds,
        [json!("deniedInTask"), json!("thirdBlock")],
        "the blocked key repeats, the denied key asks, the next block is the third"
    );
    let rs_ = results(&a, &ca.id);
    assert!(
        rs_[rs_.len() - 3]
            .1
            .starts_with("Auto mode already blocked"),
        "{rs_:?}"
    );
    a.fj.done();
}

fn judge_rule_text() -> String {
    format!(
        "{}{}",
        shell_rule(1, "judge", &["npm", "test"], false),
        shell_rule(2, "allow", &["echo", "npm-test"], false)
    )
}

/// T-A3-85 [DS], [D]: a rule with verdict `judge` makes the rules unreadable: the allow rule beside it doesn't apply, no `alwaysAllow` is offered, and no rule id is ever evidence.
#[tokio::test]
async fn t85_judge_verdict_rule() {
    let w = World::new("t85");
    let a = A::start(&w, "t85", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    rules_outside(&a, &ca.project, &judge_rule_text());
    script(&a, vec![rs("echo npm-test"), rs("npm test")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(
        asked.len(),
        2,
        "the allow rule beside it doesn't apply: {asked:?}"
    );
    for p in &asked {
        assert!(
            !p["offers"]
                .as_array()
                .expect("o")
                .contains(&json!("alwaysAllow")),
            "{p}"
        );
    }
    assert_eq!(a.fj.calls(), 0, "F1: judged in Ask, no judge call");
    for input in a.fj.inputs.lock().expect("i").iter() {
        assert!(input.evidence.user_rules.is_empty());
    }
    let log = serde_json::to_string(&a.log(&ca.id)).expect("log");
    assert!(
        !log.contains(&rid(1)) && !log.contains(&rid(2)),
        "no rule id in any record"
    );
    a.fj.done();
}

/// T-A3-85 [D]: while the rules are unreadable every action asks, reads too.
#[tokio::test]
async fn t85_reads_ask_while_unreadable() {
    let w = World::new("t85r");
    let a = A::start(&w, "t85r", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    rules_outside(&a, &ca.project, &judge_rule_text());
    script(&a, vec![one("read_file", &json!({ "path": "README.md" }))]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(events_of(&ev, "permissionAsked").len(), 1);
    assert_eq!(a.fj.calls(), 0);
}

/// T-A3-86 [D]: a store warning and A2 R3's warning reach a new connection together, each once.
#[tokio::test]
async fn t86_config_warnings_together() {
    let w = World::new("t86");
    let a = A::start(
        &w,
        "t86",
        &Opts {
            real_judge: true,
            config: Some(
                "[models]\njudgeLight = \"not a model!\"\njudgeStrong = \"gemini-decision-1\"\n"
                    .to_owned(),
            ),
            ..Opts::default()
        },
    );
    let mut c = a.ready().await;
    let mut keys = Vec::new();
    for _ in 0..20 {
        if let Some(n) = c.next_note(Duration::from_millis(100)).await
            && n["method"] == "daemon.configWarning"
        {
            keys.extend(n["params"]["keys"].as_array().cloned().unwrap_or_default());
        }
    }
    let count = |k: &str| keys.iter().filter(|x| x.as_str() == Some(k)).count();
    assert_eq!(
        (count("models.judgeLight"), count("models.judgeStrong")),
        (1, 1),
        "{keys:?}"
    );
}

/// T-A3-86 [D]: with the judge roles unset, a set `models.wake` drives only the agent; the judge's calls use their own defaults, and a light allow needs no strong call.
#[tokio::test]
async fn t86_judge_defaults_do_not_follow_wake() {
    let w = World::new("t86w");
    for wake in ["gemini-x-test", "gemini-4-hydrogen"] {
        let a = A::start(
            &w,
            "t86w",
            &Opts {
                real_judge: true,
                config: Some(format!("[models]\nwake = \"{wake}\"\n")),
                ..Opts::default()
            },
        );
        a.tt.route(|body| {
            if let Some(questions) = body["questions"].as_object() {
                let sure = body["input"].as_str()?.contains("judge-sure");
                let answers: serde_json::Map<String, Value> = questions
                    .keys()
                    .map(|id| {
                        let noul = match (id == "ordinaryInClone", sure) {
                            (true, true) => 1.0,
                            (true, false) => 0.5,
                            (false, _) => 0.0,
                        };
                        (
                            id.clone(),
                            json!({ "type": "noul", "noul": noul, "confidence": 1 }),
                        )
                    })
                    .collect();
                return Some(Reply::error(200, &json!({ "answers": answers })));
            }
            let asked = body["contents"][0]["parts"][0]["text"].as_str()?;
            asked
                .starts_with("<judge_input>")
                .then(|| say("ALLOW ordinaryDevelopment"))
        });
        let mut c = a.ready().await;
        let ca = chat_in(&a, &mut c, &w, "auto").await;
        script(&a, vec![rs("echo judge-me"), rs("echo judge-sure")]);
        let ev = run(&a, &mut c, &ca.id, never).await;
        assert!(events_of(&ev, "permissionAsked").is_empty(), "{wake}");
        let sent = a.tt.requests();
        let decides: Vec<_> = sent
            .iter()
            .filter(|r| r.path == "/v1beta/decisions")
            .collect();
        assert_eq!(decides.len(), 2, "{wake}");
        for d in &decides {
            assert_eq!(d.body["model"], "gemini-decision-2", "{wake}");
        }
        let stages: Vec<Value> = events_of(&ev, "autoVerdict")
            .iter()
            .map(|v| v["stage"].clone())
            .collect();
        assert_eq!(stages, ["strong", "light"], "{wake}");
        let chat_paths: Vec<&str> = sent
            .iter()
            .filter(|r| r.is_model_call())
            .map(|r| r.path.as_str())
            .collect();
        let agent = format!("/v1beta/models/{wake}:streamGenerateContent?alt=sse");
        let strong = "/v1beta/models/gemini-helium:streamGenerateContent?alt=sse";
        let agent = agent.as_str();
        assert_eq!(chat_paths, [agent, strong, agent, agent]);
        assert_eq!(
            sent.iter()
                .find(|r| r.path == strong)
                .expect("strong call")
                .body["generationConfig"],
            json!({ "thinkingConfig": { "thinkingLevel": "medium" } })
        );
    }
}

/// T-A3-87 [D]: an agent command writing the notice file is a hard stop in Auto.
#[tokio::test]
async fn t87_agent_writing_the_notice_asks() {
    let w = World::new("t87");
    let a = A::start(&w, "t87", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let notice = posix(&a.home().join("auto").join(format!("{}.json", ca.project)));
    script(&a, vec![rs(&format!("echo x > {notice}"))]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["stop"]["kind"], "structural", "{p}");
    assert_eq!(p["offers"], json!(["allowOnce", "deny"]));
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    for mode in ["ask", "acceptEdits"] {
        assert_eq!(set_mode(&mut c, &ca.id, mode).await["result"], json!({}));
        script(&a, vec![rs(&format!("echo y > {notice}"))]);
        let p = to_prompt(&a, &mut c, &ca.id).await;
        answered(&mut c, &ca.id, &p, "deny").await;
        let _ = finish(&a, &mut c, &ca.id).await;
    }
    a.fj.done();
}
