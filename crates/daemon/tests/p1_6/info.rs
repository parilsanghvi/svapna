//! I4 to I9 in process: usage.totals, `chat.toolResult`, `provider.hasKey`, `chat.stateChanged`, the wider chat.resume, protocol 3, and the outbox's latest-only rule (T-P1.6-74 to 86, 88, 105).

use std::time::Duration;

use serde_json::{Value, json};

use crate::h6::*;

// An upper bound for waits that end early; every run start now also waits for the workspace check (P2.2 W1, N2).
const WAIT: Duration = Duration::from_secs(60);

fn usage_of(notes: &[Value]) -> Vec<Value> {
    of(notes, "usage.totals", None)
}

/// The next `usage.totals`, however late it comes, and those that follow it within `wait`.
async fn usages(c: &mut Client, wait: Duration) -> Vec<Value> {
    let mut got = Vec::new();
    while got.is_empty() {
        got = usage_of(&[c.next_note(WAIT).await.expect("usage.totals")]);
    }
    got.extend(usage_of(&pull(c, wait).await));
    got
}

/// T-P1.6-74 (I4, P1.2 U1): usage.totals follows a successful hello with today's totals for every configured provider; a -32003 connection gets none.
#[tokio::test]
async fn t74_usage_after_hello() {
    let f = F0::new("p16t74");
    let d = start("p16t74", &Opts::default());
    let mut c = d.client().await;
    let u = usages(&mut c, Duration::from_millis(300)).await;
    assert_eq!(u.len(), 1, "{u:?}");
    let day = u[0]["day"].as_str().expect("day").to_owned();
    assert_eq!(day.len(), 10, "{day}");
    assert_eq!(
        u[0]["providers"],
        json!([{ "provider": "gemini", "calls": 0, "inputTokens": 0, "cachedInputTokens": 0, "outputTokens": 0 }])
    );
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("one"));
    let _ = d.run(&mut c, &chat, "a").await;
    d.tt.push(say("two"));
    let _ = d.run(&mut c, &chat, "b").await;
    settle(&d, &chat).await;
    let mut c2 = d.client().await;
    let u = usages(&mut c2, Duration::from_millis(300)).await;
    // P2.2 W1 makes runs slower to start, so a push kicked by the last model call can land just after the hello push.
    assert!(u.len() <= 2, "{u:?}");
    let u = &u[u.len() - 1..];
    assert_eq!(u[0]["day"], json!(day));
    let p = &u[0]["providers"][0];
    assert_eq!(
        (
            p["calls"].as_u64(),
            p["inputTokens"].as_u64(),
            p["outputTokens"].as_u64()
        ),
        (Some(2), Some(20), Some(10)),
        "{p}"
    );
    let keys: Vec<&String> = p.as_object().expect("o").keys().collect();
    assert_eq!(keys.len(), 5, "nothing else about the key or attempts: {p}");
    let mut raw =
        Client::open(&svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe")).await;
    let token = std::fs::read_to_string(d.home().join("daemon").join("token")).expect("token");
    let r = raw
        .call(
            "daemon.hello",
            json!({ "protocolVersion": 2, "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") }, "token": token.trim() }),
        )
        .await;
    assert_eq!(code(&r), Some(-32003), "{r}");
    // P1.6 I9 raised it to 3; P2.2 PR1 to 4; P2.4 PR1 to 5; P2.5 PR1 to 6; P2.8 to 7; the handoff note (CH5) to 8; A3 PR3 to 9; O1 to 10; M4 PR1 to 11; UI-2 to 12; issue 302 to 13; AO3 to 14; issue 304 to 15; V2.5 D3 to 16; the catch-up to 17; V2.5 D9 to 18; V2.5 D5 to 19; V2.5 D10a to 20; V2.5 D10b to 21; V2.6 MCP5 to 22; b2 to 23; #307 to 24; b4 to 25; b7 to 26; b5 to 27; V2.6 MCP6 to 28.
    assert_eq!(r["error"]["data"]["protocolVersion"], json!(28), "I9: {r}");
    let after = pull(&mut raw, Duration::from_millis(300)).await;
    assert!(usage_of(&after).is_empty(), "{after:?}");
}

