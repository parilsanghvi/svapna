//! Context limits and the context sent (P1.4 A7, A11, C1 to C5, G2, G9, H9 to H12): T-P1.4-76 to 81, 122, 124, 125.

use serde_json::{Value, json};

use crate::support::{D, F0, Reply, call, chunk, grammar, of_type, say, turn, types};

const LIMIT: &str = "This chat is too long to continue. Start a new chat.";

fn stopped_on_context(ev: &[(u64, Value)]) {
    grammar(ev);
    assert_eq!(
        types(ev),
        ["userMessage", "taskState", "error", "taskState"]
    );
    assert_eq!(
        ev[2].1,
        json!({ "type": "error", "kind": "contextLimit", "message": LIMIT })
    );
    assert_eq!(ev[3].1["reason"], "contextLimit");
}

/// T-P1.4-76: a history over budget stops before any call.
#[tokio::test]
async fn t76_over_budget_first() {
    let f = F0::new("t76");
    let d = D::with_config("t76", "[context.budget_tokens]\nhistory = 100\n");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, &"x".repeat(1000)).await;
    stopped_on_context(&ev);
    assert!(d.tt.requests().is_empty());
    assert_eq!(d.meter(), [] as [serde_json::Value; 0]);
    assert!(!d.log(&chat).iter().any(|l| l["type"] == "modelCall"));
    d.check_all(&chat, &ev);
}

/// T-P1.4-77 (C5, F4): a tool result pushes the history over; the run stops before the next call, and keeps stopping.
#[tokio::test]
async fn t77_over_budget_after_tool() {
    let f = F0::new("t77");
    let d = D::with_config("t77", "[context.budget_tokens]\nhistory = 3000\n");
    let read = |i: u32| {
        call(
            "read_file",
            &json!({ "path": "big.txt", "limit": 2000 - i }),
        )
    };
    let reads: Vec<_> = (0..5).map(read).collect();
    d.tt.push(turn(&reads, "STOP"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "read it").await;
    grammar(&ev);
    let t = types(&ev);
    assert_eq!(&t[t.len() - 3..], ["toolResult", "error", "taskState"]);
    assert_eq!(of_type(&ev, "toolResult")[0]["outcome"], "ok");
    assert_eq!(ev[ev.len() - 1].1["reason"], "contextLimit");
    assert_eq!(d.tt.model_requests().len(), 1);
    let r = d.send(&mut c, &chat, "more").await;
    assert_eq!(r["result"]["taskId"], ev[1].1["taskId"]);
    let ev2 = d.collect(&mut c, &chat).await;
    assert_eq!(
        types(&ev2),
        ["userMessage", "taskState", "error", "taskState"]
    );
    assert_eq!(d.tt.model_requests().len(), 1);
    d.check_all(&chat, &ev2);
}

/// T-P1.4-78 (H9): the boundary, computed from a sent request's contents.
#[tokio::test]
async fn t78_boundary() {
    let f = F0::new("t78");
    let msg = "measure this message exactly";
    let probe = D::start("t78p");
    probe.tt.push(say("ok"));
    let mut c = probe.ready().await;
    let chat = probe.create(&mut c, &f.repo).await;
    let _ = probe.run(&mut c, &chat, msg).await;
    let body = &probe.tt.model_requests()[0].body;
    let bytes = serde_json::to_vec(&body["contents"])
        .expect("contents")
        .len();
    let b = bytes.div_ceil(3);
    for (budget, called) in [(b, true), (b - 1, false)] {
        let d = D::with_config(
            "t78",
            &format!("[context.budget_tokens]\nhistory = {budget}\n"),
        );
        d.tt.push(say("ok"));
        let mut c = d.ready().await;
        let chat = d.create(&mut c, &f.repo).await;
        let ev = d.run(&mut c, &chat, msg).await;
        assert_eq!(
            d.tt.model_requests().len(),
            usize::from(called),
            "budget {budget} of {b}"
        );
        if !called {
            stopped_on_context(&ev);
        }
    }
}

/// T-P1.4-79: budget values; 0 stops every chat; invalid values fall back with a warning naming the key.
#[tokio::test]
async fn t79_budget_config() {
    let f = F0::new("t79");
    for bad in ["-1", "2000001", "\"x\"", "1.5"] {
        for part in [
            "history",
            "system",
            "root_profile",
            "pending_list",
            "project_config",
        ] {
            let d = D::with_config("t79", &format!("[context.budget_tokens]\n{part} = {bad}\n"));
            let mut c = d.client().await;
            let _ = c.call("chat.list", json!({})).await;
            let w = c
                .notes
                .iter()
                .find(|n| n["method"] == "daemon.configWarning")
                .cloned()
                .unwrap_or(Value::Null);
            let key = format!("context.budget_tokens.{part}");
            assert!(
                w["params"]["keys"]
                    .as_array()
                    .is_some_and(|k| k.contains(&json!(key))),
                "{part} = {bad}: {w}"
            );
        }
    }
    let d = D::with_config("t79z", "[context.budget_tokens]\nhistory = 0\n");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    stopped_on_context(&d.run(&mut c, &chat, "hi").await);
    let d = D::with_config("t79m", "[context.budget_tokens]\nhistory = 2000000\n");
    let mut c = d.ready().await;
    let _ = c.call("chat.list", json!({})).await;
    assert!(
        !c.notes
            .iter()
            .any(|n| n["method"] == "daemon.configWarning"),
        "2,000,000 is valid"
    );
}

/// T-P1.4-80 (G9): a model outside the capability table is capped only by the configured budget.
#[tokio::test]
async fn t80_unknown_model_no_cap() {
    let f = F0::new("t80");
    let d = D::with_config(
        "t80",
        "[models]\nwake = \"gemini-test-unknown\"\n[context.budget_tokens]\nhistory = 2000000\n",
    );
    d.tt.push(say("ok"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, &"y".repeat(1_000_000)).await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("finished"))
    );
    assert!(
        d.tt.model_requests()[0]
            .path
            .contains("/models/gemini-test-unknown:")
    );
}

