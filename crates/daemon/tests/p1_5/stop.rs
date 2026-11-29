//! Stop (P1.5-A1, S1 to S5): T-P1.5-01 to 12.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

/// Cancels `chat` from `b` and reads `a`'s events until the run's stopped
/// `taskState`: the time from the cancel to it, and the events.
async fn timed_cancel(
    d: &D,
    a: &mut Client,
    b: &mut Client,
    chat: &str,
) -> (Duration, Vec<(u64, Value)>) {
    let t0 = Instant::now();
    let r = cancel(b, chat).await;
    assert_eq!(r["result"], json!({}), "chat.cancel: {r}");
    assert!(
        t0.elapsed() < Duration::from_secs(1),
        "S1: the answer took {:?}",
        t0.elapsed()
    );
    let ev = d.collect(a, chat).await;
    let took = t0.elapsed();
    (took, ev)
}

/// The records after the last `messageStarted`.
fn after_started(recs: &[Value]) -> Vec<String> {
    let at = recs
        .iter()
        .rposition(|r| r["type"] == "messageStarted")
        .expect("messageStarted");
    briefs(&recs[at + 1..])
}

/// S3, S4 end: `error userStopped`, `taskState stopped userStopped`.
fn stop_end() -> [String; 2] {
    [
        format!("error userStopped {USER_STOPPED}"),
        "taskState stopped userStopped".to_owned(),
    ]
}

/// S5, P1.4 F4, H7, N6, C3: the next `chat.send` continues the stopped
/// task with a history Gemini accepts.
async fn continue_after_stop(d: &D, c: &mut Client, chat: &str, label: &str) {
    let task = d
        .messages(chat)
        .iter()
        .rev()
        .find(|r| r["type"] == "taskState")
        .and_then(|r| r["taskId"].as_str().map(str::to_owned))
        .expect("task");
    let before = bodies(d);
    d.tt.push(say("ok"));
    let r = d.send(c, chat, "go on").await;
    assert_eq!(
        r["result"]["taskId"],
        json!(task),
        "{label}: F4 continues the task: {r}"
    );
    let ev = d.collect(c, chat).await;
    grammar(&ev);
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
    let last_task = d.tasks(chat).last().cloned().expect("tasks");
    assert_eq!(last_task["type"], "continued", "{label}: H7: {last_task}");
    assert_eq!(last_task["taskId"], json!(task));
    let after = bodies(d);
    assert_eq!(after.len(), before.len() + 1, "{label}");
    for (i, b) in after.iter().enumerate() {
        pairing(b).unwrap_or_else(|e| panic!("{label}: PV: request {i}: {e}\n{b}"));
    }
    if let Some(prev) = before.last() {
        c3(prev, &after[after.len() - 1], label);
    }
    let (role, text) = last_text(&after[after.len() - 1]);
    assert_eq!((role.as_str(), text.as_str()), ("user", "go on"), "{label}");
    assert_eq!(d.meta(chat)["state"], "idle");
    d.check_all(chat, &ev);
}