/// T-P1.6-75 (I4, C8): on the injected clock, a burst of ten calls sends one push during the burst and one final push with the last totals a second later, to every connection.
#[tokio::test]
async fn t75_usage_throttled() {
    let f = F0::new("p16t75");
    let clock = ManualClock::default();
    let d = start("p16t75", &Opts::clock(&clock));
    let mut c = d.client().await;
    let mut w = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let hello = usages(&mut w, Duration::from_millis(200)).await;
    assert_eq!(hello.len(), 1, "the hello push: {hello:?}");
    for _ in 0..9 {
        d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    }
    d.tt.push(say("done"));
    let _ = d.run(&mut c, &chat, "go").await;
    settle(&d, &chat).await;
    let during = usages(&mut w, Duration::from_millis(400)).await;
    assert_eq!(
        during.len(),
        1,
        "one push while the clock stands still: {during:?}"
    );
    clock.advance(Duration::from_millis(1_000));
    let after = usages(&mut w, Duration::from_millis(400)).await;
    assert_eq!(after.len(), 1, "the final push: {after:?}");
    let p = &after[0]["providers"][0];
    assert_eq!(p["calls"], json!(10), "{p}");
    assert_eq!(p["inputTokens"], json!(100));
    assert_eq!(p["outputTokens"], json!(50));
    clock.advance(Duration::from_millis(1_500));
    let quiet = usage_of(&pull(&mut w, Duration::from_millis(300)).await);
    assert!(quiet.is_empty(), "nothing changed: {quiet:?}");
    let other = usage_of(&pull(&mut c, Duration::from_millis(300)).await);
    assert_eq!(
        other.last().map(|u| u["providers"][0]["calls"].clone()),
        Some(json!(10))
    );
}

/// T-P1.6-76 (I4, C8): the midnight push fires on the injected clock with no call, listing every provider (here with zeros). The day roll-over itself is not drivable: the store's clock in `TestDaemon` is the system clock.
#[tokio::test]
async fn t76_usage_midnight_timer() {
    let clock = ManualClock::default();
    let d = start("p16t76", &Opts::clock(&clock));
    let mut w = d.client().await;
    let hello = usages(&mut w, Duration::from_millis(200)).await;
    assert_eq!(hello.len(), 1, "the hello push: {hello:?}");
    clock.advance(Duration::from_hours(25));
    let got = usages(&mut w, Duration::from_millis(500)).await;
    assert_eq!(got.len(), 1, "a midnight push: {got:?}");
    assert_eq!(got[0]["providers"][0]["provider"], json!("gemini"));
    assert_eq!(got[0]["providers"][0]["calls"], json!(0));
}