/// T-P1.4-81 (H10): a system prompt over its budget stops before any call.
#[tokio::test]
async fn t81_system_over_budget() {
    let f = F0::new("t81");
    let d = D::with_config("t81", "[context.budget_tokens]\nsystem = 10\n");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    stopped_on_context(&d.run(&mut c, &chat, "hi").await);
    assert!(d.tt.requests().is_empty());
}

/// T-P1.4-122 (C1, C2, H12): the system instruction is the prompt minus its version line, trimmed, with no slot sections.
#[tokio::test]
async fn t122_system_instruction() {
    let f = F0::new("t122");
    let d = D::start("t122");
    d.tt.push(say("ok"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "hi").await;
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../agent/prompts/system.md"
    ))
    .expect("system.md");
    let want = source
        .split_once('\n')
        .map_or_default(|(_, r)| r.trim_end());
    let sent = &d.tt.model_requests()[0].body["systemInstruction"];
    assert_eq!(sent["parts"][0]["text"], want, "{sent}");
    let text = sent.to_string();
    assert!(
        !text.contains("version:")
            && !text.contains("## Memory")
            && !text.contains("Pending list")
            && !text.contains("## Project settings")
    );
}

/// T-P1.4-124 (C3, H11): the whole conversation, oldest first, spans joined with no separator.
#[tokio::test]
async fn t124_history() {
    let f = F0::new("t124");
    let d = D::start("t124");
    d.tt.push_all([
        turn(&[call("list", &json!({}))], "STOP"),
        say("first answer"),
        say("second"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = c
        .call("chat.send", json!({ "chatId": chat, "message": [{ "text": "a", "origin": "typed" }, { "text": "b", "origin": "pasted" }] }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = d.collect(&mut c, &chat).await;
    let ev = d.run(&mut c, &chat, "next").await;
    let body = &d.tt.model_requests()[2].body;
    let contents = body["contents"].as_array().cloned().unwrap_or_default();
    let roles: Vec<&str> = contents
        .iter()
        .map(|c| c["role"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(roles, ["user", "model", "user", "model", "user"]);
    assert_eq!(contents[0]["parts"], json!([{ "text": "ab" }]));
    assert_eq!(contents[3]["parts"], json!([{ "text": "first answer" }]));
    assert_eq!(contents[4]["parts"], json!([{ "text": "next" }]));
    d.check_all(&chat, &ev);
}

/// T-P1.4-125 (G2): a model message with no parts is stored but left out of the history.
#[tokio::test]
async fn t125_empty_message() {
    let f = F0::new("t125");
    let d = D::start("t125");
    d.tt.push_all([Reply::sse(&[chunk(&[], Some("STOP"))]), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "one").await;
    assert_eq!(
        types(&ev),
        [
            "userMessage",
            "taskState",
            "messageStarted",
            "messageEnded",
            "taskState"
        ]
    );
    let ev2 = d.run(&mut c, &chat, "two").await;
    let body = &d.tt.model_requests()[1].body;
    let roles: Vec<&str> = body["contents"].as_array().map_or_default(|a| {
        a.iter()
            .map(|c| c["role"].as_str().unwrap_or_default())
            .collect()
    });
    assert_eq!(roles, ["user", "user"]);
    d.check_all(&chat, &ev2);
}