/// T-P1.5-01, 10: Stop while the model streams slowly; the pending delta,
/// a `partEnd` with the text so far, `interruptedByUser`, the Stop records
/// and a meter row; then the task continues.
#[tokio::test]
async fn t01_stop_while_streaming() {
    let f = F0::new("p15t01");
    let clock = ManualClock::default();
    let d = start("p15t01", &Opts::clock(&clock));
    d.tt.push(
        Reply::sse(&[chunk(&[text("Hel")], None), chunk(&[text("lo")], None)])
            .with_step(2, Step::Gate(gate())),
    );
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let r = d.send(&mut a, &chat, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    wait_record(&d, &chat, "messageStarted", Duration::from_secs(5)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        !d.messages(&chat).iter().any(|r| r["type"] == "textDelta"),
        "the delta was stored before its window closed"
    );
    let (took, ev) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(
        took < Duration::from_secs(1),
        "S2: the run took {took:?} to stop"
    );
    grammar(&ev);
    let recs = d.messages(&chat);
    let mut got = after_started(&recs);
    // W1: `cancelRequested` is stored first; the pending delta may be
    // flushed just before or just after it (both satisfy S3).
    let at = got
        .iter()
        .position(|t| t == "cancelRequested")
        .expect("W1: cancelRequested");
    got.remove(at);
    let mut want = vec![
        "textDelta Hello".to_owned(),
        "partEnd Hello".to_owned(),
        "messageEnded interruptedByUser".to_owned(),
    ];
    want.extend(stop_end());
    assert_eq!(got, want, "S3, S4: {recs:#?}");
    assert!(
        at <= 1,
        "cancelRequested came after the Stop's records: {recs:#?}"
    );
    let cr = recs
        .iter()
        .find(|r| r["type"] == "cancelRequested")
        .expect("cr");
    assert_eq!(
        cr["taskId"], ev[1].1["taskId"],
        "W1: cancelRequested names the task"
    );
    assert_eq!(d.meta(&chat)["state"], "stopped", "M2");
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 1, "L5: {rows:#?}");
    let row = &rows[0];
    assert_eq!(row["attempts"], 1);
    assert_eq!(row["calls"], 1);
    assert!(
        row["inputTokens"].is_null() && row["outputTokens"].is_null(),
        "{row}"
    );
    assert!(row["cachedInputTokens"].is_null(), "C1: {row}");
    assert_eq!(row["tokensComplete"], false);
    let calls: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|l| l["type"] == "modelCall")
        .collect();
    assert_eq!(calls.len(), 1, "L6");
    assert_eq!(d.tt.model_requests().len(), 1);
    d.check_all(&chat, &ev);
    continue_after_stop(&d, &mut a, &chat, "t01").await;
}

/// T-P1.5-02: a Stop after a chunk that carried usage keeps that usage in
/// the meter row.
#[tokio::test]
async fn t02_stop_keeps_partial_usage() {
    let f = F0::new("p15t02");
    let d = start("p15t02", &Opts::default());
    let mut first = chunk(&[text("abc")], None);
    first["usageMetadata"] =
        json!({ "promptTokenCount": 40, "candidatesTokenCount": 3, "totalTokenCount": 43 });
    d.tt.push(Reply::sse(&[first]).with_step(1, Step::Gate(gate())));
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    wait_record(&d, &chat, "textDelta", Duration::from_secs(5)).await;
    let (took, _) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(took < Duration::from_secs(1), "{took:?}");
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert_eq!(rows[0]["inputTokens"], 40);
    assert_eq!(rows[0]["outputTokens"], 3);
    assert_eq!(rows[0]["tokensComplete"], false);
    assert_eq!(rows[0]["attempts"], 1);
}

/// T-P1.5-03, 10: Stop before the first byte: no part; the empty message
/// is kept and left out of the next request (G2).
///
/// Found bug B1 at 93ee903 (no `messageStarted` until the first stream
/// event; P1.4 M7, H3, S3, L5 with W8); fixed in 6e2610b.
#[tokio::test]
async fn t03_stop_before_first_byte() {
    let f = F0::new("p15t03");
    let d = start("p15t03", &Opts::default());
    d.tt.push(Reply {
        status: 200,
        headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
        steps: vec![Step::Gate(gate())],
    });
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    wait_record(&d, &chat, "taskState", Duration::from_secs(5)).await;
    let deadline = Instant::now() + Duration::from_secs(5);
    while d.tt.model_requests().is_empty() {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        d.messages(&chat)
            .iter()
            .any(|r| r["type"] == "messageStarted"),
        "M7, H3: the request was sent but no messageStarted is stored: {:#?}",
        d.messages(&chat)
    );
    let (took, ev) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(took < Duration::from_secs(1), "{took:?}");
    grammar(&ev);
    let mut want = vec![
        "cancelRequested".to_owned(),
        "messageEnded interruptedByUser".to_owned(),
    ];
    want.extend(stop_end());
    assert_eq!(after_started(&d.messages(&chat)), want);
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["attempts"], 1);
    continue_after_stop(&d, &mut a, &chat, "t03").await;
    let last = bodies(&d).pop().expect("request");
    let roles: Vec<&str> = last["contents"]
        .as_array()
        .expect("contents")
        .iter()
        .map(|c| c["role"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        roles,
        ["user", "user"],
        "G2, W5: the empty message is left out"
    );
}

