//! Section Q in process: queueing mid-answer, delivery at tool boundaries, stops returning the queue, `chat.unqueue` and `chat.queueChanged` (T-P1.6-56, 58, 106 to 114, 116, 118 to 123, 125, 126).

use std::time::Duration;

use serde_json::{Value, json};

use crate::h6::*;

// An upper bound for waits that end early; every run start now also waits for the workspace check (P2.2 W1, N2).
const WAIT: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(20);

/// T-P1.6-56 (A15, Q1, Q3, Q4, Q5, P1.5 C3, W5, P1.2 R7): two messages queued mid-answer reach the model at the next tool boundary as separate user contents, in order.
#[tokio::test]
async fn t56_two_queued_at_boundary() {
    let f = F0::new("p16t56");
    let d = start("p16t56", &Opts::default());
    let g = gate();
    push_qa(&d, &g);
    let mut c = d.client().await;
    let mut other = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = d.send(&mut c, &chat, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    assert_eq!(
        ids(queue_file(&d, &chat).as_ref(), "pending"),
        std::slice::from_ref(&qa)
    );
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    let qc = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(qc.len(), 1, "{notes:?}");
    assert_eq!(ids(qc.last(), "pending"), std::slice::from_ref(&qa));
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    assert_ne!(qa, qb);
    assert!(uuid_v7(&qa) && uuid_v7(&qb), "{qa} {qb}");
    let file = queue_file(&d, &chat).expect("queue.json");
    assert_eq!(file["v"], json!(1));
    assert_eq!(file["pending"][0]["spans"], a());
    assert_eq!(file["pending"][1]["spans"], b());
    assert_eq!(file["returned"], json!([]));
    assert_eq!(ids(Some(&file), "pending"), [qa.clone(), qb.clone()]);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let got = briefs6(&recs);
    let want = [
        "userMessage hi",
        "taskState running",
        "messageStarted",
        "textDelta Looking.",
        "partEnd Looking.",
        "toolCall",
        "messageEnded STOP",
        "toolResult ok ",
        "userMessage q first",
        "userMessage q second PASTE",
        "messageStarted",
        "textDelta Done.",
        "partEnd Done.",
        "messageEnded STOP",
        "taskFinished",
        "taskState finished",
    ];
    assert_eq!(got, want);
    assert_eq!(recs[8]["queueId"], json!(qa));
    assert_eq!(recs[9]["queueId"], json!(qb));
    assert_eq!(recs[8]["author"], json!("user"));
    assert_eq!(recs[9]["spans"], b());
    assert!(
        queue_file(&d, &chat).is_none(),
        "an empty queue leaves no file"
    );
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 2);
    assert_eq!(
        tail(&reqs[1], 3),
        ["user fr list", "user text first", "user text second PASTE"]
    );
    c3_all(&reqs, "t56");
    for (i, r) in d.tt.model_requests().iter().enumerate() {
        pairing(&r.body).unwrap_or_else(|e| panic!("PV {i}: {e}"));
    }
    let kinds: Vec<Value> = d.tasks(&chat).iter().map(|t| t["type"].clone()).collect();
    assert_eq!(
        kinds,
        [Value::Null, json!("finished")],
        "no new task, no continued"
    );
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    let last = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(ids(last.last(), "pending"), Vec::<String>::new());
    let mut c2 = d.client().await;
    let sub = subscribe(&mut c2, &chat, 0).await;
    assert!(sub.get("result").is_some(), "{sub}");
    let got = events_upto(&mut c2, &chat, recs.len() as u64).await;
    for e in &got {
        let seq = usize::try_from(e["seq"].as_u64().expect("seq")).expect("seq");
        assert_eq!(e["event"], as_event6(&recs[seq - 1]), "seq {seq}");
        assert!(
            e["event"].get("queueId").is_none(),
            "queueId is stored only"
        );
    }
}

