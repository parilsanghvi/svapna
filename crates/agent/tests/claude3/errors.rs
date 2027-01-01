//! Runs that Claude's errors end, and what they leave (T-C3-08, 43, 44, and the agent's side of T-C2-28, 35 and 37).

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::ProviderId;
use svapna_provider::KeyStore as _;

use crate::cl::{
    self, Reply, SONNET, Step, answer, call, error, line, overloaded, read, says, text, thinking,
};
use crate::rig::{Rig, With, entry, stop_at};
use crate::turns::{cut, reads, refusal, seals, shape};

fn bad(message: &str) -> Reply {
    error(400, "invalid_request_error", message)
}

fn spend_limit() -> Reply {
    let body = json!({ "type": "error", "error": {
        "type": "rate_limit_error",
        "message": "Your organization reached its limit.",
        "details": { "error_code": "enforced_spend_limit_reached" },
    } });
    cl::plain(429, &body.to_string())
}

/// svapna never changes a chat's model by itself, whatever ends its run, and the chat goes on where it was.
#[tokio::test]
async fn t43_svapna_never_changes_the_model() {
    let rejected = || bad("messages.1.content.0: Invalid `signature` in `thinking` block.");
    let rows: [(&str, Vec<Reply>, &str, &[u64]); 7] = [
        ("overloaded", vec![overloaded(); 5], "transient", &[5]),
        (
            "unknown",
            vec![error(404, "not_found_error", "model: claude-sonnet-5-6")],
            "modelNotFound",
            &[1],
        ),
        (
            "no credit",
            vec![error(402, "billing_error", "Your credit is used up.")],
            "quotaExhausted",
            &[1],
        ),
        ("spend limit", vec![spend_limit()], "quotaExhausted", &[1]),
        ("declined", vec![refusal(&[], None)], "declined", &[1]),
        (
            "too long",
            vec![bad("prompt is too long: 1 > 0")],
            "contextLimit",
            &[1],
        ),
        (
            "rejected",
            vec![rejected(), rejected()],
            "invalidRequest",
            &[1, 1],
        ),
    ];
    for (row, script, kind, attempts) in rows {
        let mut rig = Rig::new("c3t43", [reads("sig-1", "toolu_1", "a.txt")]);
        let chat = rig.chat();
        rig.push(script);
        let ran = rig.say(&chat, "read it").await;
        assert_eq!(ran.stop().0, kind, "{row}");
        assert_eq!(rig.attempts(&chat)[1..], *attempts, "{row}");
        rig.restart(&chat);
        rig.push([says("Done.")]);
        let next = rig.say(&chat, "go on").await;
        rig.done();
        assert_eq!(
            (next.outcome, next.task),
            (RunOutcome::Finished, ran.task),
            "{row}"
        );
        assert!(rig.stored(&chat, "modelChanged").is_empty(), "{row}");
        assert!(rig.gm.raw().is_empty(), "{row}");
        for body in rig.bodies() {
            assert_eq!(body["model"], SONNET, "{row}");
        }
    }
}

/// No key for the request after a tool's result: nothing is sent, and nothing is lost.
#[tokio::test]
async fn t08_no_key_after_a_tools_result() {
    let rig = Rig::new("c3t08", [reads("sig-1", "toolu_1", "a.txt")]);
    let chat = rig.chat();
    let keys = rig.keys.clone();
    let place = entry(ProviderId::Claude);
    let key = keys.get(&place).expect("the store").expect("a key");
    let gone = place.clone();
    let with = With {
        hook: Some(Box::new(move |event, _| {
            if event["type"] == "toolResult" {
                keys.delete(&gone).expect("no key");
            }
        })),
        stops_in_tool: false,
    };
    let ran = rig.run(&chat, Some("read it"), with).await;
    let stopped = &ran.of("error")[0];
    assert_eq!(stopped["kind"], "authFailed");
    let auth = json!({ "cause": "keyMissing", "provider": "claude" });
    assert_eq!(stopped["auth"], auth);
    assert_eq!(rig.bodies().len(), 1);
    assert_eq!(rig.rows(&chat).len(), 1, "no row for what wasn't sent");
    assert_eq!(rig.attempts(&chat), [1, 0]);
    assert!(rig.gm.raw().is_empty(), "nor to Gemini, whose key is there");

    rig.keys.set(&place, &key).expect("the key again");
    rig.push([says("Done.")]);
    let next = rig.resume(&chat).await;
    rig.done();
    assert_eq!((next.outcome, next.task), (RunOutcome::Finished, ran.task));
    let all = shape(&rig.last_body());
    let holds = |what: &str| all.iter().filter(|block| block.contains(what)).count();
    assert_eq!((holds("user read it"), holds("alpha")), (1, 1), "{all:?}");
}

/// An answer that breaks off in its text, after a whole reasoning block.
fn broken_off(last: Step) -> Reply {
    let all = cl::events(&[thinking("", "sig-1"), text("Half a")], "end_turn");
    cl::stream(&all[..all.len() - 3]).then([last])
}

fn event(kind: &str) -> Step {
    Step::Bytes(line(&cl::error_event(kind, "no more")).into_bytes())
}