/// T-P1.5-04, 10: Stop during a back-off wait, the clock frozen: the retry
/// is never sent.
#[tokio::test]
async fn t04_stop_during_backoff() {
    let f = F0::new("p15t04");
    let clock = ManualClock::default();
    let d = start("p15t04", &Opts::clock(&clock));
    d.tt.push(quick_429("30s"));
    d.tt.push(say("never"));
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    let retrying = wait_record(&d, &chat, "retrying", Duration::from_secs(5)).await;
    assert_eq!(retrying["attempt"], 2);
    let (took, ev) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(took < Duration::from_secs(1), "S2: {took:?}");
    grammar(&ev);
    let recs = d.messages(&chat);
    let at = recs
        .iter()
        .position(|r| r["type"] == "retrying")
        .expect("retrying");
    let mut want = vec![
        "cancelRequested".to_owned(),
        "messageEnded interruptedByUser".to_owned(),
    ];
    want.extend(stop_end());
    assert_eq!(briefs(&recs[at + 1..]), want);
    clock.advance(Duration::from_secs(120));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        d.tt.model_requests().len(),
        1,
        "the retry was sent after the Stop"
    );
    assert_eq!(
        d.messages(&chat).len(),
        recs.len(),
        "a record was added after the Stop"
    );
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["attempts"], 1);
    assert_eq!(rows[0]["tokensComplete"], false);
    clock.advance(Duration::from_secs(2));
    continue_after_stop(&d, &mut a, &chat, "t04").await;
}

/// T-P1.5-05, 10: Stop during a search held on the tool hook (W15): the
/// search ends `error "interrupted by the user"`, the next call `notRun`.
#[tokio::test]
async fn t05_stop_during_search() {
    let f = F0::new("p15t05");
    let hg = HookGate::new();
    let d = start(
        "p15t05",
        &Opts {
            hook: Some(hg.hook()),
            ..Opts::default()
        },
    );
    d.tt.push(turn(
        &[
            text("Part"),
            call("search", &json!({ "pattern": "line" })),
            call("list", &json!({})),
        ],
        "STOP",
    ));
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    hg.wait_hit().await;
    let t0 = Instant::now();
    let r = cancel(&mut b, &chat).await;
    assert_eq!(r["result"], json!({}));
    let hits = hg.hits();
    hg.release();
    let ev = d.collect(&mut a, &chat).await;
    assert!(
        t0.elapsed() < Duration::from_secs(1),
        "S2: {:?}",
        t0.elapsed()
    );
    grammar(&ev);
    let recs = d.messages(&chat);
    let at = recs
        .iter()
        .position(|r| r["type"] == "messageEnded")
        .expect("ended");
    let mut want = vec![
        "cancelRequested".to_owned(),
        format!("toolResult error {INTERRUPTED}"),
        format!("toolResult notRun {NOT_RUN_USER}"),
    ];
    want.extend(stop_end());
    assert_eq!(briefs(&recs[at + 1..]), want, "{recs:#?}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        hg.hits() <= hits + 1,
        "S2: the search went on after the Stop ({} checks, {hits} before)",
        hg.hits()
    );
    let tool_logs: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|l| l["type"] == "toolCall")
        .collect();
    assert_eq!(tool_logs.len(), 1, "the list call ran: {tool_logs:#?}");
    assert_eq!(tool_logs[0]["name"], "search");
    for e in of_type(&ev, "toolResult") {
        let disp = e["display"].as_str().expect("display");
        assert!(!disp.is_empty() && !disp.contains('\n'), "{disp:?}");
    }
    d.check_all(&chat, &ev);
    continue_after_stop(&d, &mut a, &chat, "t05").await;
    let last = bodies(&d).pop().expect("request");
    let contents = last["contents"].as_array().expect("contents");
    let responses: Vec<Value> = contents
        .iter()
        .flat_map(|c| c["parts"].as_array().cloned().unwrap_or_default())
        .filter_map(|p| p.get("functionResponse").cloned())
        .collect();
    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0]["response"], json!({ "error": INTERRUPTED }));
    assert_eq!(responses[1]["response"], json!({ "error": NOT_RUN_USER }));
}