fn uuid_v7(s: &str) -> bool {
    s.len() == 36
        && s.as_bytes()[14] == b'7'
        && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// T-P1.6-58, 125 (A15, Q7): Stop, a provider error, a harness stop and Quit return pending entries in order; nothing is delivered.
#[tokio::test]
async fn t58_stop_returns_queue() {
    let f = F0::new("p16t58");
    let d = start("p16t58", &Opts::default());
    let mut c = d.client().await;
    let mut other = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    let _ = pull(&mut other, Duration::from_millis(200)).await;
    assert_eq!(cancel(&mut c, &chat).await["result"], json!({}));
    settle(&d, &chat).await;
    wait_queue(&d, &chat, |q| ids(q, "returned").len() == 2).await;
    let file = queue_file(&d, &chat).expect("queue.json");
    assert_eq!(ids(Some(&file), "pending"), Vec::<String>::new());
    assert_eq!(ids(Some(&file), "returned"), [qa.clone(), qb.clone()]);
    assert_eq!(file["returned"][1]["spans"], b());
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    let qc = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(ids(qc.last(), "returned"), [qa.clone(), qb.clone()]);
    assert!(users(&d.messages(&chat)).iter().all(|(q, _)| q.is_empty()));
    let recs = d.messages(&chat);
    assert_eq!(
        briefs(&recs[recs.len() - 2..]),
        user_end(),
        "the Stop's own records"
    );
    for r in bodies(&d) {
        let s = r.to_string();
        assert!(!s.contains("\"first\"") && !s.contains("PASTE"), "{s}");
    }
}

/// T-P1.6-125 (Q7): a provider error stop returns the pending entry.
#[tokio::test]
async fn t125_error_stop_returns_queue() {
    let f = F0::new("p16t125e");
    let d = start("p16t125e", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    let mut r = Reply::sse(&[chunk(&[text("x")], None)]).with_step(1, Step::Gate(g.clone()));
    r.steps.push(Step::Fail);
    d.tt.push(r);
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        "taskState stopped transient"
    );
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
    assert!(users(&recs).iter().all(|(q, _)| q.is_empty()));
}

/// T-P1.6-125 (Q7, P1.4 V3): exhausting layer 1 returns the pending entry; re-asks never delivered it.
#[tokio::test]
async fn t125_layer1_stop_returns_queue() {
    let f = F0::new("p16t125l");
    let d = start("p16t125l", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(
        turn(&[call("no_such_tool", &json!({}))], "STOP").with_step(0, Step::Gate(g.clone())),
    );
    d.tt.push(turn(&[call("no_such_tool", &json!({}))], "STOP"));
    d.tt.push(turn(&[call("no_such_tool", &json!({}))], "STOP"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        "taskState stopped layer1RetriesExhausted"
    );
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
    assert!(users(&recs).iter().all(|(q, _)| q.is_empty()));
    for r in bodies(&d) {
        assert!(!r.to_string().contains("\"first\""));
    }
}

/// T-P1.6-121 (b), 125 (Q7, C13, P1.4 K2): the third identical failing call stops at a boundary; the pending entry is returned, not delivered.
#[tokio::test]
async fn t121_k2_stop_returns_queue() {
    let f = F0::new("p16t121k");
    let d = start("p16t121k", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let missing = json!({ "path": "missing.txt" });
    d.tt.push(turn(&[call("read_file", &missing)], "STOP"));
    d.tt.push(turn(&[call("read_file", &missing)], "STOP"));
    let g = gate();
    d.tt.push(turn(&[call("read_file", &missing)], "STOP").with_step(0, Step::Gate(g.clone())));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_until(&d, &chat, WAIT, |r| {
        r.iter().filter(|x| x["type"] == "messageStarted").count() == 3
    })
    .await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        "taskState stopped repeatedToolFailure"
    );
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
    assert!(users(&recs).iter().all(|(q, _)| q.is_empty()));
    assert_eq!(d.tt.model_requests().len(), 3);
}

/// T-P1.6-121 (a) (C13, P1.4 C5; b5 BM4 keeps one result to a tenth of it): tool results that push the history over its budget stop it with `contextLimit`; the pending entry is returned.
#[tokio::test]
async fn t121_context_limit_returns_queue() {
    let f = F0::new("p16t121c");
    std::fs::write(f.repo.join("big.txt"), "x".repeat(6_000)).expect("big file");
    let d = start(
        "p16t121c",
        &Opts::config("[context.budget_tokens]\nhistory = 400\n"),
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(
        turn(
            &vec![call("read_file", &json!({ "path": "big.txt" })); 20],
            "STOP",
        )
        .with_step(0, Step::Gate(g.clone())),
    );
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        "taskState stopped contextLimit"
    );
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
    assert!(users(&recs).iter().all(|(q, _)| q.is_empty()));
    assert_eq!(d.tt.model_requests().len(), 1);
}

/// T-P1.6-121 (c) (C13): a queued message that itself pushes the history over budget is not delivered (no model call is made); it is returned.
#[tokio::test]
async fn t121_queued_message_over_budget_returns() {
    let f = F0::new("p16t121q");
    let d = start(
        "p16t121q",
        &Opts::config("[context.budget_tokens]\nhistory = 600\n"),
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(turn(&[call("list", &json!({}))], "STOP").with_step(0, Step::Gate(g.clone())));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let big = typed(&"y".repeat(6_000));
    let qa = qid(&queue(&mut c, &chat, big).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        "taskState stopped contextLimit"
    );
    assert!(
        users(&recs).iter().all(|(q, _)| q.is_empty()),
        "C13: delivered without a model call: {:?}",
        briefs6(&recs)
    );
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
}

/// T-P1.6-58 (Quit), 125 (Q7, P1.5 T3, W17): Quit returns the pending entries; after a restart nothing runs and the subscribe shows them returned.
#[tokio::test]
async fn t58_quit_returns_queue() {
    let f = F0::new("p16t58q");
    let d = start("p16t58q", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    let (home, tt, keys, key) = stop(d).await;
    let notes = pull(&mut c, Duration::from_millis(300)).await;
    let qc = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(
        ids(qc.last(), "returned"),
        [qa.clone(), qb.clone()],
        "W17: subscribers see the returned queue before the pipe closes: {notes:?}"
    );
    let before = std::fs::read_to_string(queue_path(&home.path, &chat)).expect("queue.json");
    let file: Value = serde_json::from_str(&before).expect("json");
    assert_eq!(ids(Some(&file), "returned"), [qa.clone(), qb.clone()]);
    let requests = tt.model_requests().len();
    let d = start_on(home, tt, keys, key, &Opts::default());
    let mut c = d.client().await;
    let _ = subscribe(&mut c, &chat, 0).await;
    let notes = pull(&mut c, Duration::from_millis(500)).await;
    let qc = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(qc.len(), 1, "{notes:?}");
    assert_eq!(ids(qc.first(), "returned"), [qa, qb]);
    assert_eq!(
        std::fs::read_to_string(queue_path(d.home(), &chat)).expect("queue.json"),
        before
    );
    assert_eq!(d.tt.model_requests().len(), requests, "nothing ran");
}

/// T-P1.6-106 (in process), 107, 122 (Q1, Q4, Q6, C12, P1.4 F4, H7, P1.5 P4): queue while running; deliver at once when idle or stopped, exactly as chat.send, with no queue file write or `queueChanged`.
#[tokio::test]
async fn t106_queue_or_deliver_by_state() {
    let f = F0::new("p16t106");
    let d = start("p16t106", &Opts::default());
    let mut c = d.client().await;
    let mut other = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("one"));
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    let _ = pull(&mut other, Duration::from_millis(200)).await;
    let mut sender = d.client().await;
    d.tt.push(say("two"));
    let r = queue(&mut sender, &chat, a()).await;
    let q1 = qid(&r, true);
    let ev = d.collect(&mut sender, &chat).await;
    assert_eq!(ev[0].1["type"], "userMessage", "the sender is subscribed");
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let u = recs
        .iter()
        .rfind(|x| x["type"] == "userMessage")
        .expect("user");
    assert_eq!(u["queueId"], json!(q1));
    assert_eq!(u["author"], json!("user"));
    let opened = d
        .tasks(&chat)
        .iter()
        .filter(|t| t["type"].is_null())
        .count();
    assert_eq!(opened, 2, "idle: a new task");
    assert!(queue_file(&d, &chat).is_none(), "C12: no queue.json");
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    assert!(
        of(&notes, "chat.queueChanged", Some(&chat)).is_empty(),
        "C12: no queueChanged: {notes:?}"
    );
    let g = gate();
    d.tt.push(held_say(&g, "three"));
    let _ = d.send(&mut c, &chat, "go").await;
    wait_record_n(&d, &chat, "messageStarted", 3).await;
    let _ = cancel(&mut c, &chat).await;
    settle(&d, &chat).await;
    d.tt.push(cut_off("four"));
    let q2 = qid(&queue(&mut c, &chat, b()).await, true);
    settle(&d, &chat).await;
    let tasks = d.tasks(&chat);
    assert_eq!(
        tasks.last().expect("task")["type"],
        "continued",
        "stopped: continued"
    );
    let recs = d.messages(&chat);
    assert_eq!(
        recs.iter()
            .rfind(|x| x["type"] == "userMessage")
            .expect("u")["queueId"],
        json!(q2)
    );
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let _ = d.run(&mut c, &chat, "quota").await;
    settle(&d, &chat).await;
    d.tt.push(cut_off("five"));
    let _ = qid(&queue(&mut c, &chat, typed("after quota")).await, true);
    settle(&d, &chat).await;
    assert_eq!(d.tasks(&chat).last().expect("t")["type"], "continued");
}

async fn wait_record_n(d: &D, chat: &str, kind: &str, n: usize) {
    wait_until(d, chat, WAIT, |r| {
        r.iter().filter(|x| x["type"] == kind).count() >= n
    })
    .await;
}

/// T-P1.6-108 (Q1, P1.2 S23, P1.4 M2, H33, H38, H40): chat.queue validates like chat.send and adds nothing on a refusal.
#[tokio::test]
async fn t108_queue_validation() {
    let f = F0::new("p16t108");
    let d = start("p16t108", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "x"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    for bad in [
        json!([]),
        json!([{ "text": "", "origin": "typed" }]),
        json!([{ "text": "x", "origin": "spoken" }]),
    ] {
        let r = queue(&mut c, &chat, bad.clone()).await;
        assert_eq!(reason(&r), Some("invalidMessage"), "{bad}: {r}");
    }
    let r = queue(&mut c, "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", json!([])).await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let r = queue(&mut c, "nope", a()).await;
    assert_eq!(code(&r), Some(-32602));
    assert!(r["error"]["data"]["reason"].is_null(), "{r}");
    let r = c.call("chat.queue", json!({ "chatId": chat })).await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert!(
        queue_file(&d, &chat).is_none(),
        "no refusal queued anything"
    );
    let r = queue(
        &mut c,
        &chat,
        json!([{ "text": "x", "origin": "typed", "author": "model" }]),
    )
    .await;
    let q = qid(&r, false);
    assert_eq!(ids(queue_file(&d, &chat).as_ref(), "pending"), [q]);
    g.add_permits(1);
    settle(&d, &chat).await;
    let u = d.messages(&chat);
    let u = u.iter().rfind(|x| x["type"] == "userMessage").expect("u");
    assert_eq!(u["author"], json!("user"));
}

/// T-P1.6-108 (P1.5 T2): after an accepted replace, chat.queue answers `shuttingDown`.
#[tokio::test]
async fn t108_queue_shutting_down() {
    let f = F0::new("p16t108s");
    let d = start("p16t108s", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut q = d.client().await;
    let newer = json!({ "semver": "99.0.0", "buildId": "newer" });
    let r = c
        .try_call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer }),
        )
        .await;
    assert!(r.is_some_and(|r| r.get("result").is_some()));
    if let Some(r) = q
        .try_call("chat.queue", json!({ "chatId": chat, "spans": a() }))
        .await
    {
        assert_eq!(reason(&r), Some("shuttingDown"), "{r}");
    }
}

/// T-P1.6-109 (Q1, Q5): a run ending and a chat.queue never race: the message is recorded and sent to the model exactly once.
#[tokio::test]
async fn t109_queue_race() {
    let f = F0::new("p16t109");
    let d = start("p16t109", &Opts::default());
    let mut c = d.client().await;
    for i in 0..40u64 {
        let chat = d.create(&mut c, &f.repo).await;
        let wait = Duration::from_millis((i * 7) % 20);
        d.tt.push(say("x").with_step(1, Step::Wait(wait)));
        d.tt.push(say("y"));
        let _ = d.send(&mut c, &chat, "go").await;
        tokio::time::sleep(Duration::from_millis((i * 3) % 25)).await;
        let word = format!("race{i}");
        let r = queue(&mut c, &chat, typed(&word)).await;
        let q = r["result"]["queueId"].as_str().expect("queued").to_owned();
        settle(&d, &chat).await;
        let recs = d.messages(&chat);
        let hits: Vec<_> = users(&recs)
            .into_iter()
            .filter(|(id, _)| *id == q)
            .collect();
        assert_eq!(hits.len(), 1, "iteration {i}: {:?}", briefs6(&recs));
        assert!(queue_file(&d, &chat).is_none(), "iteration {i}");
        assert_eq!(d.meta(&chat)["state"], "idle", "iteration {i}");
        let last = bodies(&d).last().cloned().expect("request");
        assert_eq!(last.to_string().matches(&word).count(), 1, "iteration {i}");
    }
}

/// T-P1.6-110, 113 (Q1, C12): while a Stop is finishing, chat.send answers `chatBusy` and never queues; chat.queue queues and the Stop returns it.
#[tokio::test]
async fn t110_t113_stop_finishing() {
    let f = F0::new("p16t110");
    let hg = HookGate::new();
    let d = start(
        "p16t110",
        &Opts {
            hook: Some(hg.hook()),
            ..Opts::default()
        },
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(turn(
        &[call("search", &json!({ "pattern": "line" }))],
        "STOP",
    ));
    let _ = d.send(&mut c, &chat, "hi").await;
    hg.wait_hit().await;
    let r = d.send_once(&mut c, &chat, "busy?").await;
    assert_eq!(reason(&r), Some("chatBusy"), "running: {r}");
    let mut b2 = d.client().await;
    assert_eq!(cancel(&mut b2, &chat).await["result"], json!({}));
    wait_record(&d, &chat, "cancelRequested", WAIT).await;
    let r = d.send_once(&mut c, &chat, "busy?").await;
    assert_eq!(reason(&r), Some("chatBusy"), "Stop finishing: {r}");
    assert!(queue_file(&d, &chat).is_none(), "chat.send never queues");
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    hg.release();
    settle(&d, &chat).await;
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qa)
    })
    .await;
    assert!(users(&d.messages(&chat)).iter().all(|(q, _)| q.is_empty()));
}

/// T-P1.6-111 (Q1, Q4): chat.unqueue removes pending or returned entries, answers their spans, and refuses unknown, repeated or delivered ids.
#[tokio::test]
async fn t111_unqueue() {
    let f = F0::new("p16t111");
    let d = start("p16t111", &Opts::default());
    let mut c = d.client().await;
    let mut other = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    let _ = pull(&mut other, Duration::from_millis(200)).await;
    let r = unqueue(&mut c, &chat, &qa).await;
    assert_eq!(r["result"]["spans"], a(), "{r}");
    assert_eq!(
        ids(queue_file(&d, &chat).as_ref(), "pending"),
        std::slice::from_ref(&qb)
    );
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    let qc = of(&notes, "chat.queueChanged", Some(&chat));
    assert_eq!(ids(qc.last(), "pending"), std::slice::from_ref(&qb));
    assert_eq!(ids(qc.last(), "returned"), Vec::<String>::new());
    for id in [qa.as_str(), "01900000-0000-7000-8000-000000000000"] {
        let r = unqueue(&mut c, &chat, id).await;
        assert_eq!(reason(&r), Some("notQueued"), "{id}: {r}");
    }
    let r = unqueue(&mut c, "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", &qb).await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let _ = cancel(&mut c, &chat).await;
    settle(&d, &chat).await;
    wait_queue(&d, &chat, |q| {
        ids(q, "returned") == std::slice::from_ref(&qb)
    })
    .await;
    let r = unqueue(&mut c, &chat, &qb).await;
    assert_eq!(r["result"]["spans"], b(), "{r}");
    assert!(queue_file(&d, &chat).is_none());
    let g = gate();
    push_qa(&d, &g);
    let _ = d.send(&mut c, &chat, "again").await;
    wait_record_n(&d, &chat, "messageStarted", 2).await;
    let qd = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let r = unqueue(&mut c, &chat, &qd).await;
    assert_eq!(reason(&r), Some("notQueued"), "delivered: {r}");
}

/// T-P1.6-112 (Q1, Q3, Q5): chat.unqueue racing a delivery: either the spans come back and nothing is recorded, or `notQueued` and it was delivered once.
#[tokio::test]
async fn t112_unqueue_race() {
    let f = F0::new("p16t112");
    let d = start("p16t112", &Opts::default());
    let mut c = d.client().await;
    let mut u = d.client().await;
    for i in 0..20u64 {
        let chat = d.create(&mut c, &f.repo).await;
        let g = gate();
        push_qa(&d, &g);
        let _ = d.send(&mut c, &chat, "hi").await;
        wait_record(&d, &chat, "messageStarted", WAIT).await;
        let q = qid(&queue(&mut c, &chat, a()).await, false);
        g.add_permits(1);
        tokio::time::sleep(Duration::from_millis(i % 6)).await;
        let r = unqueue(&mut u, &chat, &q).await;
        settle(&d, &chat).await;
        let delivered = users(&d.messages(&chat))
            .iter()
            .filter(|(id, _)| *id == q)
            .count();
        if r.get("result").is_some() {
            assert_eq!(delivered, 0, "iteration {i}");
            assert!(
                !bodies(&d)
                    .last()
                    .expect("req")
                    .to_string()
                    .contains("\"first\"")
            );
        } else {
            assert_eq!(reason(&r), Some("notQueued"), "iteration {i}: {r}");
            assert_eq!(delivered, 1, "iteration {i}");
        }
    }
}

/// T-P1.6-114 (Q2, P1.2 R5, S21): queue.json has exactly v, pending and returned with entries in order, leaves no temp file, and an empty queue removes it.
#[tokio::test]
async fn t114_queue_file_shape() {
    let f = F0::new("p16t114");
    let d = start("p16t114", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "x"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    let file = queue_file(&d, &chat).expect("queue.json");
    let keys: Vec<&String> = file.as_object().expect("object").keys().collect();
    assert_eq!(keys.len(), 3, "{file}");
    assert_eq!(
        file,
        json!({ "v": 1, "pending": [{ "queueId": qa, "spans": a() }, { "queueId": qb, "spans": b() }], "returned": [] })
    );
    let leftovers: Vec<String> = std::fs::read_dir(d.chat_dir(&chat))
        .expect("dir")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp."))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    let _ = unqueue(&mut c, &chat, &qa).await;
    let _ = unqueue(&mut c, &chat, &qb).await;
    assert!(
        queue_file(&d, &chat).is_none(),
        "an empty queue removes the file"
    );
    g.add_permits(1);
    settle(&d, &chat).await;
}

/// T-P1.6-116 (Q2, Q5, P1.4 H31): with no client connected, queued messages are still delivered at the boundary.
#[tokio::test]
async fn t116_no_client_loses_nothing() {
    let f = F0::new("p16t116");
    let d = start("p16t116", &Opts::default());
    let g = gate();
    push_qa(&d, &g);
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let _ = qid(&queue(&mut c, &chat, a()).await, false);
    let _ = qid(&queue(&mut c, &chat, b()).await, false);
    c.close();
    g.add_permits(1);
    settle(&d, &chat).await;
    let got: Vec<String> = users(&d.messages(&chat))
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert_eq!(got, ["hi", "first", "second PASTE"]);
    assert!(queue_file(&d, &chat).is_none());
}

/// T-P1.6-118 (Q4, C16): `chat.queueChanged` goes to every connection on each change and once on subscribe, after the answer, empty lists included.
#[tokio::test]
async fn t118_queue_changed() {
    let f = F0::new("p16t118");
    let d = start("p16t118", &Opts::default());
    let mut a1 = d.client().await;
    let mut b1 = d.client().await;
    let chat = d.create(&mut a1, &f.repo).await;
    let idle = d.create(&mut a1, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "x"));
    let _ = d.send(&mut a1, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let _ = pull(&mut b1, Duration::from_millis(200)).await;
    let qa = qid(&queue(&mut a1, &chat, a()).await, false);
    let nb = pull(&mut b1, Duration::from_millis(300)).await;
    assert_eq!(of(&nb, "chat.queueChanged", Some(&chat)).len(), 1, "{nb:?}");
    let qb = qid(&queue(&mut a1, &chat, b()).await, false);
    let nb = pull(&mut b1, Duration::from_millis(300)).await;
    assert_eq!(
        ids(of(&nb, "chat.queueChanged", Some(&chat)).last(), "pending"),
        [qa.clone(), qb.clone()]
    );
    let _ = unqueue(&mut a1, &chat, &qa).await;
    let nb = pull(&mut b1, Duration::from_millis(300)).await;
    let last = of(&nb, "chat.queueChanged", Some(&chat));
    assert_eq!(last.len(), 1);
    assert_eq!(last[0]["chatId"], json!(chat));
    assert_eq!(ids(last.last(), "pending"), std::slice::from_ref(&qb));
    let mut c1 = d.client().await;
    let early = pull(&mut c1, Duration::from_millis(200)).await;
    assert!(
        of(&early, "chat.queueChanged", Some(&chat)).is_empty(),
        "nothing before subscribing"
    );
    let sub = c1
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(sub.get("result").is_some());
    let got = pull(&mut c1, Duration::from_millis(400)).await;
    let qc = of(&got, "chat.queueChanged", Some(&chat));
    assert_eq!(qc.len(), 1, "once on subscribe: {got:?}");
    assert_eq!(ids(qc.first(), "pending"), std::slice::from_ref(&qb));
    let sub = c1
        .call("chat.subscribe", json!({ "chatId": idle, "afterSeq": 0 }))
        .await;
    assert!(sub.get("result").is_some());
    let got = pull(&mut c1, Duration::from_millis(400)).await;
    let qc = of(&got, "chat.queueChanged", Some(&idle));
    assert_eq!(qc.len(), 1, "C16: sent even when empty: {got:?}");
    assert_eq!(qc[0]["pending"], json!([]));
    assert_eq!(qc[0]["returned"], json!([]));
    g.add_permits(1);
    settle(&d, &chat).await;
}

/// T-P1.6-119 (Q5, P1.4 V2, H1): a layer 1 re-ask is not a boundary; the message waits for the next tool boundary.
#[tokio::test]
async fn t119_reask_not_boundary() {
    let f = F0::new("p16t119");
    let d = start("p16t119", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(
        turn(&[call("no_such_tool", &json!({}))], "STOP").with_step(0, Step::Gate(g.clone())),
    );
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(say("ok"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let _ = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let got = briefs6(&recs);
    let reask = got.iter().position(|x| x == "layer1Reask").expect("reask");
    assert_eq!(got[reask + 1], "messageStarted", "{got:#?}");
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 3);
    assert!(
        !reqs[1].to_string().contains("\"first\""),
        "delivered at a re-ask"
    );
    assert_eq!(tail(&reqs[2], 2), ["user fr list", "user text first"]);
    c3_all(&reqs, "t119");
}

/// T-P1.6-120 (Q5, C7, C14, P1.4 T1): pending messages become the next turn at once after a waiting end, as one new run with a new task.
#[tokio::test]
async fn t120_next_turn_at_once() {
    let f = F0::new("p16t120");
    let d = start("p16t120", &Opts::default());
    let mut c = d.client().await;
    let mut other = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(
        Reply::sse(&[
            chunk(&[text("Hel")], None),
            chunk(&[text("lo")], None),
            chunk(&[], Some("STOP")),
        ])
        .with_step(1, Step::Gate(g.clone())),
    );
    d.tt.push(say("Got it."));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let _ = pull(&mut other, Duration::from_millis(200)).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    g.add_permits(1);
    wait_until(&d, &chat, LONG, |r| {
        r.iter()
            .filter(|x| x["type"] == "taskState" && x["state"] != "running")
            .count()
            == 2
    })
    .await;
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let got = briefs6(&recs);
    let at = got
        .iter()
        .position(|x| x == "taskState waiting")
        .expect("waiting");
    assert_eq!(
        got[at..at + 4],
        [
            "taskState waiting",
            "userMessage q first",
            "userMessage q second PASTE",
            "taskState running"
        ],
        "{got:#?}"
    );
    assert_eq!(recs[at + 1]["queueId"], json!(qa));
    assert_eq!(recs[at + 2]["queueId"], json!(qb));
    let tasks = d.tasks(&chat);
    assert_eq!(tasks.len(), 3, "opened, continued, finished: {tasks:?}");
    assert_eq!(
        tasks[1]["requestSeq"],
        recs[at + 1]["seq"],
        "the run start is qa"
    );
    let reqs = bodies(&d);
    assert_eq!(
        tail(&reqs[1], 3),
        [
            "model text Hello",
            "user text first",
            "user text second PASTE"
        ]
    );
    c3_all(&reqs, "t120");
    let notes = pull(&mut other, Duration::from_millis(300)).await;
    let states: Vec<(String, u64)> = of(&notes, "chat.stateChanged", Some(&chat))
        .iter()
        .map(|s| {
            (
                s["state"].as_str().unwrap_or_default().to_owned(),
                s["lastSeq"].as_u64().unwrap_or(0),
            )
        })
        .collect();
    assert_eq!(
        states.last().map(|s| s.0.as_str()),
        Some("idle"),
        "the second run ended idle: {states:?}"
    );
}

/// T-P1.6-120 (C7): the next-turn hand-over sends idle (closing `taskState`) then running (the run start), both to a connection that reads promptly.
#[tokio::test]
async fn t120_next_turn_state_changes() {
    let f = F0::new("p16t120s");
    let d = start("p16t120s", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    let g2 = gate();
    d.tt.push(say("Hello").with_step(1, Step::Gate(g.clone())));
    d.tt.push(held_say(&g2, "Got it."));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let mut watcher = d.client().await;
    let _ = pull(&mut watcher, Duration::from_millis(200)).await;
    let _ = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    wait_until(&d, &chat, WAIT, |r| {
        r.iter().filter(|x| x["type"] == "messageStarted").count() == 2
    })
    .await;
    let recs = d.messages(&chat);
    let waiting = recs
        .iter()
        .find(|x| x["type"] == "taskState" && x["state"] == "waiting")
        .expect("w")["seq"]
        .as_u64();
    let start = recs.iter().find(|x| x["queueId"].is_string()).expect("q")["seq"].as_u64();
    let notes = pull(&mut watcher, Duration::from_millis(300)).await;
    let states: Vec<(String, Option<u64>)> = of(&notes, "chat.stateChanged", Some(&chat))
        .iter()
        .map(|s| {
            (
                s["state"].as_str().unwrap_or_default().to_owned(),
                s["lastSeq"].as_u64(),
            )
        })
        .collect();
    assert!(
        states.contains(&("idle".to_owned(), waiting)),
        "C7: idle at the closing taskState: {states:?}"
    );
    assert_eq!(
        states.last(),
        Some(&("running".to_owned(), start)),
        "C7: running at the run start: {states:?}"
    );
    g2.add_permits(1);
    settle(&d, &chat).await;
}

/// T-P1.6-123 (Q5, P1.5 C3): deliveries at two boundaries, each message its own content, C3 throughout.
#[tokio::test]
async fn t123_two_boundaries() {
    let f = F0::new("p16t123");
    let d = start("p16t123", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g1 = gate();
    let g2 = gate();
    d.tt.push(turn(&[call("list", &json!({}))], "STOP").with_step(0, Step::Gate(g1.clone())));
    d.tt.push(turn(&[call("list", &json!({}))], "STOP").with_step(0, Step::Gate(g2.clone())));
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(say("end"));
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let _ = qid(&queue(&mut c, &chat, typed("A")).await, false);
    g1.add_permits(1);
    wait_record_n(&d, &chat, "messageStarted", 2).await;
    let _ = qid(&queue(&mut c, &chat, typed("B")).await, false);
    let _ = qid(&queue(&mut c, &chat, typed("C")).await, false);
    g2.add_permits(1);
    settle(&d, &chat).await;
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 4);
    assert_eq!(tail(&reqs[1], 2), ["user fr list", "user text A"]);
    assert_eq!(
        tail(&reqs[2], 3),
        ["user fr list", "user text B", "user text C"]
    );
    c3_all(&reqs, "t123");
    for (i, r) in d.tt.model_requests().iter().enumerate() {
        pairing(&r.body).unwrap_or_else(|e| panic!("PV {i}: {e}"));
    }
    assert_eq!(
        d.tasks(&chat)
            .iter()
            .filter(|t| t["type"].is_null())
            .count(),
        1
    );
    let owner = d.tasks(&chat)[0]["taskId"].clone();
    assert!(meter_of(&d, &chat).iter().all(|m| m["owner"] == owner));
}

/// T-P1.6-126 (Q7, Q1): two clients restoring returned entries: each entry goes to exactly one of them.
#[tokio::test]
async fn t126_two_clients_restore() {
    let f = F0::new("p16t126");
    let d = start("p16t126", &Opts::default());
    let mut x = d.client().await;
    let mut y = d.client().await;
    let chat = d.create(&mut x, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let _ = d.send(&mut x, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut x, &chat, a()).await, false);
    let qb = qid(&queue(&mut x, &chat, b()).await, false);
    let _ = cancel(&mut x, &chat).await;
    settle(&d, &chat).await;
    wait_queue(&d, &chat, |q| ids(q, "returned").len() == 2).await;
    let r1 = unqueue(&mut x, &chat, &qa).await;
    let r2 = unqueue(&mut y, &chat, &qa).await;
    let r3 = unqueue(&mut y, &chat, &qb).await;
    let r4 = unqueue(&mut x, &chat, &qb).await;
    assert_eq!(r1["result"]["spans"], a());
    assert_eq!(reason(&r2), Some("notQueued"));
    assert_eq!(r3["result"]["spans"], b());
    assert_eq!(reason(&r4), Some("notQueued"));
    assert!(queue_file(&d, &chat).is_none());
}
