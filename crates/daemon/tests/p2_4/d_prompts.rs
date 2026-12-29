//! Prompts held by the daemon (A1 to A7): T-P2.4-40 to 51, and 11 c to f and 22 c, d through crash images.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

/// T-P2.4-40: a prompt carries its ask, call, tool, summary (the final path for file tools), reasons, the agent's description and the offered rule or null; it is stored before it is sent (A1, Q35, R3-3).
#[tokio::test]
async fn t40_prompt_fields() {
    let w = World::new("t40");
    let d = start(&w, "t40", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one(
            "read_file",
            &json!({ "path": w.victim.join("notes.txt").display().to_string() }),
        ),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x" }),
        ),
        one(
            "write_file",
            &json!({ "path": "src/n.txt", "content": "n" }),
        ),
        one(
            "run_shell",
            &json!({ "command": "npm test", "description": "tests" }),
        ),
        one("run_shell", &json!({ "command": "./build.sh" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let asked = of_type(&ev, "permissionAsked");
    let calls = of_type(&ev, "toolCall");
    assert_eq!(asked.len(), 5);
    let mut ids = std::collections::HashSet::new();
    for (a, call) in asked.iter().zip(&calls) {
        assert!(
            ids.insert(a["askId"].as_str().expect("id").to_owned()),
            "unique"
        );
        assert_eq!(a["askId"].as_str().expect("id").len(), 36);
        assert_eq!(a["callId"], call["callId"]);
        assert_eq!(a["tool"], call["name"]);
        assert!(a["reasons"].as_array().is_some_and(|r| !r.is_empty()));
    }
    assert!(
        same(
            Path::new(asked[1]["summary"].as_str().expect("s")),
            &clone.join("src/a.txt")
        ),
        "Q35"
    );
    assert!(
        same(
            Path::new(asked[2]["summary"].as_str().expect("s")),
            &clone.join("src/n.txt")
        ),
        "{}",
        asked[2]["summary"]
    );
    assert_eq!(asked[1]["alwaysAllow"], "allow write /src/a.txt");
    assert_eq!(asked[3]["description"], "tests");
    assert_eq!(asked[3]["alwaysAllow"], "allow shell npm test");
    assert!(asked[0].get("description").is_none());
    assert_eq!(
        asked[4]["alwaysAllow"],
        Value::Null,
        "R3-3: a workspace file run"
    );
    let t = types(&ev);
    let first = t.iter().position(|x| x == "permissionAsked").expect("p");
    assert_eq!(t[first - 1], "messageEnded");
    let w2 = World::new("t40b");
    let d2 = start(
        &w2,
        "t40b",
        &Opts {
            shell: Some(powershell_shell()),
            ..Opts::default()
        },
    );
    let mut c2 = d2.client().await;
    let (chat2, _, _) = clone_chat(&d2, &mut c2, &w2).await;
    d2.tt.push_all([
        one("run_shell", &json!({ "command": "npm test" })),
        say("ok"),
    ]);
    let ev2 = run_with(&d2, &mut c2, &chat2, always("deny")).await;
    let p = of_type(&ev2, "permissionAsked");
    assert_eq!(p[0]["alwaysAllow"], Value::Null, "PowerShell");
    assert!(
        p[0]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == "powershell")
    );
}

/// T-P2.4-41: the loop waits on a prompt with no timeout, also when the injected clock moves 40 days (A1, A3).
#[tokio::test]
async fn t41_no_timeout() {
    let w = World::new("t41");
    let clock = ManualClock::default();
    let d = start(
        &w,
        "t41",
        &Opts {
            clock: Some(std::sync::Arc::new(clock.clone())),
            ..Opts::default()
        },
    );
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let before = d.tt.model_requests().len();
    clock.advance(Duration::from_secs(40 * 24 * 3600));
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        d.tt.model_requests().len(),
        before,
        "no model call while it waits"
    );
    assert!(!d.messages(&chat).iter().any(|r| r["type"] == "toolResult"));
    let list = c.call("chat.list", json!({})).await;
    let info = &list["result"]["chats"][0];
    assert_eq!(info["pendingAsk"], true);
    assert_eq!(info["state"], "running");
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(results(&ev)[0]["outcome"], "ok");
}

/// T-P2.4-42: a prompt survives a dropped connection; a fresh window sees it in `chat.list` and in replay, answers it, and the call runs (A2, P2.4-A5, D16).
#[tokio::test]
async fn t42_prompt_survives_the_window() {
    let w = World::new("t42");
    let d = start(&w, "t42", &Opts::default());
    let mut a = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push_all([
        one(
            "write_file",
            &json!({ "path": "src/w.txt", "content": "w\n" }),
        ),
        say("ok"),
    ]);
    let _ = send_to_prompt(&d, &mut a, &chat, "permissionAsked").await;
    a.close();
    let mut b = d.client().await;
    let list = b.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .expect("chats")
        .iter()
        .find(|x| x["chatId"] == chat)
        .cloned()
        .expect("chat");
    assert_eq!(info["pendingAsk"], true);
    assert_eq!(info["state"], "running");
    let r = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let replay = until(&mut b, &chat, "permissionAsked").await;
    let ask = replay.last().expect("ask").clone();
    let r = answer(&mut b, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = d.collect(&mut b, &chat).await;
    assert_eq!(results(&ev)[0]["outcome"], "ok");
    assert_eq!(
        std::fs::read_to_string(clone.join("src/w.txt")).expect("w"),
        "w\n"
    );
}

/// T-P2.4-43: `pendingAsk` on `chat.stateChanged` and `ChatInfo`; a waiting chat is running: it counts in `runningTasks`, blocks a replace, a send and a delete, and queues (A2, P1.5 T2, P2.2 X1, Q42).
#[tokio::test]
async fn t43_pending_state() {
    let w = World::new("t43");
    let d = start(&w, "t43", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut a, &chat, "permissionAsked").await;
    let asked_seq = d
        .messages(&chat)
        .iter()
        .find(|r| r["type"] == "permissionAsked")
        .and_then(|r| r["seq"].as_u64())
        .expect("seq");
    assert_eq!(d.daemon.running_tasks(), 1);
    let r = b.call("daemon.shutdown", json!({ "reason": "replace", "clientVersion": { "semver": "999.0.0", "buildId": "p24-newer" } })).await;
    assert_eq!(code(&r), Some(-32005), "{r}");
    let r = d.send_once(&mut b, &chat, "more").await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    let r = b.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    let r = b
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "later", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(r["result"]["delivered"], false, "{r}");
    let r = answer(&mut a, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some());
    d.tt.push(say("after the queue"));
    let _ = d.collect(&mut a, &chat).await;
    let mut states = Vec::new();
    while let Some(n) = b.next_note(Duration::from_millis(500)).await {
        if n["method"] == "chat.stateChanged" && n["params"]["chatId"] == chat {
            states.push(n["params"].clone());
        }
    }
    let pending: Vec<(bool, u64)> = states
        .iter()
        .map(|s| {
            (
                s["pendingAsk"].as_bool().expect("bool"),
                s["lastSeq"].as_u64().expect("seq"),
            )
        })
        .collect();
    let on = pending
        .iter()
        .position(|(p, _)| *p)
        .expect("pendingAsk true sent");
    assert_eq!(pending[on].1, asked_seq, "with the prompt's seq");
    assert!(
        pending[on + 1..].iter().any(|(p, _)| !*p),
        "then false: {pending:?}"
    );
    assert_eq!(d.daemon.running_tasks(), 0);
    let r = b.call("daemon.shutdown", json!({ "reason": "replace", "clientVersion": { "semver": "999.0.0", "buildId": "p24-newer" } })).await;
    assert!(r.get("result").is_some(), "idle: replace accepted: {r}");
}

/// T-P2.4-44: `permission.answer` is checked strictly; extra fields can't widen the written rule (A3, AU1, P1.1 K11).
#[tokio::test]
async fn t44_answer_checks() {
    let w = World::new("t44");
    let d = start(&w, "t44", &Opts::default());
    let mut c = d.client().await;
    let (x, project, _) = clone_chat(&d, &mut c, &w).await;
    let (y, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi > out.txt" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &x, "permissionAsked").await;
    assert_eq!(ask["alwaysAllow"], Value::Null);
    let id = ask["askId"].clone();
    let call = |p: Value| p;
    let rows: Vec<(Value, Option<&str>)> = vec![
        (
            call(
                json!({ "chatId": "0193a1b2-c3d4-7e5f-8a9b-0123456789ff", "askId": id, "answer": "deny" }),
            ),
            Some("unknownChat"),
        ),
        (
            call(json!({ "chatId": "NOT-A-UUID", "askId": id, "answer": "deny" })),
            None,
        ),
        (
            call(
                json!({ "chatId": x, "askId": "0193a1b2-c3d4-7e5f-8a9b-0123456789aa", "answer": "deny" }),
            ),
            Some("notPending"),
        ),
        (
            call(json!({ "chatId": y, "askId": id, "answer": "deny" })),
            Some("notPending"),
        ),
        (
            call(json!({ "chatId": x, "askId": id, "answer": "allow" })),
            None,
        ),
        (
            call(json!({ "chatId": x, "askId": id, "answer": "AllowOnce" })),
            None,
        ),
        (call(json!({ "chatId": x, "askId": id })), None),
        (
            call(json!({ "chatId": x, "askId": id, "answer": null })),
            None,
        ),
        (
            call(json!({ "chatId": x, "askId": id, "answer": "alwaysAllow" })),
            Some("notOffered"),
        ),
    ];
    for (params, why) in rows {
        let r = c.call("permission.answer", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params}: {r}");
        assert_eq!(reason(&r), why, "{params}: {r}");
    }
    assert!(
        !d.messages(&x)
            .iter()
            .any(|r| r["type"] == "permissionAnswered"),
        "still pending"
    );
    let r = answer(&mut c, &x, &ask, "allowOnce").await;
    assert_eq!(r["result"], json!({}), "Q19: {r}");
    let r = answer(&mut c, &x, &ask, "deny").await;
    assert_eq!(reason(&r), Some("notPending"), "8: a second answer");
    let _ = d.collect(&mut c, &x).await;
    let answered: Vec<Value> = d
        .messages(&x)
        .into_iter()
        .filter(|r| r["type"] == "permissionAnswered")
        .collect();
    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0]["answer"], "allowOnce");
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &y, "permissionAsked").await;
    let r = c
        .call(
            "permission.answer",
            json!({ "chatId": y, "askId": ask["askId"], "answer": "alwaysAllow",
                    "rule": { "words": ["rm"], "exact": false }, "ruleId": "x" }),
        )
        .await;
    assert_eq!(r["result"], json!({ "ruleSaved": true }), "9: {r}");
    let _ = d.collect(&mut c, &y).await;
    let text = rules_text(&d, &project);
    assert!(
        text.contains("words = [\"echo\", \"hi\"]") && !text.contains("\"rm\""),
        "{text}"
    );
    let mut raw =
        Client::open(&svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe")).await;
    let r = raw
        .try_call(
            "permission.answer",
            json!({ "chatId": x, "askId": id, "answer": "deny" }),
        )
        .await;
    assert_eq!(r.as_ref().and_then(code), Some(-32001), "10: {r:?}");
}

/// T-P2.4-45: an answer judges the call again with the rules as they are now: a deny added meanwhile wins, an unreadable file still runs the answered call (A3, N1, R6, Q19).
#[tokio::test]
async fn t45_answer_rejudges() {
    let w = World::new("t45");
    let d = start(&w, "t45", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    seed_rules(d.home(), &project, "v = 1\n");
    let rows: [(&str, Option<String>, &str, bool); 4] = [
        (
            "a",
            Some(format!("v = 1\n\n{}", shell_rule(1, "deny", &["touch"]))),
            "allowOnce",
            false,
        ),
        ("d", Some("v = 1\n[[rule\n".to_owned()), "allowOnce", true),
        ("e", None, "allowOnce", true),
        (
            "f",
            Some(format!("v = 1\n\n{}", shell_rule(1, "deny", &["touch"]))),
            "alwaysAllow",
            false,
        ),
    ];
    for (row, outside, how, runs) in rows {
        seed_rules(d.home(), &project, "v = 1\n");
        acknowledge(&d, &mut c, &project).await;
        let marker = format!("ran-{row}.txt");
        d.tt.push_all([
            one(
                "run_shell",
                &json!({ "command": format!("touch {marker}") }),
            ),
            say("ok"),
        ]);
        let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
        if let Some(text) = &outside {
            write_rules(d.home(), &project, text);
        }
        let r = answer(&mut c, &chat, &ask, how).await;
        assert!(r.get("result").is_some(), "{row}: {r}");
        if how == "alwaysAllow" {
            assert_eq!(r["result"], json!({ "ruleSaved": false }), "{row}");
        }
        let ev = d.collect(&mut c, &chat).await;
        assert_eq!(clone.join(&marker).exists(), runs, "{row}");
        let res = &results(&ev)[0];
        assert_eq!(res["outcome"], if runs { "ok" } else { "error" }, "{row}");
        assert!(
            of_type(&ev, "permissionAsked").is_empty(),
            "{row}: no second prompt"
        );
        let answered = d
            .messages(&chat)
            .into_iter()
            .rev()
            .find(|r| r["type"] == "permissionAnswered")
            .expect("answered");
        assert_eq!(answered["answer"], how, "{row}");
        assert!(answered.get("ruleId").is_none(), "{row}");
        if !runs {
            let last = verdicts(&d, &chat).pop().expect("re-judge");
            assert_eq!(last["decision"], "deny", "{row}");
        }
    }
}

/// T-P2.4-46: a re-judge that finds another final path fails the call with nothing written; a re-judged offer that differs writes no rule and runs once (A3, Q16, Q17, T6).
#[tokio::test]
async fn t46_rejudge_sees_a_change() {
    let mut w = World::new("t46");
    std::fs::write(w.victim.join("a.txt"), "a1\nvictim\n").expect("victim a");
    let d = start(&w, "t46", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    let before = w.snap_victim();
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "PWNED" }),
        ),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    std::fs::rename(clone.join("src"), clone.join("src-moved")).expect("move");
    let rel = clone
        .join("src")
        .strip_prefix(&w.base)
        .expect("rel")
        .display()
        .to_string();
    let victim = w.victim.display().to_string();
    w.root.junction(&rel, &victim);
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    let texts = result_texts(&d, &chat);
    assert_eq!(
        texts[0].1, "the target changed while waiting for your answer",
        "a: Q16"
    );
    assert_eq!(w.snap_victim(), before, "a: nothing written");
    std::fs::remove_dir(clone.join("src")).expect("unlink");
    std::fs::rename(clone.join("src-moved"), clone.join("src")).expect("back");
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo test" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    assert_eq!(ask["alwaysAllow"], "allow shell echo test");
    std::fs::create_dir_all(clone.join("test")).expect("test folder");
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(r["result"], json!({ "ruleSaved": false }), "b: Q17: {r}");
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(results(&ev)[0]["outcome"], "ok", "b: runs once");
    assert!(
        !rules_file(&d, &project).exists() || !rules_text(&d, &project).contains("echo"),
        "b: no rule"
    );
    d.tt.push_all([
        one(
            "write_file",
            &json!({ "path": "src/x.txt", "content": "x" }),
        ),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    std::fs::write(w.base.join("x-src.txt"), "x").expect("x");
    std::fs::hard_link(w.base.join("x-src.txt"), clone.join("src/x.txt")).expect("hard link");
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(r["result"], json!({ "ruleSaved": false }), "c: {r}");
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(results(&ev)[0]["outcome"], "error", "c: hardLink");
    assert_eq!(
        std::fs::read_to_string(w.base.join("x-src.txt")).expect("x"),
        "x"
    );
}

/// T-P2.4-47: Always allow writes the rule; when the rules file stays locked the call runs once with `ruleSaved: false` and the next call asks (A3, R4, P1.2 R6).
#[tokio::test]
async fn t47_rule_write_failure() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let w = World::new("t47");
    let d = start(&w, "t47", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    seed_rules(d.home(), &project, "v = 1\n");
    d.tt.push_all([
        one("run_shell", &json!({ "command": "touch one.txt" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let file = rules_file(&d, &project);
    let before = std::fs::read(&file).expect("rules");
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)
        .expect("lock");
    let started = std::time::Instant::now();
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    drop(locked);
    assert_eq!(r["result"], json!({ "ruleSaved": false }), "b: {r}");
    assert!(
        started.elapsed() >= Duration::from_millis(1500),
        "after the retries"
    );
    let _ = d.collect(&mut c, &chat).await;
    assert!(clone.join("one.txt").exists(), "b: runs once");
    assert_eq!(std::fs::read(&file).expect("rules"), before, "b: unchanged");
    let answered = d
        .messages(&chat)
        .into_iter()
        .find(|r| r["type"] == "permissionAnswered")
        .expect("a");
    assert!(answered.get("ruleId").is_none());
    d.tt.push_all([
        one("run_shell", &json!({ "command": "touch one.txt" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(r["result"], json!({ "ruleSaved": true }), "a: {r}");
    let _ = d.collect(&mut c, &chat).await;
    let answered = d
        .messages(&chat)
        .into_iter()
        .rev()
        .find(|r| r["type"] == "permissionAnswered")
        .expect("a");
    assert!(rules_text(&d, &project).contains(answered["ruleId"].as_str().expect("ruleId")));
}

/// T-P2.4-48: the user's deny gives "The user denied this action." and the loop goes on (A3, L2).
#[tokio::test]
async fn t48_deny_goes_on() {
    let w = World::new("t48");
    let d = start(&w, "t48", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one(
            "write_file",
            &json!({ "path": "src/x.txt", "content": "x" }),
        ),
        one("read_file", &json!({ "path": "src/a.txt" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let texts = result_texts(&d, &chat);
    assert_eq!(
        texts[0],
        (
            "error".to_owned(),
            "The user denied this action.".to_owned()
        )
    );
    assert_eq!(texts[1].0, "ok");
    assert!(!clone.join("src/x.txt").exists());
    let reqs = d.tt.model_requests();
    assert!(String::from_utf8_lossy(&reqs[1].raw).contains("The user denied this action."));
    assert_eq!(ev.last().expect("end").1["state"], "finished");
}

/// T-P2.4-49: a Stop while a prompt waits stores `permissionCancelled`, then `notRun`, then the Stop's records; later answers get `notPending`; a Quit does the same and nothing resumes (A4, P1.5 S1 to S4, W1, T3).
#[tokio::test]
async fn t49_stop_and_quit() {
    let w = World::new("t49");
    let d = start(&w, "t49", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([turn(
        &[
            call("read_file", &json!({ "path": "src/a.txt" })),
            call("run_shell", &json!({ "command": "touch s.txt" })),
            call("read_file", &json!({ "path": "src/b.txt" })),
        ],
        "STOP",
    )]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let started = std::time::Instant::now();
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert_eq!(r["result"], json!({}));
    let ev = d.collect(&mut c, &chat).await;
    assert!(started.elapsed() < Duration::from_secs(1) + Duration::from_millis(500));
    let t: Vec<String> = types(&ev);
    let at = |x: &str| {
        t.iter()
            .position(|y| y == x)
            .unwrap_or_else(|| panic!("{x}: {t:?}"))
    };
    assert!(at("permissionCancelled") < at("error") && at("error") < at("taskState"));
    let texts = result_texts(&d, &chat);
    assert_eq!(texts[0].0, "ok");
    assert_eq!(
        texts[1],
        (
            "notRun".to_owned(),
            "not run: interrupted by the user".to_owned()
        )
    );
    assert_eq!(
        texts[2],
        (
            "notRun".to_owned(),
            "not run: interrupted by the user".to_owned()
        )
    );
    let msgs = d.messages(&chat);
    let pos = |x: &str| {
        msgs.iter()
            .position(|r| r["type"] == x)
            .unwrap_or(usize::MAX)
    };
    assert!(
        pos("cancelRequested") < pos("permissionCancelled"),
        "W1 first"
    );
    let cancelled = msgs
        .iter()
        .position(|r| r["type"] == "permissionCancelled")
        .expect("c");
    assert_eq!(msgs[cancelled + 1]["type"], "toolResult");
    assert_eq!(msgs[cancelled]["askId"], ask["askId"]);
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert_eq!(reason(&r), Some("notPending"));
    assert!(!clone.join("s.txt").exists());
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["pendingAsk"], false);
    d.tt.push_all([one("run_shell", &json!({ "command": "touch q.txt" }))]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let d = restart(&w, d, &Opts::default()).await;
    let mut c = d.client().await;
    let msgs = d.messages(&chat);
    assert!(
        msgs.iter()
            .any(|r| r["type"] == "permissionCancelled" && r["askId"] == ask["askId"]),
        "c: Quit"
    );
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["pendingAsk"], false);
    assert_eq!(
        list["result"]["chats"][0]["state"], "stopped",
        "c: no resume"
    );
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert_eq!(reason(&r), Some("notPending"));
    assert!(!clone.join("q.txt").exists());
}

/// Appends a record to a chat's `log.jsonl` in a crash image.
fn append_log(home: &Path, chat: &str, record: &Value) {
    use std::io::Write as _;
    let p = home.join("chats").join(chat).join("log.jsonl");
    let mut record = record.clone();
    record["v"] = json!(1);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p)
        .expect("log");
    writeln!(f, "{record}").expect("append");
}

/// Appends a stored event record to a chat's `messages.jsonl` in a crash image, with the next seq.
fn append_message(home: &Path, chat: &str, mut record: Value) {
    use std::io::Write as _;
    let p = home.join("chats").join(chat).join("messages.jsonl");
    let last = jsonl(&p).last().cloned().expect("records");
    record["seq"] = json!(last["seq"].as_u64().expect("seq") + 1);
    record["v"] = last["v"].clone();
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p)
        .expect("messages");
    writeln!(f, "{record}").expect("append");
}

/// Drops the last record of a chat's `messages.jsonl` in a crash image.
fn drop_last_message(home: &Path, chat: &str) {
    let p = home.join("chats").join(chat).join("messages.jsonl");
    let records = jsonl(&p);
    let text: String = records[..records.len() - 1]
        .iter()
        .map(|r| format!("{r}\n"))
        .collect();
    std::fs::write(p, text).expect("rewrite");
}

/// T-P2.4-50, 11 c to f, 22 c, d: crash images at a waiting prompt are repaired as A5 and L8 say: the prompt cancelled before its call's result, a started shell command or file write gets its "interrupted" result, the recorded temporary file is deleted, and the resumed task asks again with a new ask (A5, L8, Q44, Q45, P1.5 R2, R3).
#[tokio::test]
async fn t50_restart_repairs_a_waiting_prompt() {
    let w = World::new("t50");
    let d = start(&w, "t50", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([one(
        "edit_file",
        &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
    )]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let call_id = ask["callId"].as_str().expect("call").to_owned();

    let image = crash_image(&d, "t50a");
    let d2 = start_image(&w, image, &d, &Opts::default());
    d2.tt.push_all([one(
        "edit_file",
        &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
    )]);
    let mut c2 = d2.client().await;
    let r = c2
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let replay = until(&mut c2, &chat, "permissionAsked").await;
    let again = until(&mut c2, &chat, "permissionAsked")
        .await
        .pop()
        .expect("a new prompt");
    assert_ne!(again["askId"], ask["askId"], "a: a new ask");
    let msgs = d2.messages(&chat);
    let cancelled = msgs
        .iter()
        .position(|r| r["type"] == "permissionCancelled" && r["askId"] == ask["askId"])
        .expect("a: cancelled");
    assert_eq!(msgs[cancelled + 1]["type"], "toolResult");
    assert_eq!(msgs[cancelled + 1]["callId"], call_id.as_str());
    assert_eq!(
        model_copy(&d2, &chat, &call_id).1,
        "not run: interrupted by a restart"
    );
    let r = answer(&mut c2, &chat, &ask, "allowOnce").await;
    assert_eq!(reason(&r), Some("notPending"), "a: the old ask");
    let _ = replay;

    let image = crash_image(&d, "t50b");
    drop_last_message(&image.path, &chat);
    let d3 = start_image(
        &w,
        image,
        &d,
        &Opts {
            config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
            ..Opts::default()
        },
    );
    let _ = d3.client().await;
    let msgs = d3.messages(&chat);
    assert!(
        !msgs.iter().any(|r| r["type"] == "permissionCancelled"),
        "b: no prompt was stored"
    );
    assert_eq!(
        model_copy(&d3, &chat, &call_id).1,
        "not run: interrupted by a restart"
    );

    let image = crash_image(&d, "t50c");
    append_message(
        &image.path,
        &chat,
        json!({ "type": "permissionAnswered", "askId": ask["askId"], "answer": "allowOnce" }),
    );
    let d4 = start_image(
        &w,
        image,
        &d,
        &Opts {
            config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
            ..Opts::default()
        },
    );
    let _ = d4.client().await;
    let msgs = d4.messages(&chat);
    assert!(
        !msgs.iter().any(|r| r["type"] == "permissionCancelled"),
        "c: answered"
    );
    assert_eq!(
        model_copy(&d4, &chat, &call_id).1,
        "not run: interrupted by a restart"
    );
    assert_eq!(
        std::fs::read_to_string(clone.join("src/a.txt")).expect("a"),
        "a1\na2\na3\n",
        "never run"
    );
    let mut c4 = d4.client().await;
    let list = c4.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .expect("c")
        .iter()
        .find(|x| x["chatId"] == chat)
        .cloned()
        .expect("chat");
    assert_eq!(info["pendingAsk"], false, "d: not resumed, nothing pending");
    assert_eq!(info["state"], "stopped");

    let temp = ".a.txt.svapna-00aa11bb22cc33dd.tmp";
    let other = ".a.txt.svapna-other.tmp";
    std::fs::write(clone.join("src").join(temp), "partial").expect("temp");
    std::fs::write(clone.join("src").join(other), "keep").expect("other");
    let image = crash_image(&d, "t50e");
    append_log(
        &image.path,
        &chat,
        &json!({ "type": "started", "callId": call_id, "tempName": temp, "folder": clone.join("src").display().to_string() }),
    );
    let d5 = start_image(
        &w,
        image,
        &d,
        &Opts {
            config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
            ..Opts::default()
        },
    );
    let _ = d5.client().await;
    let (outcome, text) = model_copy(&d5, &chat, &call_id);
    assert_eq!(
        (outcome.as_str(), text.as_str()),
        (
            "error",
            "interrupted: the file may have been written; read it again"
        ),
        "11 c"
    );
    assert!(
        !clone.join("src").join(temp).exists(),
        "11 c: the recorded temp file is deleted"
    );
    assert!(
        clone.join("src").join(other).exists(),
        "11 f: only that one"
    );
    let _ = (d2, d3, d4, d5);
}

/// T-P2.4-22 c: a crash image of a shell command that had started is repaired with "interrupted by a restart while running; it may have partly run" and never runs again (L8, P2.3 K2).
#[tokio::test]
async fn t22c_started_shell_repaired() {
    let w = World::new("t22c");
    let d = start(&w, "t22c", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([one("run_shell", &json!({ "command": "touch k.txt" }))]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let call_id = ask["callId"].as_str().expect("call").to_owned();
    let image = crash_image(&d, "t22c");
    append_message(
        &image.path,
        &chat,
        json!({ "type": "permissionAnswered", "askId": ask["askId"], "answer": "allowOnce" }),
    );
    append_log(
        &image.path,
        &chat,
        &json!({ "type": "started", "callId": call_id }),
    );
    let d2 = start_image(&w, image, &d, &Opts::default());
    d2.tt.push_all([say("ok")]);
    let _ = d2.client().await;
    let (outcome, text) = model_copy(&d2, &chat, &call_id);
    assert_eq!(
        (outcome.as_str(), text.as_str()),
        (
            "error",
            "interrupted by a restart while running; it may have partly run"
        )
    );
    let mut c2 = d2.client().await;
    let r = c2
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let _ = until(&mut c2, &chat, "taskState").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!clone.join("k.txt").exists(), "never run again");
}

/// T-P2.4-51: queued messages wait while a prompt waits, then arrive after the turn's results, before the next model call (A6, P1.6 Q5, Q7).
#[tokio::test]
async fn t51_queue_waits() {
    let w = World::new("t51");
    let d = start(&w, "t51", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "QUEUED-9f1", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(r["result"]["delivered"], false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !d.messages(&chat)
            .iter()
            .any(|m| m["type"] == "userMessage" && m.to_string().contains("QUEUED-9f1"))
    );
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    let msgs = d.messages(&chat);
    let result_at = msgs
        .iter()
        .position(|m| m["type"] == "toolResult")
        .expect("result");
    let queued_at = msgs
        .iter()
        .position(|m| m["type"] == "userMessage" && m.to_string().contains("QUEUED-9f1"))
        .expect("delivered");
    assert!(result_at < queued_at, "after the turn's results");
    let last = d.tt.model_requests().pop().expect("req");
    let contents = last.body["contents"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        contents
            .last()
            .expect("c")
            .to_string()
            .contains("QUEUED-9f1"),
        "before the next model call"
    );
}
