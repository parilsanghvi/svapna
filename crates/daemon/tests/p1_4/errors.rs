//! Provider errors stop the task (P1.4 A6, L3, L7, G1, G3, F4, H3 to H7, N6): T-P1.4-71 to 75 and most of 147.

use serde_json::{Value, json};

use crate::support::{
    Client, D, F0, Reply, call, call_signed, chunk, cut_off, grammar, of_type, quick_429,
    quick_503, text, types,
};

const Q: &str = "Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later.";
const RL: &str = "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message.";
const AUTH: &str = "The Gemini key is missing or was rejected. Set it again.";
const TR: &str = "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.";

struct Row {
    label: &'static str,
    replies: Vec<Reply>,
    reason: &'static str,
    copy: String,
    started: bool,
}

fn rows() -> Vec<Row> {
    let row = |label, replies, reason, copy: &str| Row {
        label,
        replies,
        reason,
        copy: copy.to_owned(),
        started: true,
    };
    vec![
        row(
            "per-day 429",
            vec![Reply::fixture("synthetic-429-per-day")],
            "quotaExhausted",
            Q,
        ),
        row(
            "unclassifiable 429 x5",
            (0..5)
                .map(|_| Reply::fixture("synthetic-429-unclassifiable"))
                .collect(),
            "quotaExhausted",
            Q,
        ),
        row(
            "per-minute 429 x5",
            (0..5).map(|_| quick_429("0s")).collect(),
            "rateLimited",
            RL,
        ),
        row(
            "input-token 429",
            vec![
                Reply::fixture("synthetic-429-input-tokens"),
                Reply::fixture("synthetic-count-tokens-ok"),
            ],
            "requestTooLarge",
            "This request is too big for your account's per-minute token limit (1500 tokens over 1000). Start a new chat or ask about a smaller part.",
        ),
        row(
            "400 API_KEY_INVALID",
            vec![Reply::fixture("synthetic-400-api-key-invalid")],
            "authFailed",
            AUTH,
        ),
        row(
            "401",
            vec![Reply::fixture("synthetic-401")],
            "authFailed",
            AUTH,
        ),
        row(
            "403",
            vec![Reply::fixture("synthetic-403")],
            "authFailed",
            AUTH,
        ),
        row(
            "404",
            vec![Reply::fixture("synthetic-404")],
            "modelNotFound",
            "Gemini doesn't know the model gemini-helium. Check models.wake in your config.",
        ),
        row(
            "SAFETY",
            vec![Reply::fixture("synthetic-finish-safety")],
            "blocked",
            "Gemini blocked this response (SAFETY).",
        ),
        row(
            "prompt blocked",
            vec![Reply::fixture("synthetic-prompt-blocked")],
            "blocked",
            "Gemini blocked this response (PROHIBITED_CONTENT).",
        ),
        row(
            "400 invalid argument",
            vec![Reply::fixture("synthetic-400-invalid-argument")],
            "invalidRequest",
            "Gemini rejected the request: Invalid JSON payload received. Unknown name \"foo\" at 'contents[0]': Cannot find field..",
        ),
        row(
            "missing signature",
            vec![Reply::fixture("synthetic-finish-missing-thought-signature")],
            "invalidRequest",
            "Gemini rejected the request: missing thought signature (svapna bug).",
        ),
        row(
            "503 x5",
            (0..5).map(|_| quick_503()).collect(),
            "transient",
            TR,
        ),
        row(
            "stream cut",
            vec![Reply::fixture("synthetic-stream-cut")],
            "transient",
            TR,
        ),
        row(
            "in-stream error",
            vec![Reply::fixture("synthetic-in-stream-error")],
            "transient",
            TR,
        ),
        row(
            "MALFORMED_RESPONSE",
            vec![Reply::fixture("synthetic-finish-malformed-response")],
            "transient",
            TR,
        ),
        row(
            "402",
            vec![Reply::fixture("synthetic-402")],
            "quotaExhausted",
            Q,
        ),
    ]
}