/// T-P1.6-78 (I5, P1.4 G1): `chat.toolResult` answers exactly the stored model copy of ok, error and `notRun` results.
#[tokio::test]
async fn t78_tool_result_copies() {
    let f = F0::new("p16t78");
    let d = start("p16t78", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(turn(
        &[
            call("list", &json!({})),
            call("read_file", &json!({ "path": "missing.txt" })),
        ],
        "STOP",
    ));
    d.tt.push(turn(
        &[call("list", &json!({})), call("no_such_tool", &json!({}))],
        "STOP",
    ));
    d.tt.push(say("ok"));
    let _ = d.run(&mut c, &chat, "go").await;
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let results: Vec<&Value> = recs.iter().filter(|r| r["type"] == "toolResult").collect();
    let outcomes: Vec<&str> = results
        .iter()
        .filter_map(|r| r["outcome"].as_str())
        .collect();
    assert!(
        outcomes.contains(&"ok") && outcomes.contains(&"error") && outcomes.contains(&"notRun"),
        "{outcomes:?}"
    );
    for r in results {
        let a = c
            .call(
                "chat.toolResult",
                json!({ "chatId": chat, "seq": r["seq"] }),
            )
            .await;
        assert_eq!(
            a["result"],
            json!({ "modelCopy": r["modelCopy"] }),
            "seq {}",
            r["seq"]
        );
    }
}

/// T-P1.6-79 (I5, C9, P1.4 H33, H40): not a tool result, unknown chat, malformed id and out-of-range seqs.
#[tokio::test]
async fn t79_tool_result_errors() {
    let f = F0::new("p16t79");
    let d = start("p16t79", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(turn(&[text("Looking."), call("list", &json!({}))], "STOP"));
    d.tt.push(say("ok"));
    let _ = d.run(&mut c, &chat, "go").await;
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let seq_of = |t: &str| recs.iter().find(|r| r["type"] == t).expect(t)["seq"].clone();
    for s in [
        seq_of("textDelta"),
        seq_of("userMessage"),
        json!(recs.len() + 5),
    ] {
        let r = c
            .call("chat.toolResult", json!({ "chatId": chat, "seq": s }))
            .await;
        assert_eq!(reason(&r), Some("notToolResult"), "seq {s}: {r}");
    }
    for params in [
        json!({ "chatId": chat, "seq": 0 }),
        json!({ "chatId": chat, "seq": -1 }),
        json!({ "chatId": chat }),
        json!({ "chatId": "nope", "seq": 1 }),
    ] {
        let r = c.call("chat.toolResult", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params}: {r}");
        assert!(r["error"]["data"]["reason"].is_null(), "{params}: {r}");
    }
    let r = c
        .call(
            "chat.toolResult",
            json!({ "chatId": "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "seq": 1 }),
        )
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
}

/// T-P1.6-80 (I5): a lookup on a running chat answers and leaves its events in order.
#[tokio::test]
async fn t80_tool_result_while_running() {
    let f = F0::new("p16t80");
    let d = start("p16t80", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(held_say(&g, "later"));
    let _ = d.send(&mut c, &chat, "go").await;
    wait_until(&d, &chat, WAIT, |r| {
        r.iter().filter(|x| x["type"] == "messageStarted").count() == 2
    })
    .await;
    let recs = d.messages(&chat);
    let tr = recs.iter().find(|r| r["type"] == "toolResult").expect("tr");
    let mut other = d.client().await;
    let a = other
        .call(
            "chat.toolResult",
            json!({ "chatId": chat, "seq": tr["seq"] }),
        )
        .await;
    assert_eq!(a["result"]["modelCopy"], tr["modelCopy"]);
    g.add_permits(1);
    let ev = d.collect(&mut c, &chat).await;
    let seqs: Vec<u64> = ev.iter().map(|(s, _)| *s).collect();
    assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "{seqs:?}");
}

/// T-P1.6-81 (I6, C10, P1.3 V17): `provider.hasKey` follows the store and answers only `hasKey`; other providers and missing params are -32602.
#[tokio::test]
async fn t81_has_key() {
    let d = D::start("p16t81");
    let mut c = d.client().await;
    let r = c
        .call("provider.hasKey", json!({ "provider": "gemini" }))
        .await;
    assert_eq!(r["result"], json!({ "hasKey": false }), "{r}");
    let r = c
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": d.key }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    let r = c
        .call("provider.hasKey", json!({ "provider": "gemini" }))
        .await;
    assert_eq!(r["result"], json!({ "hasKey": true }), "{r}");
    for p in [json!({ "provider": "openai" }), json!({})] {
        let r = c.call("provider.hasKey", p.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{p}: {r}");
    }
    sweep(d.still_home(), &d.key, &d.tt.requests());
}

async fn watch_states(d: &D, chat: &str, run: impl std::future::Future<Output = ()>) -> Vec<Value> {
    let mut w = d.client().await;
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    let watched = chat.to_owned();
    let reader =
        tokio::spawn(
            async move { pull_until_settled(&mut w, &watched, Duration::from_secs(60)).await },
        );
    run.await;
    let notes = reader.await.expect("reader");
    of(&notes, "chat.stateChanged", Some(chat))
}

fn state_pairs(states: &[Value]) -> Vec<(String, u64)> {
    states
        .iter()
        .map(|s| {
            (
                s["state"].as_str().unwrap_or_default().to_owned(),
                s["lastSeq"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

/// T-P1.6-82, 84 (a) (I7, C7, P1.5 M2): `chat.stateChanged` reaches a connection that never subscribed, with the run start's seq for running and the final record's seq for the end; params are exactly `chatId`, state, `lastSeq`, since P2.4 A2 `pendingAsk`, since sidebar T2 `lastActivityAt`, and since PR 144's review `title` (the first message is stored before running).
#[tokio::test]
async fn t82_state_changed() {
    let f = F0::new("p16t82");
    let d = start("p16t82", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("one"));
    let states = watch_states(&d, &chat, async {
        let mut c = d.client().await;
        let _ = d.run(&mut c, &chat, "hi").await;
        settle(&d, &chat).await;
    })
    .await;
    let recs = d.messages(&chat);
    assert_eq!(
        state_pairs(&states),
        [
            ("running".to_owned(), 1),
            ("idle".to_owned(), recs.len() as u64)
        ],
        "{states:?}"
    );
    for s in &states {
        let mut keys: Vec<&String> = s.as_object().expect("o").keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "chatId",
                "lastActivityAt",
                "lastSeq",
                "pendingAsk",
                "state",
                "title"
            ],
            "{s}"
        );
        assert_eq!(s["title"], "hi", "{s}");
        assert_eq!(s["pendingAsk"], false, "P2.4 A2: {s}");
    }
    let list = c.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .expect("chats")
        .iter()
        .find(|x| x["chatId"] == chat)
        .cloned()
        .expect("chat");
    assert_eq!(info["lastSeq"], json!(recs.len()));
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let before = recs.len() as u64;
    let states = watch_states(&d, &chat, async {
        let mut c = d.client().await;
        let _ = d.run(&mut c, &chat, "quota").await;
        settle(&d, &chat).await;
    })
    .await;
    let n = d.messages(&chat).len() as u64;
    assert_eq!(
        state_pairs(&states),
        [
            ("running".to_owned(), before + 1),
            ("stopped".to_owned(), n)
        ]
    );
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let states = watch_states(&d, &chat, async {
        let mut c = d.client().await;
        let _ = d.send(&mut c, &chat, "continue").await;
        wait_record_after(&d, &chat, n).await;
        let _ = cancel(&mut c, &chat).await;
        settle(&d, &chat).await;
    })
    .await;
    let m = d.messages(&chat).len() as u64;
    assert_eq!(
        state_pairs(&states),
        [("running".to_owned(), n + 1), ("stopped".to_owned(), m)]
    );
}

async fn wait_record_after(d: &D, chat: &str, n: u64) {
    wait_until(d, chat, WAIT, |r| {
        r.iter()
            .skip(usize::try_from(n).unwrap_or(0))
            .any(|x| x["type"] == "messageStarted")
    })
    .await;
}

async fn stopped_chat(
    d: &D,
    c: &mut Client,
    f: &F0,
    replies: Vec<Reply>,
    reason_want: &str,
) -> String {
    let chat = d.create(c, &f.repo).await;
    for r in replies {
        d.tt.push(r);
    }
    let _ = d.run(c, &chat, "hi").await;
    settle(d, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        brief(recs.last().expect("last")),
        format!("taskState stopped {reason_want}"),
        "{:#?}",
        briefs6(&recs)
    );
    chat
}

async fn resume_ok(d: &D, c: &mut Client, chat: &str) {
    let before = d.messages(chat).len();
    let reqs_before = bodies(d).len();
    let task = d
        .messages(chat)
        .iter()
        .rfind(|r| r["type"] == "taskState")
        .expect("ts")["taskId"]
        .clone();
    d.tt.push(say("ok"));
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert_eq!(r["result"], json!({ "taskId": task }), "{chat}: {r}");
    settle(d, chat).await;
    let recs = d.messages(chat);
    let added = &recs[before..];
    assert_eq!(added[0]["type"], "resumed", "{:?}", briefs6(added));
    assert_eq!(added[0]["cause"], json!("providerError"));
    assert_eq!(added[0]["taskId"], task);
    assert_eq!(brief(&added[1]), "taskState running");
    assert_eq!(added[2]["type"], "harnessNote");
    assert_eq!(added[2]["text"], json!(PE_NOTE));
    assert_eq!(brief(recs.last().expect("l")), "taskState finished");
    let mirror = d.tasks(chat);
    let m = mirror.iter().rfind(|t| t["type"] != "finished");
    let m = m.expect("mirror");
    assert_eq!(
        (m["type"].as_str(), m["cause"].as_str()),
        (Some("resumed"), Some("providerError")),
        "{m}"
    );
    let reqs = bodies(d);
    let last = reqs.last().expect("req");
    assert_eq!(last_text(last), ("user".to_owned(), PE_NOTE.to_owned()));
    if reqs_before > 0 {
        c3(&reqs[reqs_before - 1], last, chat);
    }
}

/// T-P1.6-85 (I8, C11, P1.4 L7, P1.5 W4, W5, W21): chat.resume is accepted after each provider-error stop and runs with the provider-error note.
#[tokio::test]
async fn t85_resume_after_provider_errors() {
    let f = F0::new("p16t85");
    let d = start("p16t85", &Opts::default());
    let mut c = d.client().await;
    let cases: Vec<(Vec<Reply>, &str)> = vec![
        (
            vec![Reply::fixture("synthetic-429-per-day")],
            "quotaExhausted",
        ),
        ((0..5).map(|_| quick_503()).collect(), "transient"),
        ((0..5).map(|_| quick_429("0s")).collect(), "rateLimited"),
        (
            vec![Reply::error(
                404,
                &json!({ "error": { "code": 404, "message": "no model", "status": "NOT_FOUND" } }),
            )],
            "modelNotFound",
        ),
        (
            vec![Reply::error(
                400,
                &json!({ "error": { "code": 400, "message": "bad", "status": "INVALID_ARGUMENT" } }),
            )],
            "invalidRequest",
        ),
        (
            vec![Reply::sse(&[chunk(&[text("x")], Some("SAFETY"))])],
            "blocked",
        ),
    ];
    for (replies, want) in cases {
        let chat = stopped_chat(&d, &mut c, &f, replies, want).await;
        resume_ok(&d, &mut c, &chat).await;
    }
    let chat = d.create(&mut c, &f.repo).await;
    let mut r = Reply::sse(&[chunk(&[call("list", &json!({}))], None)]);
    r.steps.push(Step::Fail);
    d.tt.push(r);
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    resume_ok(&d, &mut c, &chat).await;
    let last = bodies(&d).last().cloned().expect("req");
    assert_eq!(
        tail(&last, 2)[0],
        "user fr list",
        "two consecutive user contents (W5)"
    );
}

/// T-P1.6-85 (`authFailed`), 24/25 daemon side (I8, S8): a missing key stops `authFailed`; after `setKey`, chat.resume continues it.
#[tokio::test]
async fn t85_resume_after_auth_failed() {
    let f = F0::new("p16t85a");
    let d = D::start("p16t85a");
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    assert_eq!(
        brief(d.messages(&chat).last().expect("l")),
        "taskState stopped authFailed"
    );
    assert!(d.tt.model_requests().is_empty());
    let r = c
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": d.key }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    resume_ok(&d, &mut c, &chat).await;
}

/// T-P1.6-86 (I8, P1.5 R3, W10): chat.resume stays refused after a user stop, harness stops, on idle and running chats, and for unknown ids; nothing runs.
#[tokio::test]
async fn t86_resume_refused() {
    let f = F0::new("p16t86");
    std::fs::write(f.repo.join("big.txt"), "x".repeat(6_000)).expect("big");
    let d = start(
        "p16t86",
        &Opts::config("[context.budget_tokens]\nhistory = 400\n"),
    );
    let mut c = d.client().await;
    let mut chats = Vec::new();
    let idle = d.create(&mut c, &f.repo).await;
    chats.push(idle);
    let l1 = stopped_chat(
        &d,
        &mut c,
        &f,
        (0..3)
            .map(|_| turn(&[call("no_such_tool", &json!({}))], "STOP"))
            .collect(),
        "layer1RetriesExhausted",
    )
    .await;
    chats.push(l1);
    let missing = json!({ "path": "missing.txt" });
    let k2 = stopped_chat(
        &d,
        &mut c,
        &f,
        (0..3)
            .map(|_| turn(&[call("read_file", &missing)], "STOP"))
            .collect(),
        "repeatedToolFailure",
    )
    .await;
    chats.push(k2);
    let cl = stopped_chat(
        &d,
        &mut c,
        &f,
        vec![turn(
            &[call("read_file", &json!({ "path": "big.txt" }))],
            "STOP",
        )],
        "contextLimit",
    )
    .await;
    chats.push(cl);
    let us = d.create(&mut c, &f.repo).await;
    let g = gate();
    d.tt.push(held_say(&g, "never"));
    let _ = d.send(&mut c, &us, "hi").await;
    wait_record(&d, &us, "messageStarted", WAIT).await;
    let _ = cancel(&mut c, &us).await;
    settle(&d, &us).await;
    chats.push(us);
    let running = d.create(&mut c, &f.repo).await;
    let g2 = gate();
    d.tt.push(held_say(&g2, "never"));
    let _ = d.send(&mut c, &running, "hold").await;
    wait_record(&d, &running, "messageStarted", WAIT).await;
    chats.push(running.clone());
    let requests = d.tt.requests().len();
    for chat in &chats {
        let before = d.messages(chat);
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&r), Some("notResumable"), "{chat}: {r}");
        assert_eq!(d.messages(chat), before);
    }
    let r = c
        .call(
            "chat.resume",
            json!({ "chatId": "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b" }),
        )
        .await;
    assert_eq!(reason(&r), Some("unknownChat"));
    assert_eq!(d.tt.requests().len(), requests, "a refused resume ran");
    let _ = cancel(&mut c, &running).await;
}

/// T-P1.6-105 (A3, P1.5 P5, W12): a connection that stops reading keeps a bounded outbox; state notifications coalesce and the latest values arrive.
#[tokio::test]
async fn t105_outbox_latest_only() {
    let f = F0::new("p16t105");
    let d = start("p16t105", &Opts::default());
    let mut c = d.client().await;
    let mut lazy = d.client().await;
    let _ = pull(&mut lazy, Duration::from_millis(100)).await;
    let chats = [
        d.create(&mut c, &f.repo).await,
        d.create(&mut c, &f.repo).await,
        d.create(&mut c, &f.repo).await,
    ];
    for i in 0..30 {
        let chat = &chats[i % 3];
        d.tt.push(say("x"));
        let _ = d.run(&mut c, chat, "go").await;
        settle(&d, chat).await;
    }
    for (conn, events, _) in d.daemon.outbox_high_water() {
        assert!(events <= 1_000 + 7, "connection {conn} queued {events}");
    }
    let notes = pull(&mut lazy, Duration::from_millis(1_800)).await;
    assert_eq!(
        of(&notes, "chat.subscriptionEnded", None),
        Vec::<Value>::new()
    );
    for chat in &chats {
        let last = of(&notes, "chat.stateChanged", Some(chat))
            .last()
            .cloned()
            .expect("state");
        assert_eq!(last["state"], json!("idle"));
        assert_eq!(last["lastSeq"], json!(d.messages(chat).len()));
    }
    let u = usage_of(&notes);
    assert_eq!(u.last().expect("usage")["providers"][0]["calls"], json!(30));
}
