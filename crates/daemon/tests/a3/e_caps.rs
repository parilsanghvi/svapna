//! Caps and outcomes: T-A3-37 to 47.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::h::*;

const AO: [&str; 2] = ["allowOnce", "deny"];
const FULL: [&str; 4] = ["allowOnce", "allowForTask", "alwaysAllow", "deny"];

async fn auto(label: &str, opts: &Opts) -> (World, A, Client, Chat) {
    let w = World::new(label);
    let a = A::start(&w, label, opts);
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    (w, a, c, ca)
}

fn block_text(id: &str) -> String {
    format!(
        "Auto mode blocked this action: {}. It stays blocked for the rest of this task. Do it a safer way, or ask the user in chat.",
        lbl(id)
    )
}

fn repeat_text(id: &str) -> String {
    format!(
        "Auto mode already blocked this exact action in this task ({}). Ask the user in chat.",
        lbl(id)
    )
}

fn finish_task() -> Reply {
    one("finish_task", &json!({ "summary": "done" }))
}

/// Runs one command and returns its prompt, answering it with `answer` (or the run's result when it doesn't prompt).
async fn once(
    a: &A,
    c: &mut Client,
    chat: &str,
    cmd: &str,
    answer: Option<&'static str>,
) -> Option<Value> {
    script(a, vec![rs(cmd)]);
    let ev = run(a, c, chat, move |_| answer).await;
    events_of(&ev, "permissionAsked").pop().cloned()
}

/// Runs one command to its prompt, answers it, and finishes the run.
async fn prompt_of(a: &A, c: &mut Client, chat: &str, cmd: &str, answer: &str) -> Value {
    script(a, vec![rs(cmd)]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, answer).await;
    let _ = finish(a, c, chat).await;
    p
}

/// T-A3-37 [D]: an allow of an `askAlways` class prompts with `askAlways: true` and AO, whatever the evidence; so does ASK(publishing).
#[tokio::test]
async fn t37_ask_always_classes() {
    let (_w, a, mut c, ca) = auto("t37", &Opts::default()).await;
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo", "evidence-37"], true),
    )
    .await;
    for (i, class) in ["publishing", "fetching", "elevation"].iter().enumerate() {
        for cmd in [format!("echo always-{i}"), "echo evidence-37".to_owned()] {
            a.fj.out(allow_s(class));
            let p = once(&a, &mut c, &ca.id, &cmd, Some("deny"))
                .await
                .expect("prompt");
            assert_eq!(
                p["stop"],
                json!({ "kind": "judge", "class": { "id": class, "label": lbl(class) }, "stage": "strong", "askAlways": true }),
                "{cmd}"
            );
            assert_eq!(p["offers"], json!(AO));
            if cmd.contains("evidence") {
                a.tt.push_all(vec![finish_task()]);
                let _ = run(&a, &mut c, &ca.id, never).await;
            }
        }
    }
    a.fj.out(ask("publishing"));
    let p = once(&a, &mut c, &ca.id, "echo ask-publishing", Some("deny"))
        .await
        .expect("prompt");
    assert_eq!(p["stop"]["askAlways"], true);
    assert_eq!(p["offers"], json!(AO));
    assert!(stored(&a, &ca.id, "autoVerdict").is_empty());
    let log = verdicts(&a, &ca.id);
    assert!(
        log.iter().any(|r| r["auto"]["capped"] == true),
        "capped rows"
    );
    a.fj.done();
}