/// T-P1.5-06: Stop between a turn's results and the next call.
#[tokio::test]
async fn t06_stop_between_turns() {
    let f = F0::new("p15t06");
    let d = start("p15t06", &Opts::default());
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(say("x").with_step(1, Step::Gate(gate())));
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    let deadline = Instant::now() + Duration::from_secs(5);
    while d
        .messages(&chat)
        .iter()
        .filter(|r| r["type"] == "messageStarted")
        .count()
        < 2
    {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (took, ev) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(took < Duration::from_secs(1));
    grammar(&ev);
    let recs = d.messages(&chat);
    let mut got = after_started(&recs);
    got.retain(|t| t != "cancelRequested");
    let mut want = vec![
        "textDelta x".to_owned(),
        "partEnd x".to_owned(),
        "messageEnded interruptedByUser".to_owned(),
    ];
    want.extend(stop_end());
    assert_eq!(got, want);
    assert!(
        recs.iter().any(|r| brief(r) == "toolResult ok "),
        "the first result stays"
    );
    assert!(!recs.iter().any(|r| r["outcome"] == "notRun"));
}

/// T-P1.5-07, 10: Stop while the message with stored calls is still open:
/// `messageEnded`, then a `notRun` for each call, in order.
#[tokio::test]
async fn t07_stop_with_open_calls() {
    let f = F0::new("p15t07");
    let d = start("p15t07", &Opts::default());
    d.tt.push(
        Reply::sse(&[
            chunk(&[call("list", &json!({}))], None),
            chunk(&[call("read_file", &json!({ "path": "README.md" }))], None),
        ])
        .with_step(2, Step::Gate(gate())),
    );
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "hi").await;
    let deadline = Instant::now() + Duration::from_secs(5);
    while d
        .messages(&chat)
        .iter()
        .filter(|r| r["type"] == "toolCall")
        .count()
        < 2
    {
        assert!(Instant::now() < deadline, "{:#?}", d.messages(&chat));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (took, ev) = timed_cancel(&d, &mut a, &mut b, &chat).await;
    assert!(took < Duration::from_secs(1));
    grammar(&ev);
    let recs = d.messages(&chat);
    let at = recs
        .iter()
        .rposition(|r| r["type"] == "toolCall")
        .expect("call");
    let mut want = vec![
        "cancelRequested".to_owned(),
        "messageEnded interruptedByUser".to_owned(),
        format!("toolResult notRun {NOT_RUN_USER}"),
        format!("toolResult notRun {NOT_RUN_USER}"),
    ];
    want.extend(stop_end());
    assert_eq!(briefs(&recs[at + 1..]), want, "{recs:#?}");
    assert!(
        !d.log(&chat).iter().any(|l| l["type"] == "toolCall"),
        "a tool ran"
    );
    continue_after_stop(&d, &mut a, &chat, "t07").await;
}

/// T-P1.5-08: `chat.cancel`'s answers and errors (S1, W10, H33, H40).
#[tokio::test]
async fn t08_cancel_errors() {
    let f = F0::new("p15t08");
    let d = start("p15t08", &Opts::default());
    let mut a = d.client().await;
    let x = d.create(&mut a, &f.repo).await;
    let y = d.create(&mut a, &f.repo).await;
    d.tt.push(say("done"));
    let _ = d.run(&mut a, &y, "hi").await;
    settle(&d, &y).await;
    let z = d.create(&mut a, &f.repo).await;
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let _ = d.run(&mut a, &z, "hi").await;
    settle(&d, &z).await;
    for chat in [&x, &y, &z] {
        let before = d.messages(chat);
        let r = cancel(&mut a, chat).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert_eq!(reason(&r), Some("notRunning"), "{r}");
        assert_eq!(d.messages(chat), before);
        assert!(
            !r.to_string().contains(chat.as_str()),
            "W4: params in the error"
        );
    }
    let unknown = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let r = cancel(&mut a, unknown).await;
    assert_eq!(reason(&r), Some("unknownChat"), "W10: {r}");
    for params in [json!({ "chatId": "NOT-A-UUID" }), json!({})] {
        let r = a.call("chat.cancel", params).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert!(r["error"]["data"]["reason"].is_null(), "H40: {r}");
    }
    let w = d.create(&mut a, &f.repo).await;
    d.tt.push(say("x").with_step(1, Step::Gate(gate())));
    let _ = d.send(&mut a, &w, "hi").await;
    wait_record(&d, &w, "messageStarted", Duration::from_secs(5)).await;
    let mut other = d.client().await;
    let r = cancel(&mut other, &w).await;
    assert_eq!(r["result"], json!({}));
    let ev = d.collect(&mut a, &w).await;
    assert_eq!(
        ev.last().map(|e| e.1["reason"].clone()),
        Some(json!("userStopped"))
    );
}

/// T-P1.5-09 (a): two cancels at once: both `{}`, one set of Stop records
/// (W10). (b): a cancel racing the natural end: exactly one terminal
/// `taskState`, and an accepted cancel (`{}`) ends the run `stopped
/// userStopped`.
///
/// Found bug B2 at 93ee903 (an accepted cancel racing the stream's end was
/// ignored and the run ended `waiting`); fixed in 6e2610b.
#[tokio::test]
async fn t09_double_cancel_and_race() {
    let f = F0::new("p15t09");
    let d = start("p15t09", &Opts::default());
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    d.tt.push(say("x").with_step(1, Step::Gate(gate())));
    let _ = d.send(&mut a, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", Duration::from_secs(5)).await;
    let mut b = d.client().await;
    let mut c = d.client().await;
    let (r1, r2) = tokio::join!(cancel(&mut b, &chat), cancel(&mut c, &chat));
    assert_eq!(r1["result"], json!({}), "{r1}");
    assert!(
        r2["result"] == json!({}) || reason(&r2) == Some("notRunning"),
        "{r2}"
    );
    let _ = d.collect(&mut a, &chat).await;
    let recs = d.messages(&chat);
    assert_eq!(
        recs.iter().filter(|r| r["type"] == "error").count(),
        1,
        "{recs:#?}"
    );
    assert_eq!(
        recs.iter()
            .filter(|r| r["type"] == "taskState" && r["state"] == "stopped")
            .count(),
        1
    );
    for i in 0..15u64 {
        let ch = d.create(&mut a, &f.repo).await;
        d.tt.push(say("done").with_step(1, Step::Wait(Duration::from_millis(i % 5 * 4))));
        let _ = d.send(&mut a, &ch, "go").await;
        wait_record(&d, &ch, "messageStarted", Duration::from_secs(5)).await;
        tokio::time::sleep(Duration::from_millis(i % 5 * 4)).await;
        let r = cancel(&mut b, &ch).await;
        assert!(
            r["result"] == json!({}) || reason(&r) == Some("notRunning"),
            "{r}"
        );
        settle(&d, &ch).await;
        let recs = d.messages(&ch);
        let terminal = recs
            .iter()
            .filter(|r| r["type"] == "taskState" && r["state"] != "running")
            .count();
        assert_eq!(terminal, 1, "iteration {i}: {recs:#?}");
        if r["result"] == json!({}) {
            assert_eq!(
                recs.last().map(|r| r["state"].clone()),
                Some(json!("stopped")),
                "{recs:#?}"
            );
        }
        forget(&mut a, &ch);
    }
}

/// T-P1.5-11: a stopped task never resumes by itself, across restarts.
#[tokio::test]
async fn t11_stopped_never_resumes() {
    let f = F0::new("p15t11");
    let d = start("p15t11", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    d.tt.push(say("x").with_step(1, Step::Gate(gate())));
    let _ = d.send(&mut a, &chat, "hi").await;
    wait_record(&d, &chat, "textDelta", Duration::from_secs(5)).await;
    let _ = timed_cancel(&d, &mut a, &mut b, &chat).await;
    let recs = d.messages(&chat);
    let d = restart(d, &Opts::default()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let d = restart(d, &Opts::default()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(d.messages(&chat), recs, "N3: a record was added");
    assert_eq!(d.tt.model_requests().len(), 1, "N3: a model call was made");
    assert_eq!(d.meta(&chat)["state"], "stopped");
    assert_eq!(d.daemon.running_tasks(), 0);
    let mut c = d.client().await;
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["state"], "stopped", "{list}");
}

/// T-P1.5-12: a Stop on one chat doesn't hold up another.
#[tokio::test]
async fn t12_stop_does_not_block_others() {
    let f = F0::new("p15t12");
    let d = start("p15t12", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let p = d.create(&mut a, &f.repo).await;
    let q = d.create(&mut b, &f.repo).await;
    d.tt.route(|body| {
        let last = body["contents"].as_array()?.last()?["parts"][0]["text"].as_str()?;
        if last == "slow" {
            let chunks: Vec<Value> = (0..40)
                .map(|i| chunk(&[text(&format!("q{i} "))], None))
                .collect();
            let mut r = Reply::sse(&chunks);
            let n = r.steps.len();
            for i in (1..n).rev() {
                r.steps.insert(i, Step::Wait(Duration::from_millis(20)));
            }
            r.steps.push(Step::Chunk(
                format!("data: {}\r\n\r\n", chunk(&[], Some("STOP"))).into_bytes(),
            ));
            Some(r)
        } else {
            Some(say("x").with_step(1, Step::Gate(gate())))
        }
    });
    let _ = d.send(&mut a, &p, "hold").await;
    let _ = d.send(&mut b, &q, "slow").await;
    wait_record(&d, &p, "messageStarted", Duration::from_secs(5)).await;
    let mut c = d.client().await;
    let t0 = Instant::now();
    let r = cancel(&mut c, &p).await;
    assert_eq!(r["result"], json!({}));
    let ev = d.collect(&mut a, &p).await;
    assert!(t0.elapsed() < Duration::from_secs(1));
    assert_eq!(
        ev.last().map(|e| e.1["reason"].clone()),
        Some(json!("userStopped"))
    );
    let ev = d.collect(&mut b, &q).await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
    let text: String = of_type(&ev, "textDelta")
        .iter()
        .map(|e| e["text"].as_str().unwrap_or_default())
        .collect();
    let want: String = (0..40).map(|i| format!("q{i} ")).collect();
    assert_eq!(text, want);
}

/// T-P1.5-89: a cancel or a Quit that arrives just after a run's final
/// record (before or after the claim is released) answers `notRunning` and
/// stores nothing; Quit skips the chat (S1, W1, the late-cancel race).
#[tokio::test]
async fn t89_late_cancel_and_quit() {
    let f = F0::new("p15t89");
    let d = start("p15t89", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    for i in 0..20 {
        let chat = d.create(&mut a, &f.repo).await;
        d.tt.push(say("done"));
        let r = d.send(&mut a, &chat, "go").await;
        assert!(r.get("result").is_some(), "{r}");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !d
            .messages(&chat)
            .last()
            .is_some_and(|x| x["type"] == "taskState" && x["state"] == "waiting")
        {
            assert!(
                Instant::now() < deadline,
                "iteration {i}: the run did not end"
            );
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let before = d.messages(&chat);
        let r = cancel(&mut b, &chat).await;
        assert_eq!(reason(&r), Some("notRunning"), "iteration {i}: {r}");
        assert_eq!(
            d.messages(&chat),
            before,
            "iteration {i}: a late cancel stored a record"
        );
        forget(&mut a, &chat);
    }
    for i in 0..5 {
        let d = start(&format!("p15t89q{i}"), &Opts::default());
        let mut a = d.client().await;
        let chat = d.create(&mut a, &f.repo).await;
        d.tt.push(say("done"));
        let _ = d.send(&mut a, &chat, "go").await;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !d
            .messages(&chat)
            .last()
            .is_some_and(|x| x["type"] == "taskState" && x["state"] == "waiting")
        {
            assert!(Instant::now() < deadline);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let before = d.messages(&chat);
        let (home, _, _, _) = stop(d).await;
        let after = jsonl(&home.path.join("chats").join(&chat).join("messages.jsonl"));
        assert_eq!(after, before, "Quit {i}: a late Quit stored a record");
    }
}