/// T-C2-28 and 37: what had arrived stays, the run stops with Continue, and the call is paid once.
#[tokio::test]
async fn c2_an_answer_that_breaks_off_goes_on_with_continue() {
    for (last, kind) in [
        (Step::Fail, "transient"),
        (event("overloaded_error"), "transient"),
        (event("rate_limit_error"), "rateLimited"),
        (event("invalid_request_error"), "invalidRequest"),
        (event("authentication_error"), "authFailed"),
    ] {
        let rig = Rig::new("c3c2t37", [broken_off(last)]);
        let chat = rig.chat();
        let ran = rig.say(&chat, "hello").await;
        assert_eq!(ran.stop().0, kind);
        assert_eq!(rig.attempts(&chat), [1], "{kind}");
        let rows = rig.rows(&chat);
        assert_eq!(rows.len(), 1, "{kind}");
        assert_eq!(rows[0]["tokensComplete"], false, "{kind}");
        rig.push([says("Done.")]);
        assert_eq!(rig.resume(&chat).await.outcome, RunOutcome::Finished);
        rig.done();
        let want = [
            "user hello",
            "assistant reasoning sig-1",
            "assistant Half a",
        ];
        assert_eq!(shape(&rig.last_body())[..3], want, "{kind}");
    }
}

/// T-C2-35 and 37: tries before the answer began are one call, and nothing of them is stored.
#[tokio::test]
async fn c2_tries_before_the_answer_are_one_call() {
    let opened = cl::events(&[], "end_turn");
    let broke = cl::stream(&opened[..1]).then([event("overloaded_error")]);
    let rig = Rig::new(
        "c3c2t35",
        [cl::limited(), overloaded(), broke, says("Hello.")],
    );
    let chat = rig.chat();
    let ran = rig.say(&chat, "hello").await;
    rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(rig.attempts(&chat), [4]);
    let rows = rig.rows(&chat);
    assert_eq!((rows.len(), &rows[0]["attempts"]), (1, &json!(4)));
    let retries = ran.of("retrying");
    let reasons: Vec<&Value> = retries.iter().map(|event| &event["reason"]).collect();
    assert_eq!(reasons, ["rateLimited", "transient", "transient"]);
    let ends = rig.stored(&chat, "partEnd");
    assert_eq!(ends.len(), 1);
    assert_eq!(
        (&ends[0]["partIndex"], &ends[0]["text"]),
        (&json!(0), &json!("Hello."))
    );
}

/// T-C2-13: records that lost a result send nothing and cost nothing.
#[tokio::test]
async fn c2_an_open_call_is_never_sent() {
    let rig = Rig::new("c3c2t13", [cut(&[])]);
    let chat = rig.chat();
    rig.run(&chat, Some("hello"), stop_at("messageStarted"))
        .await;
    for record in [
        json!({ "type": "messageStarted", "messageId": "m1", "role": "model", "model": SONNET }),
        json!({
            "type": "toolCall", "messageId": "m1", "partIndex": 0, "callId": "call_1",
            "name": "read_file", "args": { "path": "a.txt" },
        }),
        json!({ "type": "messageEnded", "messageId": "m1", "finishReason": "tool_use" }),
    ] {
        rig.put(&chat, &record);
    }
    let rows = rig.rows(&chat).len();
    let ran = rig.say(&chat, "go on").await;
    rig.done();
    assert_eq!(ran.stop().0, "invalidRequest");
    assert_eq!(rig.attempts(&chat).last(), Some(&0));
    assert_eq!((rig.bodies().len(), rig.rows(&chat).len()), (1, rows));
}

/// The re-asks of an answer whose calls can't run, with Claude's reasoning beside them.
#[tokio::test]
async fn t44_claudes_calls_count_like_geminis() {
    let with = |n: usize, call: Value| {
        let sig = format!("sig-{n}");
        answer(&[thinking("", &sig), call], "tool_use")
    };
    let id = |n: usize| format!("toolu_{n}");
    let missing = |n: usize| with(n, read(&id(n), "missing.txt"));
    let half = |n: usize| with(n, call(&id(n), "read_file", &json!("{\"path\": \"a.t")));
    let wrong = |n: usize| with(n, call(&id(n), "read_file", &json!({ "wrong": 1 })));
    let unknown = with(2, call(&id(2), "no_such_tool", &json!({})));
    for (row, script, kind, reasks) in [
        (
            "invalid",
            [wrong(1), unknown, wrong(3)],
            "layer1RetriesExhausted",
            2,
        ),
        (
            "cut",
            [half(1), half(2), half(3)],
            "layer1RetriesExhausted",
            2,
        ),
        (
            "failing",
            [missing(1), missing(2), missing(3)],
            "repeatedToolFailure",
            0,
        ),
    ] {
        let rig = Rig::new("c3t44", script);
        let chat = rig.chat();
        let ran = rig.say(&chat, "read it").await;
        rig.done();
        assert_eq!(ran.stop().0, kind, "{row}");
        assert_eq!(seals(&rig.last_body()), ["sig-1", "sig-2"], "{row}");
        let asked = ran.of("layer1Reask");
        assert_eq!(asked.len(), reasks, "{row}");
        if row == "cut" {
            assert_eq!(
                asked[0]["error"],
                "malformed tool call: Claude could not read the call's name or arguments (for example, the arguments were not a JSON object)"
            );
            assert_eq!(rig.stored(&chat, "toolCall"), [] as [serde_json::Value; 0]);
        }
    }
}