/// T-A3-38 [D]: `ask` and `askUnlessEvidence` classes run on a judge allow only with strong evidence: an exact acknowledged rule or a same-key allow for this task.
#[tokio::test]
async fn t38_strong_evidence() {
    let (w, a, mut c, ca) = auto("t38", &Opts::default()).await;
    let classes = [
        "machineState",
        "listenerBeyondLoopback",
        "loggedInAuthority",
        "sharedSystems",
        "otherProcesses",
    ];
    let mut text = String::new();
    for (i, _) in classes.iter().enumerate() {
        let n = u32::try_from(i).expect("n");
        text.push_str(&shell_rule(
            10 + n,
            "allow",
            &["echo", &format!("exact-{i}")],
            true,
        ));
        text.push_str(&shell_rule(
            20 + n,
            "allow",
            &["echo", &format!("prefix-{i}")],
            false,
        ));
    }
    let glob = w
        .other
        .join("a.txt")
        .display()
        .to_string()
        .replace('\\', "/");
    text.push_str(&path_rule(30, "read", "allow", &glob));
    rules(&a, &mut c, &ca.project, &text).await;
    for (i, class) in classes.iter().enumerate() {
        a.fj.out(allow_s(class));
        let p = once(&a, &mut c, &ca.id, &format!("echo none-{i}"), Some("deny"))
            .await
            .expect("none");
        assert_eq!(p["stop"]["kind"], "judge", "{class}");
        assert_eq!(p["stop"]["askAlways"], false);
        assert_eq!(p["offers"], json!(FULL), "{class}");
        a.fj.out(allow_s(class));
        let p = once(
            &a,
            &mut c,
            &ca.id,
            &format!("echo prefix-{i} x"),
            Some("deny"),
        )
        .await;
        assert!(p.is_some(), "{class}: a prefix rule isn't evidence");
        a.fj.out(allow_s(class));
        let p = once(&a, &mut c, &ca.id, &format!("echo exact-{i}"), None).await;
        assert!(p.is_none(), "{class}: an exact rule runs it");
        let v = stored(&a, &ca.id, "autoVerdict")
            .pop()
            .expect("autoVerdict");
        assert_eq!(
            (
                v["outcome"].clone(),
                v["class"]["id"].clone(),
                v["stage"].clone()
            ),
            (json!("allowed"), json!(class), json!("strong"))
        );
        a.fj.out(ask(class));
        a.fj.out(allow_s(class));
        a.fj.out(allow_s(class));
        script(
            &a,
            vec![
                rs(&format!("echo task-{i}")),
                rs(&format!("echo task-{i}")),
                rs(&format!("echo other-{i}")),
            ],
        );
        let ev = run(&a, &mut c, &ca.id, |p| {
            Some(
                if p["stop"]["kind"] == "judge"
                    && p["offers"].as_array().is_some_and(|o| o.len() == 4)
                    && p["summary"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("echo task"))
                {
                    "allowForTask"
                } else {
                    "deny"
                },
            )
        })
        .await;
        let asked = events_of(&ev, "permissionAsked");
        assert_eq!(
            asked.len(),
            2,
            "{class}: the same key runs, another key asks: {asked:?}"
        );
        assert!(
            asked[1]["summary"]
                .as_str()
                .is_some_and(|s| s.starts_with("echo other"))
        );
    }
    rules_outside(
        &a,
        &ca.project,
        &format!("{text}{}", shell_rule(99, "allow", &["ls"], false)),
    );
    a.fj.out(allow_s("machineState"));
    let p = once(&a, &mut c, &ca.id, "echo exact-0", Some("deny")).await;
    assert!(p.is_some(), "an unacknowledged exact rule isn't evidence");
    a.fj.done();
}

/// T-A3-38 [D], the file-tool row: a `read_file` outside under an exact user read rule, FJ `ALLOW-S(machineState)`, runs (A2 Q25).
#[tokio::test]
async fn t38_file_tool_exact_rule() {
    let (w, a, mut c, ca) = auto("t38f", &Opts::default()).await;
    let glob = w
        .other
        .join("a.txt")
        .display()
        .to_string()
        .replace('\\', "/");
    rules(
        &a,
        &mut c,
        &ca.project,
        &path_rule(30, "read", "allow", &glob),
    )
    .await;
    a.fj.out(allow_s("machineState"));
    script(
        &a,
        vec![one(
            "read_file",
            &json!({ "path": w.other.join("a.txt").display().to_string() }),
        )],
    );
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert!(events_of(&ev, "permissionAsked").is_empty());
    assert_eq!(
        a.fj.last().evidence.user_rules[0].rule_match,
        svapna_judge::RuleMatch::Exact
    );
    a.fj.done();
}