/// Runs a stop, then a follow-up answer that continues the task (F4, H7) with a paired request.
async fn stop_then_continue(
    d: &D,
    c: &mut Client,
    chat: &str,
    reason: &str,
    copy: Option<&str>,
    label: &str,
) -> Vec<(u64, Value)> {
    let ev = d.run(c, chat, label).await;
    grammar(&ev);
    let n = ev.len();
    let (err, stop) = (&ev[n - 2].1, &ev[n - 1].1);
    assert_eq!(err["kind"], reason, "{label}: {err}");
    if let Some(copy) = copy {
        assert_eq!(err["message"], copy, "{label}");
    }
    assert_eq!(stop["state"], "stopped");
    assert_eq!(stop["reason"], reason, "{label}");
    let ended = of_type(&ev, "messageEnded");
    if let Some(e) = ended.last() {
        assert_eq!(e["finishReason"], "error", "{label}");
    }
    d.wait_idle(chat).await;
    let task = ev[1].1["taskId"].clone();
    let tasks_before = d.tasks(chat).len();
    d.tt.push(cut_off("recovered"));
    let r = d.send(c, chat, "continue").await;
    assert_eq!(r["result"]["taskId"], task, "{label}: F4");
    let ev2 = d.collect(c, chat).await;
    assert_eq!(
        ev2.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting")),
        "{label}"
    );
    let tasks = d.tasks(chat);
    assert_eq!(tasks.len(), tasks_before + 1);
    let cont = &tasks[tasks.len() - 1];
    assert_eq!(
        (cont["type"].clone(), cont["taskId"].clone()),
        (json!("continued"), task),
        "{label}: H7"
    );
    assert_eq!(cont["requestSeq"], r["result"]["seq"]);
    assert!(cont["at"].as_str().is_some_and(|a| a.ends_with('Z')));
    d.check_all(chat, &ev2);
    ev
}

/// T-P1.4-71, 74, 147 (first rows), T-POL1-05 (TW1, TW2): each provider error kind stops the task with its reason and copy, and the task continues.
#[tokio::test]
async fn t71_t74_error_kinds() {
    let f = F0::new("t71");
    let d = D::start("t71");
    let mut c = d.ready().await;
    for row in rows() {
        let chat = d.create(&mut c, &f.repo).await;
        d.tt.push_all(row.replies);
        let ev =
            stop_then_continue(&d, &mut c, &chat, row.reason, Some(&row.copy), row.label).await;
        assert_eq!(
            !of_type(&ev, "messageStarted").is_empty(),
            row.started,
            "{}",
            row.label
        );
    }
}

