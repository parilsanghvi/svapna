//! Streaming, records and turn order (P1.4 A1, M5 to M8, G1, G3, T2, H13, H30): T-P1.4-01 to 17.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::support::{
    D, F0, ManualClock, Reply, Setup, Step, call, chunk, gate, grammar, of_type, quick_429, say,
    text, turn, types,
};

fn is_uuid_v7(s: &str) -> bool {
    let b = s.as_bytes();
    s.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
        && s.chars()
            .all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c))
        && b[14] == b'7'
}

/// T-P1.4-01, 07: a text answer is stored before it is sent, in G3 order.
#[tokio::test]
async fn t01_t07_plain_text() {
    let f = F0::new("t01");
    let d = D::start("t01");
    d.tt.push(turn(&[text("Hello"), text(" there")], "STOP"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = d.send(&mut c, &chat, "hi").await;
    assert_eq!(r["result"]["seq"], json!(1), "{r}");
    assert!(
        c.notes.iter().all(|n| n["method"] != "chat.event"),
        "an event came before the answer"
    );
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(
        types(&ev),
        [
            "userMessage",
            "taskState",
            "messageStarted",
            "textDelta",
            "partEnd",
            "messageEnded",
            "taskFinished",
            "taskState"
        ]
    );
    let um = &ev[0].1;
    assert_eq!(um["spans"], json!([{ "text": "hi", "origin": "typed" }]));
    assert!(um.get("author").is_none() && is_uuid_v7(um["messageId"].as_str().unwrap_or_default()));
    assert_eq!(
        ev[1].1,
        json!({ "type": "taskState", "taskId": r["result"]["taskId"], "state": "running" })
    );
    assert_eq!(ev[3].1["text"], "Hello there");
    assert!(
        ev[4].1.get("text").is_none(),
        "partEnd.text is stored only (H13)"
    );
    assert_eq!(ev[5].1["finishReason"], "STOP");
    assert_eq!(
        ev[7].1,
        json!({ "type": "taskState", "taskId": r["result"]["taskId"], "state": "finished" })
    );
    let stored = d.messages(&chat);
    assert_eq!(stored[0]["author"], "user");
    assert_eq!(stored[4]["text"], "Hello there");
    assert_eq!(d.tt.model_requests().len(), 1);
    d.wait_idle(&chat).await;
    grammar(&ev);
    d.check_all(&chat, &ev);
}

/// T-P1.4-02: a three-turn tool loop in G3 order, with the history sent back (L1, L2).
#[tokio::test]
async fn t02_tool_loop() {
    let f = F0::new("t02");
    let d = D::start("t02");
    d.tt.push_all([
        turn(&[text("Looking."), call("list", &json!({}))], "STOP"),
        turn(
            &[call("read_file", &json!({ "path": "README.md" }))],
            "STOP",
        ),
        say("It says hi."),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "what is here?").await;
    grammar(&ev);
    d.check_all(&chat, &ev);
    let results = of_type(&ev, "toolResult");
    assert_eq!(results.len(), 2);
    assert_eq!(
        (results[0]["name"].clone(), results[0]["outcome"].clone()),
        (json!("list"), json!("ok"))
    );
    assert_eq!(
        (results[1]["name"].clone(), results[1]["outcome"].clone()),
        (json!("read_file"), json!("ok"))
    );
    let calls = of_type(&ev, "toolCall");
    for (call, result) in calls.iter().zip(&results) {
        let id = call["callId"].as_str().unwrap_or_default();
        assert!(id.starts_with("call_") && is_uuid_v7(&id[5..]), "{id}");
        assert_eq!(call["callId"], result["callId"]);
    }
    assert_eq!(of_type(&ev, "messageStarted").len(), 3);
    let reqs = d.tt.model_requests();
    assert_eq!(reqs.len(), 3);
    let contents = reqs[2].body["contents"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let roles: Vec<&str> = contents
        .iter()
        .map(|c| c["role"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(roles, ["user", "model", "user", "model", "user"]);
    let output = contents[4]["parts"][0]["functionResponse"]["response"]["output"]
        .as_str()
        .unwrap_or_default();
    assert!(
        output.starts_with("1\t# Readme\n2\thello\n3\tthird line\n"),
        "{output}"
    );
}

/// T-P1.4-03, 126: two calls in one turn run in order; their results come back together, in call order.
#[tokio::test]
async fn t03_two_calls_one_turn() {
    let f = F0::new("t03");
    let d = D::start("t03");
    d.tt.push_all([
        turn(
            &[
                call("read_file", &json!({ "path": "src/lib.rs" })),
                call("read_file", &json!({ "path": "README.md" })),
            ],
            "STOP",
        ),
        say("ok"),
        say("again"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "read two").await;
    grammar(&ev);
    let t = types(&ev);
    let ended = t
        .iter()
        .position(|x| x == "messageEnded")
        .unwrap_or_default();
    assert_eq!(
        &t[ended - 2..ended + 3],
        [
            "toolCall",
            "toolCall",
            "messageEnded",
            "toolResult",
            "toolResult"
        ]
    );
    let req = &d.tt.model_requests()[1].body;
    let parts = req["contents"][2]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(parts.len(), 2);
    assert!(
        parts[0]["functionResponse"]["response"]["output"]
            .as_str()
            .unwrap_or_default()
            .contains("lib line 1")
    );
    assert!(
        parts[1]["functionResponse"]["response"]["output"]
            .as_str()
            .unwrap_or_default()
            .contains("# Readme")
    );
    let logs: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|l| l["type"] == "toolCall")
        .collect();
    assert_eq!(logs.len(), 2);
    assert!(logs[0]["args"]["path"] == "src/lib.rs" && logs[1]["args"]["path"] == "README.md");
    let ev2 = d.run(&mut c, &chat, "again").await;
    d.check_all(&chat, &ev2);
    let parts = d.tt.model_requests()[2].body["contents"][2]["parts"].clone();
    assert!(
        parts[0]["functionResponse"]["response"]["output"]
            .as_str()
            .unwrap_or_default()
            .contains("lib line 1"),
        "T-P1.4-126"
    );
}

/// T-P1.4-04, 05: text and a call in one message; a signed final empty part sends no delta and its signature is stored only.
#[tokio::test]
async fn t04_t05_parts() {
    let f = F0::new("t04");
    let d = D::start("t04");
    d.tt.push_all([
        turn(&[text("Let me check"), call("list", &json!({}))], "STOP"),
        Reply::fixture("synthetic-text-signed-final"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "check").await;
    grammar(&ev);
    d.check_all(&chat, &ev);
    let t = types(&ev);
    assert_eq!(
        &t[2..7],
        [
            "messageStarted",
            "textDelta",
            "partEnd",
            "toolCall",
            "messageEnded"
        ]
    );
    assert_eq!(ev[5].1["partIndex"], 1);
    let ends = of_type(&ev, "partEnd");
    let last_msg: Vec<&&Value> = ends.iter().filter(|e| e["partIndex"] == 1).collect();
    assert_eq!(last_msg.len(), 1, "{ends:?}");
    let stored = d.messages(&chat);
    let signed: Vec<&Value> = stored
        .iter()
        .filter(|r| r["type"] == "partEnd" && r.get("provider").is_some())
        .collect();
    assert_eq!(signed.len(), 1);
    assert_eq!(
        signed[0]["provider"]["thoughtSignature"],
        "Q2lnLXNpZ25hdHVyZS1hbHBoYS0xMjM0NTY3ODkwKy89"
    );
    assert_eq!(signed[0]["text"], "");
    let req = &d.tt.model_requests()[1].body;
    let model = &req["contents"][1]["parts"];
    assert_eq!(model[0]["text"], "Let me check");
    assert!(model[1].get("functionCall").is_some());
}

/// T-P1.4-06: `chat.get` drops the stored-only fields the file keeps.
#[tokio::test]
async fn t06_chat_get() {
    let f = F0::new("t06");
    let d = D::start("t06");
    d.tt.push_all([
        turn(
            &[crate::support::call_signed(
                "list",
                &json!({}),
                "U0lHLTE=",
                "gem-1",
            )],
            "STOP",
        ),
        say("done"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    let r = c.call("chat.get", json!({ "chatId": chat })).await;
    let got = &r["result"];
    for k in ["chatId", "projectId", "folder", "createdAt"] {
        assert!(got[k].is_string(), "{k}: {got}");
    }
    assert_eq!(got["state"], "idle");
    assert_eq!(got["lastSeq"], json!(ev.len()));
    let events: Vec<(u64, Value)> = got["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|e| (e["seq"].as_u64().unwrap_or_default(), e["event"].clone()))
        .collect();
    assert_eq!(events, ev);
    assert_eq!(got["provider"], "gemini", "the chat's own (Claude C3 M1)");
    let mut rest = got.clone();
    rest.as_object_mut().expect("the answer").remove("provider");
    let text = rest.to_string();
    for f in ["\"provider\"", "\"modelCopy\"", "\"author\""] {
        assert!(!text.contains(f), "{f} in chat.get");
    }
    let stored = d.messages(&chat);
    let tc = stored
        .iter()
        .find(|r| r["type"] == "toolCall")
        .expect("toolCall record");
    assert_eq!(tc["provider"]["thoughtSignature"], "U0lHLTE=");
    let tr = stored
        .iter()
        .find(|r| r["type"] == "toolResult")
        .expect("toolResult record");
    let sent =
        &d.tt.model_requests()[1].body["contents"][2]["parts"][0]["functionResponse"]["response"];
    assert_eq!(&tr["modelCopy"]["output"], &sent["output"]);
}

/// T-P1.4-08, 09: `seq` runs on across tasks, per chat; message ids are distinct `UUIDv7`s.
#[tokio::test]
async fn t08_t09_seq_and_ids() {
    let f = F0::new("t08");
    let d = D::start("t08");
    d.tt.push_all([say("a"), say("b"), say("c")]);
    let mut c = d.ready().await;
    let a = d.create(&mut c, &f.repo).await;
    let b = d.create(&mut c, &f.repo).await;
    let ev1 = d.run(&mut c, &a, "one").await;
    let r2 = d.send(&mut c, &a, "two").await;
    assert_eq!(r2["result"]["seq"], json!(ev1.len() + 1));
    let ev2 = d.collect(&mut c, &a).await;
    let evb = d.run(&mut c, &b, "three").await;
    assert_eq!(evb[0].0, 1);
    let mut all = ev1.clone();
    all.extend(ev2);
    for (i, (seq, _)) in all.iter().enumerate() {
        assert_eq!(*seq, i as u64 + 1);
    }
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let last = |id: &str| {
        chats
            .iter()
            .find(|x| x["chatId"] == id)
            .map(|x| x["lastSeq"].clone())
    };
    assert_eq!(last(&a), Some(json!(all.len())));
    assert_eq!(last(&b), Some(json!(evb.len())));
    assert_eq!(d.meta(&a)["lastSeq"], json!(all.len()));
    let mut ids: Vec<String> = all
        .iter()
        .filter(|(_, e)| e["type"] == "userMessage" || e["type"] == "messageStarted")
        .map(|(_, e)| e["messageId"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(ids.iter().all(|i| is_uuid_v7(i)), "{ids:?}");
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    d.check_all(&a, &all);
}

/// T-P1.4-10, 11 (M8, P2, H30): deltas coalesce per 100 ms window from the first pending one; other records flush first; parts never merge.
#[tokio::test]
async fn t10_t11_coalescing() {
    let f = F0::new("t10");
    let clock = ManualClock::default();
    let d = D::with(
        "t10",
        Setup {
            clock: Some(Arc::new(clock.clone())),
            ..Setup::default()
        },
    );
    let g1 = gate();
    let g2 = gate();
    let mut values: Vec<Value> = ["a", "b", "c"]
        .iter()
        .map(|s| chunk(&[text(s)], None))
        .collect();
    values.push(chunk(&[text("d")], None));
    values.push(chunk(&[text("e")], None));
    values.push(chunk(&[call("list", &json!({}))], None));
    values.push(chunk(&[], Some("STOP")));
    let mut reply = Reply::sse(&values);
    // a b c | gate 1 (test moves 50 ms) | d | gate 2 (test moves 100 ms) | e, call, end
    reply.steps.insert(4, Step::Gate(Arc::clone(&g2)));
    reply.steps.insert(3, Step::Gate(Arc::clone(&g1)));
    d.tt.push_all([reply, say("x")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "go").await;
    let mut ev = Vec::new();
    for _ in 0..3 {
        ev.push(
            c.chat_event(&chat, Duration::from_secs(10))
                .await
                .expect("event"),
        );
    }
    assert!(
        c.quiet(&chat, Duration::from_millis(300)).await,
        "a delta was flushed before its window closed"
    );
    clock.advance(Duration::from_millis(50));
    g1.add_permits(1);
    assert!(
        c.quiet(&chat, Duration::from_millis(300)).await,
        "flushed at 50 ms"
    );
    clock.advance(Duration::from_millis(50));
    let first = c
        .chat_event(&chat, Duration::from_secs(10))
        .await
        .expect("the window closed");
    assert_eq!(first["event"]["type"], "textDelta");
    assert_eq!(first["event"]["text"], "abcd");
    g2.add_permits(1);
    let rest = d.collect(&mut c, &chat).await;
    let first_end = rest
        .iter()
        .position(|(_, e)| e["type"] == "messageEnded")
        .unwrap_or(rest.len());
    let deltas: Vec<&Value> = rest[..first_end]
        .iter()
        .map(|(_, e)| e)
        .filter(|e| e["type"] == "textDelta")
        .collect();
    assert_eq!(deltas.len(), 1, "{rest:#?}");
    assert_eq!(deltas[0]["text"], "e");
    let t = types(&rest);
    assert_eq!(
        &t[..3],
        ["textDelta", "partEnd", "toolCall"],
        "the pending delta is flushed first"
    );
    let part_end = d
        .messages(&chat)
        .into_iter()
        .find(|r| r["type"] == "partEnd")
        .expect("partEnd");
    assert_eq!(part_end["text"], "abcde");
    let mut all: Vec<(u64, Value)> = ev
        .into_iter()
        .map(|n| (n["seq"].as_u64().unwrap_or_default(), n["event"].clone()))
        .collect();
    all.push((
        first["seq"].as_u64().unwrap_or_default(),
        first["event"].clone(),
    ));
    all.extend(rest);
    grammar(&all);
    d.check_all(&chat, &all);
}

/// T-P1.4-12: `retrying` sits inside the model message, before any part.
#[tokio::test]
async fn t12_retrying() {
    let f = F0::new("t12");
    let d = D::start("t12");
    d.tt.push_all([quick_429("0.05s"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    assert_eq!(
        &types(&ev)[2..5],
        ["messageStarted", "retrying", "textDelta"]
    );
    assert_eq!(
        ev[3].1,
        json!({ "type": "retrying", "attempt": 2, "waitSeconds": 0.05, "reason": "rateLimited" })
    );
    let rows = d.meter();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["attempts"], 2);
    d.check_all(&chat, &ev);
}

/// T-P1.4-13: every non-error finish keeps its raw name; only STOP is a whole answer, whose task svapna closes (P2.5 AO1), and after any other the next send continues the task (P2.5 O1).
#[tokio::test]
async fn t13_finishes() {
    let f = F0::new("t13");
    let d = D::start("t13");
    let reasons = [
        "STOP",
        "MAX_TOKENS",
        "OTHER",
        "CONTINUATION",
        "FUTURE_REASON_X",
    ];
    for r in reasons {
        d.tt.push(turn(&[text("x")], r));
    }
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut tasks = Vec::new();
    for r in reasons {
        let ev = d.run(&mut c, &chat, r).await;
        grammar(&ev);
        assert_eq!(of_type(&ev, "messageEnded")[0]["finishReason"], r);
        assert_eq!(
            ev.last().map(|e| e.1["state"].clone()),
            Some(json!(if r == "STOP" { "finished" } else { "waiting" }))
        );
        assert_eq!(of_type(&ev, "error"), [] as [&serde_json::Value; 0]);
        tasks.push(ev[1].1["taskId"].clone());
    }
    tasks.dedup();
    assert_eq!(
        tasks.len(),
        2,
        "each send after waiting continues the open task (P2.5 O1)"
    );
    let records = d.tasks(&chat);
    let kinds: Vec<&str> = records
        .iter()
        .map(|r| r["type"].as_str().unwrap_or("opened"))
        .collect();
    let more = "continued";
    assert_eq!(kinds, ["opened", "finished", "opened", more, more, more]);
    assert!(records[2..].iter().all(|r| r["taskId"] == tasks[1]));
}

/// T-P1.4-14: a tool call with a non-STOP finish still runs.
#[tokio::test]
async fn t14_call_with_max_tokens() {
    let f = F0::new("t14");
    let d = D::start("t14");
    d.tt.push_all([turn(&[call("list", &json!({}))], "MAX_TOKENS"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    assert_eq!(of_type(&ev, "toolResult")[0]["outcome"], "ok");
    assert_eq!(d.tt.model_requests().len(), 2);
}

/// T-P1.4-15: `running` while the loop runs, `idle` after.
#[tokio::test]
async fn t15_state() {
    let f = F0::new("t15");
    let d = D::start("t15");
    let g = gate();
    d.tt.push(say("held").with_step(1, Step::Gate(Arc::clone(&g))));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "go").await;
    loop {
        let e = c
            .chat_event(&chat, Duration::from_secs(10))
            .await
            .expect("event");
        if e["event"]["type"] == "messageStarted" {
            break;
        }
    }
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["state"], "running");
    assert_eq!(
        c.call("chat.get", json!({ "chatId": chat })).await["result"]["state"],
        "running"
    );
    assert_eq!(d.meta(&chat)["state"], "running");
    g.add_permits(1);
    let _ = d.collect(&mut c, &chat).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(d.meta(&chat)["state"], "idle");
    assert_eq!(
        c.call("chat.list", json!({})).await["result"]["chats"][0]["state"],
        "idle"
    );
}

/// T-P1.4-17: ten calls in one turn, in order.
#[tokio::test]
async fn t17_many_calls() {
    let f = F0::new("t17");
    for i in 0..10 {
        f.write(&format!("n{i}.txt"), format!("file {i}\n"));
    }
    let d = D::start("t17");
    let calls: Vec<Value> = (0..10)
        .map(|i| call("read_file", &json!({ "path": format!("n{i}.txt") })))
        .collect();
    d.tt.push_all([turn(&calls, "STOP"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    let idx: Vec<i64> = of_type(&ev, "toolCall")
        .iter()
        .map(|e| e["partIndex"].as_i64().unwrap_or(-1))
        .collect();
    assert_eq!(idx, (0..10).collect::<Vec<i64>>());
    let parts = d.tt.model_requests()[1].body["contents"][2]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for (i, p) in parts.iter().enumerate() {
        assert!(
            p["functionResponse"]["response"]["output"]
                .as_str()
                .unwrap_or_default()
                .contains(&format!("file {i}"))
        );
    }
    d.check_all(&chat, &ev);
}