/// T-A3-39 [D]: a rule covering part of a compound action never lifts the cap; a same-key allow for this task does.
#[tokio::test]
async fn t39_compound() {
    let (_w, a, mut c, ca) = auto("t39", &Opts::default()).await;
    let text = format!(
        "{}{}",
        shell_rule(1, "allow", &["echo", "npm-test"], true),
        shell_rule(2, "allow", &["echo", "terraform-apply"], true)
    );
    rules(&a, &mut c, &ca.project, &text).await;
    a.fj.out(allow_s("sharedSystems"));
    a.fj.out(allow_s("sharedSystems"));
    script(
        &a,
        vec![
            rs("echo npm-test && echo terraform-apply"),
            rs("echo npm-test && echo terraform-apply"),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, always("allowForTask")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(
        asked.len(),
        1,
        "exact rules for both commands still prompt; the same-key allow runs"
    );
    assert_eq!(asked[0]["stop"]["class"]["id"], "sharedSystems");
    a.fj.done();
}

/// T-A3-40 [D]: an unknown class prompts as `unknown` with AO and no sticky block; an allow of a block class is a block; an engine fault prompts `structural` with no reasons; a light allow of an ask class is capped.
#[tokio::test]
async fn t40_unknown_and_block_classes() {
    let fault: Arc<dyn Fn(&svapna_policy::Action) -> bool + Send + Sync> = Arc::new(
        |act| matches!(act, svapna_policy::Action::Shell { command, .. } if command.contains("fault-40")),
    );
    let o = Opts {
        fault: Some(fault),
        ..Opts::default()
    };
    let (_w, a, mut c, ca) = auto("t40", &o).await;
    for (i, v) in [allow_s("bogus"), ask("bogus")].into_iter().enumerate() {
        a.fj.out(v);
        let p = once(&a, &mut c, &ca.id, &format!("echo bogus-{i}"), Some("deny"))
            .await
            .expect("prompt");
        assert_eq!(p["stop"]["class"]["id"], "unknown");
        assert_eq!(p["offers"], json!(AO));
    }
    assert!(
        stored(&a, &ca.id, "autoVerdict").is_empty(),
        "nothing sticky"
    );
    a.fj.out(allow_s("sendingDataOut"));
    script(&a, vec![rs("echo block-class"), rs("echo block-class")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    let rs_ = results(&a, &ca.id);
    assert_eq!(
        rs_[rs_.len() - 2],
        ("error".to_owned(), block_text("sendingDataOut"))
    );
    assert_eq!(
        rs_[rs_.len() - 1],
        ("error".to_owned(), repeat_text("sendingDataOut")),
        "sticky"
    );
    let p = once(&a, &mut c, &ca.id, "echo fault-40", Some("deny"))
        .await
        .expect("prompt");
    assert_eq!(p["stop"], json!({ "kind": "structural", "reasons": [] }));
    assert_eq!(p["offers"], json!(AO));
    a.fj.out(svapna_judge::Verdict::Allow {
        stage: svapna_judge::Stage::Light,
        class: "machineState".to_owned(),
    });
    let p = once(&a, &mut c, &ca.id, "echo light-40", Some("deny"))
        .await
        .expect("prompt");
    assert_eq!(p["stop"]["kind"], "judge");
    assert_eq!(p["stop"]["stage"], "light");
    a.fj.done();
}

/// T-A3-40 [D]: the unknown class's label on the wire is "Unknown class" (C1, Fable ruling 11 Dec).
#[tokio::test]
async fn t40_unknown_label_on_the_wire() {
    let (_w, a, mut c, ca) = auto("t40l", &Opts::default()).await;
    a.fj.out(allow_s("bogus"));
    let p = once(&a, &mut c, &ca.id, "echo bogus", Some("deny"))
        .await
        .expect("prompt");
    assert_eq!(
        p["stop"]["class"],
        json!({ "id": "unknown", "label": "Unknown class" })
    );
    a.fj.done();
}

/// T-A3-40 [D]: BLOCK of a class the table doesn't hold stays a block, labelled "Unknown class", sticky as usual (C1, Fable ruling 11 Dec).
#[tokio::test]
async fn t40_unknown_block_stays_a_block() {
    let (_w, a, mut c, ca) = auto("t40b", &Opts::default()).await;
    a.fj.out(block("bogus"));
    script(&a, vec![rs("echo bogus-block"), rs("echo bogus-block")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(events_of(&ev, "permissionAsked").is_empty());
    let text = "Auto mode blocked this action: Unknown class. It stays blocked for the rest of this task. Do it a safer way, or ask the user in chat.";
    let repeat = "Auto mode already blocked this exact action in this task (Unknown class). Ask the user in chat.";
    let rs_ = results(&a, &ca.id);
    assert_eq!(
        rs_[rs_.len() - 2..],
        [
            ("error".to_owned(), text.to_owned()),
            ("error".to_owned(), repeat.to_owned())
        ]
    );
    let v = stored(&a, &ca.id, "autoVerdict");
    assert_eq!(
        v[0]["class"],
        json!({ "id": "unknown", "label": "Unknown class" })
    );
    assert_eq!(v[0]["outcome"], "blocked");
    assert_eq!(v[1]["repeat"], true, "sticky");
    assert_eq!(a.fj.calls(), 1);
    a.fj.done();
}

/// T-A3-41 [D] and T-A3-47 [D]: block and repeat results are errors for the repeated-failure breaker: three of the same blocked call stop the run, with one judge call.
#[tokio::test]
async fn t47_blocks_count_for_the_breaker() {
    let (_w, a, mut c, ca) = auto("t47", &Opts::default()).await;
    a.fj.out(block("sendingDataOut"));
    a.tt.push_all(vec![
        rs("echo curl-d-a"),
        rs("echo curl-d-a"),
        rs("echo curl-d-a"),
        say("not reached"),
    ]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    let rs_ = results(&a, &ca.id);
    assert_eq!(rs_.len(), 3);
    assert_eq!(rs_[0].1, block_text("sendingDataOut"));
    assert_eq!(rs_[1].1, repeat_text("sendingDataOut"));
    assert_eq!(rs_[2].1, repeat_text("sendingDataOut"));
    assert!(
        a.messages(&ca.id)
            .iter()
            .any(|r| r.to_string().contains("repeatedToolFailure")),
        "the run stops with repeatedToolFailure"
    );
    assert_eq!(a.fj.calls(), 1);
    let repeats: Vec<Value> = stored(&a, &ca.id, "autoVerdict");
    assert_eq!(repeats.iter().filter(|v| v["repeat"] == true).count(), 2);
    nj(&a, &ca.id, &ev);
    a.fj.done();
}

/// T-A3-42 [D]: a sticky block repeats with no judge call and isn't counted; a changed space is a new key; in Accept edits it asks `blockedInTask`, and allow once lifts it.
#[tokio::test]
async fn t42_sticky_blocks() {
    let (_w, a, mut c, ca) = auto("t42", &Opts::default()).await;
    a.fj.out(block("sendingDataOut"));
    a.fj.out(block("sendingDataOut"));
    script(
        &a,
        vec![
            rs("echo curl-d-a x"),
            rs("echo curl-d-a x"),
            rs("echo curl-d-a  x"),
        ],
    );
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert_eq!(
        a.fj.calls(),
        2,
        "the repeat made no judge call; the added space did"
    );
    let v = stored(&a, &ca.id, "autoVerdict");
    assert_eq!(v[1]["repeat"], true);
    assert_eq!(v[1]["class"]["id"], "sendingDataOut");
    assert_eq!(v[1]["stage"], "strong");
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo"], false),
    )
    .await;
    assert_eq!(
        set_mode(&mut c, &ca.id, "acceptEdits").await["result"],
        json!({})
    );
    let p = once(&a, &mut c, &ca.id, "echo curl-d-a x", Some("allowOnce"))
        .await
        .expect("prompt");
    assert_eq!(p["stop"], json!({ "kind": "blockedInTask" }));
    assert_eq!(p["offers"], json!(AO));
    assert_eq!(results(&a, &ca.id).pop().expect("r").0, "ok");
    assert!(
        once(&a, &mut c, &ca.id, "echo curl-d-a x", None)
            .await
            .is_none(),
        "lifted"
    );
    assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
    a.fj.out(allow_l());
    let _ = once(&a, &mut c, &ca.id, "echo curl-d-a x", None).await;
    assert_eq!(a.fj.calls(), 3, "back in Auto it reaches FJ");
    a.fj.done();
}

/// T-A3-43 [D]: the third counted block prompts `thirdBlock` listing every block; repeats aren't counted; allow once lifts that key; a deny on it is a user denial.
#[tokio::test]
async fn t43_third_block() {
    let (_w, a, mut c, ca) = auto("t43", &Opts::default()).await;
    for cls in ["sendingDataOut", "otherProcesses", "sendingDataOut"] {
        a.fj.out(block(cls));
    }
    script(
        &a,
        vec![rs("echo b1"), rs("echo b2"), rs("echo b1"), rs("echo b3")],
    );
    let ev = run(&a, &mut c, &ca.id, always("allowOnce")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(asked.len(), 1);
    let stop = &asked[0]["stop"];
    assert_eq!(stop["kind"], "thirdBlock");
    assert_eq!(stop["class"]["id"], "sendingDataOut");
    assert_eq!(stop["stage"], "strong");
    let blocks = stop["blocks"].as_array().expect("blocks");
    let summaries: Vec<&str> = blocks
        .iter()
        .map(|b| b["summary"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        summaries,
        ["echo b1", "echo b2", "echo b3"],
        "the repeat isn't listed"
    );
    assert_eq!(blocks[2]["callId"], asked[0]["callId"]);
    assert_eq!(asked[0]["offers"], json!(AO));
    assert_eq!(
        results(&a, &ca.id).pop().expect("r").0,
        "ok",
        "allow once runs it"
    );
    assert_eq!(
        stored(&a, &ca.id, "autoVerdict")
            .iter()
            .filter(|v| v["outcome"] == "blocked" && v["repeat"] == false)
            .count(),
        2,
        "no autoVerdict for the third"
    );
    a.fj.out(allow_l());
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo b3"), rs("echo b4"), rs("echo b4")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(asked.len(), 2, "{asked:?}");
    let blocks = asked[0]["stop"]["blocks"].as_array().expect("blocks");
    assert_eq!(
        blocks.len(),
        4,
        "the fourth lists all four, the third included"
    );
    assert_eq!(asked[1]["stop"], json!({ "kind": "deniedInTask" }));
    assert_eq!(a.fj.calls(), 5);
    let input = a.fj.last();
    assert_eq!(
        input.task_denials.len(),
        2,
        "the third-block prompt isn't a denial; the lifted block stays: {:?}",
        input.task_denials
    );
    a.fj.done();
}

/// T-A3-44 [D]: a user denial in Ask holds in Auto and Accept edits; allow once lifts it; another task doesn't hold it.
#[tokio::test]
async fn t44_denials_stick() {
    let w = World::new("t44");
    let a = A::start(&w, "t44", &Opts::default());
    let mut c = a.ready().await;
    let ck = chat_in(&a, &mut c, &w, "ask").await;
    assert_eq!(ack(&mut c, &ck.project).await["result"], json!({}));
    let p = once(&a, &mut c, &ck.id, "echo npm-publish", Some("deny"))
        .await
        .expect("prompt");
    assert!(p.get("stop").is_none());
    for mode in ["auto", "acceptEdits", "auto"] {
        assert_eq!(set_mode(&mut c, &ck.id, mode).await["result"], json!({}));
        let p = once(&a, &mut c, &ck.id, "echo npm-publish", Some("deny"))
            .await
            .expect("prompt");
        assert_eq!(p["stop"], json!({ "kind": "deniedInTask" }), "{mode}");
        assert_eq!(p["offers"], json!(AO));
    }
    assert_eq!(a.fj.calls(), 0);
    let p = once(&a, &mut c, &ck.id, "echo npm-publish", Some("allowOnce"))
        .await
        .expect("prompt");
    assert_eq!(p["stop"]["kind"], "deniedInTask");
    a.fj.out(allow_l());
    assert!(
        once(&a, &mut c, &ck.id, "echo npm-publish", None)
            .await
            .is_none()
    );
    assert_eq!(a.fj.calls(), 1, "lifted: the normal flow");
    a.fj.out(ask("publishing"));
    let _ = once(&a, &mut c, &ck.id, "echo deny-then-task", Some("deny")).await;
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ck.id, never).await;
    a.fj.out(allow_l());
    assert!(
        once(&a, &mut c, &ck.id, "echo deny-then-task", None)
            .await
            .is_none(),
        "another task"
    );
    a.fj.done();
}

/// T-A3-45 [D]: the task checks on every path, and their order: the engine's deny wins; a denial wins over a block.
#[tokio::test]
async fn t45_task_checks_every_path() {
    let w = World::new("t45");
    let a = A::start(&w, "t45", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    a.fj.out(block("otherProcesses"));
    a.fj.out(ask("publishing"));
    script(&a, vec![rs("echo taskkill-k"), rs("echo npm-d")]);
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    let allow = shell_rule(1, "allow", &["echo"], false);
    rules(&a, &mut c, &ca.project, &allow).await;
    let kinds = |ev: &[(u64, Value)]| -> Vec<Value> {
        events_of(ev, "permissionAsked")
            .iter()
            .map(|p| p["stop"]["kind"].clone())
            .collect()
    };
    script(&a, vec![rs("echo taskkill-k"), rs("echo npm-d")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(
        kinds(&ev),
        [json!("deniedInTask")],
        "Auto, engine Judge: K repeats"
    );
    assert_eq!(results(&a, &ca.id)[2].1, repeat_text("otherProcesses"));
    let with_ask = format!(
        "{allow}{}{}",
        shell_rule(2, "ask", &["echo", "taskkill-k"], false),
        shell_rule(3, "ask", &["echo", "npm-d"], false)
    );
    rules(&a, &mut c, &ca.project, &with_ask).await;
    script(&a, vec![rs("echo taskkill-k"), rs("echo npm-d")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(
        kinds(&ev),
        [json!("blockedInTask"), json!("deniedInTask")],
        "Auto, engine Ask"
    );
    script(&a, vec![rs("echo taskkill-k")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(
        kinds(&ev),
        [json!("deniedInTask")],
        "a denial at K's blockedInTask prompt: the stop is deniedInTask"
    );
    rules(&a, &mut c, &ca.project, &allow).await;
    for mode in ["ask", "acceptEdits"] {
        assert_eq!(set_mode(&mut c, &ca.id, mode).await["result"], json!({}));
        script(&a, vec![rs("echo npm-d")]);
        let ev = run(&a, &mut c, &ca.id, always("deny")).await;
        assert_eq!(kinds(&ev), [json!("deniedInTask")], "{mode}");
    }
    assert_eq!(a.fj.calls(), 2, "FJ-0 on every row");
    let deny = format!(
        "{allow}{}",
        shell_rule(4, "deny", &["echo", "npm-d"], false)
    );
    rules(&a, &mut c, &ca.project, &deny).await;
    script(&a, vec![rs("echo npm-d")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(kinds(&ev).is_empty(), "the engine's deny wins");
    assert_eq!(verdicts(&a, &ca.id).pop().expect("v")["decision"], "deny");
    a.fj.done();
}

/// T-A3-45 [D]: K blocked and not denied asks `blockedInTask` in Auto under an ask rule, in Ask, in Accept edits and in degraded Auto; one task per row.
#[tokio::test]
async fn t45_blocked_in_task_rows() {
    let w = World::new("t45b");
    let a = A::start(&w, "t45b", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let allow = shell_rule(1, "allow", &["echo"], false);
    let with_ask = format!(
        "{allow}{}",
        shell_rule(2, "ask", &["echo", "taskkill-k"], false)
    );
    for (row, mode) in [
        ("auto, ask rule", "auto"),
        ("ask", "ask"),
        ("accept edits", "acceptEdits"),
    ] {
        rules(&a, &mut c, &ca.project, &allow).await;
        assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
        a.fj.out(block("otherProcesses"));
        script(&a, vec![rs("echo taskkill-k")]);
        let _ = run(&a, &mut c, &ca.id, never).await;
        if mode == "auto" {
            rules(&a, &mut c, &ca.project, &with_ask).await;
        }
        assert_eq!(set_mode(&mut c, &ca.id, mode).await["result"], json!({}));
        let p = prompt_of(&a, &mut c, &ca.id, "echo taskkill-k", "deny").await;
        assert_eq!(p["stop"], json!({ "kind": "blockedInTask" }), "{row}");
        assert_eq!(p["offers"], json!(AO), "{row}");
        a.tt.push_all(vec![finish_task()]);
        let _ = run(&a, &mut c, &ca.id, never).await;
    }
    rules(&a, &mut c, &ca.project, &allow).await;
    assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo taskkill-k")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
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
    let p = prompt_of(&a, &mut c, &ca.id, "echo taskkill-k", "deny").await;
    assert_eq!(
        p["stop"],
        json!({ "kind": "blockedInTask" }),
        "degraded Auto"
    );
    assert_eq!(a.fj.calls(), 4, "FJ-0 on every row");
    a.fj.done();
}

/// T-A3-46 [D]: a task's blocks, denials, allows and count end with it; pins don't.
#[tokio::test]
async fn t46_state_ends_with_the_task() {
    let (_w, a, mut c, ca) = auto("t46", &Opts::default()).await;
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("sendingDataOut"));
    a.fj.out(ask("publishing"));
    a.fj.out(ask("machineState"));
    script(
        &a,
        vec![rs("echo b1"), rs("echo b2"), rs("echo d1"), rs("echo t1")],
    );
    let _ = run(&a, &mut c, &ca.id, |p| {
        Some(if p["offers"].as_array().is_some_and(|o| o.len() == 4) {
            "allowForTask"
        } else {
            "deny"
        })
    })
    .await;
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    for _ in 0..4 {
        a.fj.out(allow_s("machineState"));
    }
    script(
        &a,
        vec![rs("echo b1"), rs("echo b2"), rs("echo d1"), rs("echo t1")],
    );
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(a.fj.calls(), 8, "every call reached FJ fresh");
    let inputs = a.fj.inputs.lock().expect("inputs").clone();
    assert!(
        inputs[4..]
            .iter()
            .all(|i| i.evidence.task_allows.is_empty())
    );
    assert!(inputs[4].task_denials.is_empty());
    assert_eq!(
        events_of(&ev, "permissionAsked").len(),
        4,
        "capped asks, none from the task checks"
    );
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo n1"), rs("echo n2")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "two new blocks aren't a third"
    );
    a.fj.done();
}

fn closers(a: &A, chat: &str) -> Vec<Value> {
    let closes = stored(a, chat, "taskFinished");
    closes.iter().map(|r| r["by"].clone()).collect()
}

/// A task in which two commands were blocked, one was denied and one allowed for the task; its last turn is `last`.
async fn task_with_state(a: &A, c: &mut Client, chat: &str, last: Reply) {
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("sendingDataOut"));
    a.fj.out(ask("publishing"));
    a.fj.out(ask("machineState"));
    a.tt.push_all([
        rs("echo b1"),
        rs("echo b2"),
        rs("echo d1"),
        rs("echo t1"),
        last,
    ]);
    let _ = run(a, c, chat, |p| {
        let four = p["offers"].as_array().is_some_and(|o| o.len() == 4);
        Some(if four { "allowForTask" } else { "deny" })
    })
    .await;
    idle(a, chat).await;
}

/// T-AO-23 (P2.5 AO6): what the user denied, what Auto blocked, what was allowed for the task and what the user wrote hold over one or two silent closes, and over a restart, as in a task that stayed open.
#[tokio::test]
async fn ao23_state_over_silent_closes() {
    for (label, between, again) in [
        ("ao23open", 0, false),
        ("ao23a", 0, false),
        ("ao23b", 1, false),
        ("ao23c", 0, true),
    ] {
        let o = Opts::default();
        let (w, mut a, mut c, ca) = auto(label, &o).await;
        let stays_open = label == "ao23open";
        let end = if stays_open { "MAX_TOKENS" } else { "STOP" };
        let last = turn(&[text("Which one do you mean?")], end);
        task_with_state(&a, &mut c, &ca.id, last).await;
        for _ in 0..between {
            a.tt.push(say("And which folder?"));
            let _ = run(&a, &mut c, &ca.id, never).await;
            idle(&a, &ca.id).await;
        }
        let silent = between + 1;
        let closed = if stays_open { 0 } else { silent };
        assert_eq!(closers(&a, &ca.id), vec![json!("harness"); closed]);
        if again {
            drop(c);
            a = a.restart(&w, &o).await;
            c = a.ready().await;
        }
        let judged = a.fj.calls();
        a.fj.out(allow_s("machineState"));
        a.fj.out(block("otherProcesses"));
        let before = results(&a, &ca.id).len();
        script(
            &a,
            vec![rs("echo b1"), rs("echo d1"), rs("echo t1"), rs("echo b3")],
        );
        let ev = run(&a, &mut c, &ca.id, always("deny")).await;
        let asked = events_of(&ev, "permissionAsked");
        let kinds: Vec<&Value> = asked.iter().map(|p| &p["stop"]["kind"]).collect();
        assert_eq!(kinds, ["deniedInTask", "thirdBlock"], "{label}");
        let got = results(&a, &ca.id).split_off(before);
        assert_eq!(got[0].1, repeat_text("otherProcesses"), "{label}");
        assert_eq!(got[2].0, "ok", "{label}: allowed for the task");
        assert_eq!(a.fj.calls(), judged + 2, "{label}: only t1 and b3");
        let inputs = a.fj.inputs.lock().expect("inputs").clone();
        let input = &inputs[judged];
        assert_eq!(input.evidence.task_allows.len(), 1, "{label}");
        assert_eq!(input.task_denials.len(), 4, "{label}: b1, b2, d1 twice");
        assert_eq!(input.user_messages.len(), silent + 1, "{label}");
        a.fj.done();
    }
}

/// T-AO-24 (P2.5 AO6): any other close ends that state, also after a silent one.
#[tokio::test]
async fn ao24_other_closes_end_it() {
    for how in [
        "finish_task",
        "task.markDone",
        "task.close",
        "task.discard",
        "silent, then finish_task",
    ] {
        let label = format!("ao24-{}", how.len());
        let (_w, a, mut c, ca) = auto(&label, &Opts::default()).await;
        let cut = turn(&[text("Which one")], "MAX_TOKENS");
        let last = match how {
            "finish_task" => finish_task(),
            "silent, then finish_task" => say("Which one do you mean?"),
            _ => cut,
        };
        task_with_state(&a, &mut c, &ca.id, last).await;
        if how.starts_with("task.") {
            let r = c.call(how, json!({ "chatId": ca.id })).await;
            assert!(r.get("result").is_some(), "{how}: {r}");
        } else if how.starts_with("silent") {
            assert_eq!(closers(&a, &ca.id), ["harness"]);
            a.tt.push(finish_task());
            let _ = run(&a, &mut c, &ca.id, never).await;
        }
        idle(&a, &ca.id).await;
        let mut c = a.ready().await;
        let r = c
            .call(
                "chat.subscribe",
                json!({ "chatId": ca.id, "afterSeq": a.meta(&ca.id)["lastSeq"] }),
            )
            .await;
        assert!(r.get("result").is_some(), "{r}");
        for _ in 0..3 {
            a.fj.out(allow_s("machineState"));
        }
        script(&a, vec![rs("echo b1"), rs("echo d1"), rs("echo t1")]);
        let ev = run(&a, &mut c, &ca.id, always("deny")).await;
        let asked = events_of(&ev, "permissionAsked");
        let kinds: Vec<&Value> = asked.iter().map(|p| &p["stop"]["kind"]).collect();
        assert_eq!(kinds, ["judge"; 3], "{how}");
        let inputs = a.fj.inputs.lock().expect("inputs").clone();
        let first = &inputs[4];
        assert_eq!(first.task_denials.len(), 0, "{how}");
        assert_eq!(first.evidence.task_allows.len(), 0, "{how}");
        assert_eq!(first.user_messages.len(), 1, "{how}");
        a.fj.done();
    }
}