/// T-P1.4-71 (zero-attempt rows, H3): no key, and a pre-send `requestTooLarge`, start no message.
#[tokio::test]
async fn t71_zero_attempt_rows() {
    let f = F0::new("t71z");
    let d = D::start("t71z");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let gone = json!({ "provider": "gemini" });
    assert_eq!(
        c.call("provider.removeKey", gone).await["result"],
        json!({})
    );
    let ev = d.run(&mut c, &chat, "no key").await;
    grammar(&ev);
    assert_eq!(
        types(&ev),
        ["userMessage", "taskState", "error", "taskState"]
    );
    assert_eq!(ev[2].1["message"], AUTH);
    assert!(d.tt.requests().is_empty());
    let d = D::with_config(
        "t71t",
        "[providers.gemini.input_tpm]\n\"gemini-helium\" = 10\n",
    );
    d.tt.push(Reply::fixture("synthetic-count-tokens-ok"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "too big").await;
    grammar(&ev);
    assert_eq!(
        types(&ev),
        ["userMessage", "taskState", "error", "taskState"]
    );
    assert_eq!(
        ev[2].1["message"],
        "This request is too big for your account's per-minute token limit (1500 tokens over 10). Start a new chat or ask about a smaller part."
    );
    assert!(
        d.tt.model_requests().is_empty(),
        "only countTokens was sent"
    );
    assert_eq!(d.tt.requests().len(), 1);
    assert!(
        d.meter().is_empty(),
        "no meter row for a zero-attempt call (L5)"
    );
    let log = d.log(&chat);
    let mc: Vec<&Value> = log.iter().filter(|l| l["type"] == "modelCall").collect();
    assert_eq!(mc.len(), 1, "H3");
    assert_eq!(
        (mc[0]["attempts"].clone(), mc[0]["messageId"].clone()),
        (json!(0), Value::Null)
    );
}

/// T-P1.4-72, 147: stored calls are answered `notRun` before the `error`; the follow-up sends them as errors with Gemini's ids.
#[tokio::test]
async fn t72_stop_after_calls() {
    let f = F0::new("t72");
    let d = D::start("t72");
    let mut c = d.ready().await;
    let calls = [
        call_signed(
            "read_file",
            &json!({ "path": "README.md" }),
            "U0lH",
            "gem-72",
        ),
        call("list", &json!({})),
    ];
    let in_stream =
        json!({ "error": { "code": 500, "message": "internal", "status": "INTERNAL" } });
    let variants: Vec<(&str, Reply, &str)> = vec![
        (
            "stream ends",
            Reply::sse(&[chunk(&calls[..1], None), chunk(&calls[1..], None)]),
            "transient",
        ),
        (
            "in-stream error",
            Reply::sse(&[
                chunk(&calls[..1], None),
                chunk(&calls[1..], None),
                in_stream,
            ]),
            "transient",
        ),
        (
            "SAFETY after calls",
            Reply::sse(&[
                chunk(&calls[..1], None),
                chunk(&calls[1..], None),
                chunk(&[], Some("SAFETY")),
            ]),
            "blocked",
        ),
    ];
    for (label, reply, reason) in variants {
        let chat = d.create(&mut c, &f.repo).await;
        d.tt.push(reply);
        let before = d.tt.model_requests().len();
        let ev = stop_then_continue(&d, &mut c, &chat, reason, None, label).await;
        let t = types(&ev);
        assert_eq!(
            &t[t.len() - 5..],
            [
                "messageEnded",
                "toolResult",
                "toolResult",
                "error",
                "taskState"
            ],
            "{label}"
        );
        let results = of_type(&ev, "toolResult");
        assert!(results.iter().all(|r| r["outcome"] == "notRun"), "{label}");
        assert!(
            !d.log(&chat).iter().any(|l| l["type"] == "toolCall"),
            "{label}: a call ran"
        );
        let follow = &d.tt.model_requests()[before + 1].body;
        let parts = follow["contents"][2]["parts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(parts.len(), 2, "{label}");
        let e0 = parts[0]["functionResponse"]["response"]["error"]
            .as_str()
            .unwrap_or_default();
        assert!(e0.starts_with("not run: the task stopped because"), "{e0}");
        assert_eq!(parts[0]["functionResponse"]["id"], "gem-72");
        assert_eq!(
            follow["contents"][1]["parts"][0]["thoughtSignature"],
            "U0lH"
        );
    }
}

/// T-P1.4-73 (H4): a stream cut inside a text part stores a `partEnd` with the partial text, which goes back in history.
#[tokio::test]
async fn t73_partial_text() {
    let f = F0::new("t73");
    let d = D::start("t73");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(Reply::sse(&[chunk(&[text("Hel")], None)]));
    let ev = stop_then_continue(&d, &mut c, &chat, "transient", Some(TR), "partial").await;
    assert_eq!(
        &types(&ev)[2..6],
        ["messageStarted", "textDelta", "partEnd", "messageEnded"]
    );
    let pe = d
        .messages(&chat)
        .into_iter()
        .find(|r| r["type"] == "partEnd")
        .expect("partEnd");
    assert_eq!(pe["text"], "Hel");
    let follow = &d.tt.model_requests()[1].body;
    assert_eq!(
        follow["contents"][1],
        json!({ "role": "model", "parts": [{ "text": "Hel" }] })
    );
}

/// T-P1.4-74: after a continued task ends `waiting`, the next send continues it too (P2.5 O1; before P2.5 it opened a new task).
#[tokio::test]
async fn t74_new_task_after_waiting() {
    let f = F0::new("t74");
    let d = D::start("t74");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let ev = stop_then_continue(&d, &mut c, &chat, "quotaExhausted", Some(Q), "quota").await;
    d.tt.push(cut_off("fresh"));
    let r = d.send(&mut c, &chat, "new").await;
    assert_eq!(r["result"]["taskId"], ev[1].1["taskId"]);
    let _ = d.collect(&mut c, &chat).await;
    let tasks = d.tasks(&chat);
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[2]["taskId"], r["result"]["taskId"]);
    assert_eq!(tasks[2]["type"], "continued", "{}", tasks[2]);
}

/// T-P1.4-75 (V30): Gemini's message holding the key is redacted in the copy.
#[tokio::test]
async fn t75_redacted_copy() {
    let f = F0::new("t75");
    let d = D::start("t75");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(Reply::error(400, &json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": format!("bad key {} here", d.key) } })));
    let ev = d.run(&mut c, &chat, "go").await;
    let msg = ev[ev.len() - 2].1["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        msg.starts_with("Gemini rejected the request: ") && msg.contains("[redacted]"),
        "{msg}"
    );
    assert!(!msg.contains(&d.key));
    d.check_all(&chat, &ev);
    for n in &c.notes {
        assert!(!n.to_string().contains(&d.key));
    }
}
