//! Prompts and answers: T-A3-48 to 55.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::FailureCause;
use svapna_policy::Mode;

use crate::h::*;

const AO: [&str; 2] = ["allowOnce", "deny"];

async fn auto(label: &str) -> (World, A, Client, Chat) {
    let w = World::new(label);
    let a = A::start(&w, label, &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    (w, a, c, ca)
}

fn finish_task() -> Reply {
    one("finish_task", &json!({ "summary": "done" }))
}

async fn prompt_of(a: &A, c: &mut Client, chat: &str, reply: Reply, answer: &str) -> Value {
    script(a, vec![reply]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, answer).await;
    let _ = finish(a, c, chat).await;
    p
}

fn keys(p: &Value) -> Vec<String> {
    p["stop"]
        .as_object()
        .map_or_else(Vec::new, |m| m.keys().cloned().collect())
}

/// T-A3-48 [D]: each prompt kind's fields; a plain Ask prompt has no `stop`; `alwaysAllow` holds the rule exactly when offered; `description` is carried.
#[tokio::test]
async fn t48_permission_asked_fields() {
    let (_w, a, mut c, ca) = auto("t48").await;
    let mut seen = Vec::new();
    seen.push(
        prompt_of(
            &a,
            &mut c,
            &ca.id,
            one(
                "run_shell",
                &json!({ "command": "python -c 1", "description": "D-SHELL" }),
            ),
            "deny",
        )
        .await,
    );
    a.fj.out(ask("machineState"));
    seen.push(prompt_of(&a, &mut c, &ca.id, rs("echo judge-48"), "deny").await);
    seen.push(prompt_of(&a, &mut c, &ca.id, rs("echo judge-48"), "deny").await);
    a.fj.out(unav(FailureCause::Blocked));
    seen.push(prompt_of(&a, &mut c, &ca.id, rs("echo failed-48"), "deny").await);
    a.fj.out(unav(FailureCause::Timeout));
    seen.push(prompt_of(&a, &mut c, &ca.id, rs("echo outage-48"), "deny").await);
    let order = ["allowOnce", "allowForTask", "alwaysAllow", "deny"];
    for p in &seen {
        let offers: Vec<&str> = p["offers"]
            .as_array()
            .expect("offers")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let mut sorted = offers.clone();
        sorted.sort_by_key(|o| order.iter().position(|x| x == o));
        assert_eq!(offers, sorted, "{p}");
        assert_eq!(
            p["alwaysAllow"].is_string(),
            offers.contains(&"alwaysAllow"),
            "{p}"
        );
        let k = keys(p);
        let kind = p["stop"]["kind"].as_str().expect("kind");
        assert_eq!(
            k.contains(&"class".to_owned()),
            matches!(kind, "judge" | "thirdBlock"),
            "{p}"
        );
        assert_eq!(k.contains(&"askAlways".to_owned()), kind == "judge", "{p}");
        assert_eq!(
            k.contains(&"cause".to_owned()),
            matches!(kind, "judgeFailed" | "judgeUnavailable"),
            "{p}"
        );
        assert_eq!(
            k.contains(&"reasons".to_owned()),
            kind == "structural",
            "{p}"
        );
    }
    let kinds: Vec<&str> = seen
        .iter()
        .map(|p| p["stop"]["kind"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        kinds,
        [
            "structural",
            "judge",
            "deniedInTask",
            "judgeFailed",
            "judgeUnavailable"
        ]
    );
    assert_eq!(seen[0]["description"], "D-SHELL");
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    let p = prompt_of(
        &a,
        &mut c,
        &ca.id,
        one(
            "write_file",
            &json!({ "path": "src/n.rs", "content": "x", "description": "D-WRITE" }),
        ),
        "deny",
    )
    .await;
    assert!(p.get("stop").is_none(), "a plain Ask prompt: {p}");
    assert_eq!(p["description"], "D-WRITE");
    let p = prompt_of(&a, &mut c, &ca.id, rs("echo judge-48"), "deny").await;
    assert_eq!(
        p["stop"],
        json!({ "kind": "deniedInTask" }),
        "a C6 prompt in Ask has a stop"
    );
    let log = a.log(&ca.id);
    assert!(
        log.iter().any(|r| r.to_string().contains("D-WRITE")),
        "the log carries the description"
    );
    a.fj.done();
}

/// T-A3-49 [D]: while the rules file is unreadable no prompt offers `alwaysAllow`.
#[tokio::test]
async fn t49_unreadable_rules_offer_no_rule() {
    let (_w, a, mut c, ca) = auto("t49").await;
    rules_outside(&a, &ca.project, "[[rule\n");
    a.fj.out(ask("machineState"));
    let p = prompt_of(&a, &mut c, &ca.id, rs("echo unreadable-49"), "deny").await;
    assert!(
        !p["offers"]
            .as_array()
            .expect("offers")
            .contains(&json!("alwaysAllow")),
        "{p}"
    );
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    let p = prompt_of(&a, &mut c, &ca.id, rs("echo unreadable-ask"), "deny").await;
    assert_eq!(p["offers"], json!(AO), "{p}");
    a.fj.done();
}

/// T-A3-50 [D]: answers not offered are refused with `notOffered` and change nothing; an unknown answer is invalid params.
#[tokio::test]
async fn t50_answers_not_offered() {
    let (_w, a, mut c, ca) = auto("t50").await;
    a.fj.out(allow_s("publishing"));
    script(&a, vec![rs("echo push-50")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["offers"], json!(AO));
    let before = a.messages(&ca.id).len();
    for x in ["allowForTask", "alwaysAllow"] {
        let r = answer(&mut c, &ca.id, &p, x).await;
        assert_eq!(
            (code(&r), reason(&r)),
            (Some(-32602), Some("notOffered")),
            "{x}: {r}"
        );
    }
    let r = answer(&mut c, &ca.id, &p, "allowTask").await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(a.messages(&ca.id).len(), before, "nothing stored");
    assert_eq!(info(&mut c, &ca.id).await.0["pendingAsk"], true);
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    script(&a, vec![rs("echo ask-50")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let r = answer(&mut c, &ca.id, &p, "allowForTask").await;
    assert_eq!(
        reason(&r),
        Some("notOffered"),
        "Ask never offers allowForTask: {r}"
    );
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}

/// T-A3-51 [D]: an Auto prompt's allow once re-judges once in `Mode::Auto` with the predicate and no judge call; a deny rule added meanwhile wins.
#[tokio::test]
async fn t51_rejudge_on_answer() {
    let (_w, a, mut c, ca) = auto("t51").await;
    a.fj.out(ask("machineState"));
    script(&a, vec![rs("echo rejudge-51")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    a.clear_engine();
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let calls = a.engine_calls();
    assert_eq!(calls.len(), 1, "one engine call");
    assert_eq!(calls[0].mode, Mode::Auto);
    assert!(calls[0].known_run, "with the predicate");
    assert_eq!(a.fj.calls(), 1, "no judge call at the answer");
    assert_eq!(results(&a, &ca.id).pop().expect("r").0, "ok");
    a.fj.out(ask("machineState"));
    script(&a, vec![rs("echo denied-51")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "deny", &["echo", "denied-51"], false),
    )
    .await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r").0,
        "error",
        "the deny rule's result"
    );
    a.fj.done();
}

/// T-A3-52 [D]: Allow and remember in Auto writes the exact rule; the rule is evidence in a later task, and skips asking in Ask.
#[tokio::test]
async fn t52_always_allow_in_auto() {
    let (_w, a, mut c, ca) = auto("t52").await;
    a.fj.out(ask("machineState"));
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo restart dev-db"), "alwaysAllow").await;
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert!(ans["ruleId"].is_string(), "{ans}");
    assert_eq!(results(&a, &ca.id).pop().expect("r").0, "ok");
    let text = std::fs::read_to_string(a.home().join("rules").join(format!("{}.toml", ca.project)))
        .expect("rules");
    assert!(
        text.contains("exact = true") && text.contains("\"restart\""),
        "{text}"
    );
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    a.fj.out(allow_s("machineState"));
    script(&a, vec![rs("echo restart dev-db")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "strong evidence on one command runs"
    );
    let ur = &a.fj.last().evidence.user_rules;
    assert!(
        ur.iter()
            .any(|r| Some(r.id.as_str()) == ans["ruleId"].as_str()
                && r.rule_match == svapna_judge::RuleMatch::Exact),
        "{ur:?}"
    );
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    script(&a, vec![rs("echo restart dev-db")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "Ask allows it with no prompt"
    );
    a.fj.done();
}

/// T-A3-53 [D]: Allow for this task runs once and stores the key; later in the task FJ still decides, with one `taskAllows` entry, also after a restart.
#[tokio::test]
async fn t53_allow_for_task() {
    let (w, a, mut c, ca) = auto("t53").await;
    a.fj.out(ask("machineState"));
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo restart-53"), "allowForTask").await;
    assert_eq!(results(&a, &ca.id).pop().expect("r").0, "ok");
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert_eq!(ans["answer"], "allowForTask");
    assert_eq!(ans["actionKey"], key_from_input(&a.fj.last()).as_str());
    a.fj.out(allow_s("machineState"));
    a.fj.out(ask("machineState"));
    a.fj.out(block("machineState"));
    script(
        &a,
        vec![
            rs("echo restart-53"),
            rs("echo restart-53"),
            rs("echo restart-53"),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, always("allowOnce")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(asked.len(), 1, "ALLOW runs, ASK prompts again");
    assert_eq!(
        a.fj.inputs.lock().expect("i")[1].evidence.task_allows.len(),
        1
    );
    let rs_ = results(&a, &ca.id);
    assert!(
        rs_.last().expect("r").1.starts_with("Auto mode blocked"),
        "BLOCK blocks: {rs_:?}"
    );
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    a.fj.out(allow_s("machineState"));
    script(&a, vec![rs("echo restart-53b")]);
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    a.fj.out(ask("machineState"));
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo again-53"), "allowForTask").await;
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    a.fj.out(allow_s("machineState"));
    script(&a, vec![rs("echo again-53")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert_eq!(
        a.fj.last().evidence.task_allows.len(),
        1,
        "R2: still there after a restart"
    );
    a.fj.done();
}

/// T-A3-54 [D]: `actionKey` on Auto answers, C6 answers and deny answers in every mode; absent on a plain Ask allow once.
#[tokio::test]
async fn t54_action_key_on_answers() {
    let (_w, a, mut c, ca) = auto("t54").await;
    a.fj.out(ask("machineState"));
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo k54"), "allowOnce").await;
    let last = || {
        stored(&a, &ca.id, "permissionAnswered")
            .pop()
            .expect("answered")
    };
    assert!(last()["actionKey"].is_string(), "an Auto answer");
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo plain-54"), "allowOnce").await;
    assert!(
        last().get("actionKey").is_none(),
        "a plain Ask allow once: {}",
        last()
    );
    let _ = prompt_of(&a, &mut c, &ca.id, rs("echo deny-54"), "deny").await;
    assert!(last()["actionKey"].is_string(), "a deny in Ask");
    let p = prompt_of(&a, &mut c, &ca.id, rs("echo deny-54"), "allowOnce").await;
    assert_eq!(p["stop"]["kind"], "deniedInTask");
    assert!(last()["actionKey"].is_string(), "a C6 answer in Ask");
    a.fj.done();
}

async fn note(c: &mut Client, method: &str, chat: &str) -> Value {
    for _ in 0..100 {
        let Some(n) = c.next_note(Duration::from_millis(100)).await else {
            continue;
        };
        if n["method"] == method && n["params"]["chatId"] == chat {
            return n["params"].clone();
        }
    }
    panic!("no {method}");
}

/// T-A3-55 [D]: a raised prompt reaches every connection with its id and mode; `chat.list` shows the same; the mode stays the one it was raised in.
#[tokio::test]
async fn t55_notification_trigger() {
    let (_w, a, mut c, ca) = auto("t55").await;
    let mut b = a.client().await;
    a.fj.out(ask("machineState"));
    script(&a, vec![rs("echo note-55")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let mut s = note(&mut b, "chat.stateChanged", &ca.id).await;
    while s["pendingAsk"] != true {
        s = note(&mut b, "chat.stateChanged", &ca.id).await;
    }
    assert_eq!(s["pendingAskId"], p["askId"]);
    assert_eq!(s["pendingAskMode"], "auto");
    let mut fresh = a.client().await;
    let (i, _) = info(&mut fresh, &ca.id).await;
    assert_eq!(
        (
            i["pendingAsk"].clone(),
            i["pendingAskId"].clone(),
            i["pendingAskMode"].clone()
        ),
        (json!(true), p["askId"].clone(), json!("auto"))
    );
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    assert_eq!(
        info(&mut fresh, &ca.id).await.0["pendingAskMode"],
        "auto",
        "the mode it was raised in"
    );
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let mut s = note(&mut b, "chat.stateChanged", &ca.id).await;
    while s["pendingAsk"] != false {
        s = note(&mut b, "chat.stateChanged", &ca.id).await;
    }
    assert!(s.get("pendingAskId").is_none(), "{s}");
    script(&a, vec![rs("echo ask-55")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(info(&mut fresh, &ca.id).await.0["pendingAskMode"], "ask");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}
