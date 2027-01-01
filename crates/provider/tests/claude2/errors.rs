//! What Claude's refusals mean, and how often each is asked again (T-C2-33 to 36, 42, 45).

use serde_json::{Value, json};
use svapna_provider::{
    AuthCause, BodyStep, CallRequest, CreditCause, Event, FakeExchange, ProviderError, RetryPolicy,
    RetryReason, Usage,
};

use crate::cl::{
    OPUS, Reply, answer, error, error_event, events, limited, overloaded, plain, says, start,
    stream, text, usage,
};
use crate::p13::{self, H, close, error_body, last, retries};
use crate::rig::{R, simple};

const REJECTED: ProviderError = ProviderError::AuthFailed {
    cause: AuthCause::KeyRejected,
};
const NO_BALANCE: ProviderError = ProviderError::CreditExhausted {
    cause: CreditCause::Balance,
};
const SPEND_LIMIT: ProviderError = ProviderError::CreditExhausted {
    cause: CreditCause::SpendLimit,
};

fn invalid(message: &str) -> ProviderError {
    ProviderError::InvalidRequest {
        message: message.to_owned(),
    }
}

const fn rate_limited(after: Option<f64>) -> ProviderError {
    ProviderError::RateLimited {
        retry_after_seconds: after,
    }
}

fn asking(retry: RetryPolicy) -> CallRequest {
    CallRequest { retry, ..simple() }
}

/// The last event, the usage and the waits between the requests.
async fn end_of(r: &R, retry: RetryPolicy) -> (Event, Usage, Vec<f64>) {
    let (events, usage) = r.run(asking(retry)).await;
    let sent = u32::try_from(r.cl.seen().len()).expect("few");
    assert_eq!(usage.attempts, sent, "one count for all requests");
    assert_eq!(retries(&events).len() + 1, r.cl.seen().len());
    (last(&events).clone(), usage, r.gaps())
}

fn body(status: u16, kind: &str, message: &str) -> Reply {
    error(status, kind, message)
}

/// X1's rows, but for the many kinds of a 400: the answer, svapna's error, and the requests in all.
fn table() -> Vec<(&'static str, Reply, ProviderError, usize)> {
    let transient = |status: u16| body(status, "api_error", "Try again.");
    let mut spent = error_event("rate_limit_error", "Your organization is over its limit.");
    spent["error"]["details"] = json!({ "error_code": "enforced_spend_limit_reached" });
    vec![
        (
            "400",
            body(400, "invalid_request_error", "No."),
            invalid("No."),
            1,
        ),
        (
            "401",
            body(401, "authentication_error", "invalid x-api-key"),
            REJECTED,
            1,
        ),
        ("402", body(402, "billing_error", "Pay."), NO_BALANCE, 1),
        ("402 without a body", plain(402, ""), NO_BALANCE, 1),
        (
            "403",
            body(403, "permission_error", "Not you."),
            REJECTED,
            1,
        ),
        (
            "404",
            body(404, "not_found_error", "model: x"),
            ProviderError::ModelNotFound,
            1,
        ),
        (
            "413",
            body(413, "request_too_large", "Too large."),
            ProviderError::ChatTooLong,
            1,
        ),
        (
            "413 without a body",
            plain(413, "<html>"),
            ProviderError::ChatTooLong,
            1,
        ),
        ("429", limited(), rate_limited(None), 5),
        (
            "429 at the cap",
            plain(429, &spent.to_string()),
            SPEND_LIMIT,
            1,
        ),
        ("408", transient(408), ProviderError::Transient, 5),
        ("409", transient(409), ProviderError::Transient, 5),
        ("500", transient(500), ProviderError::Transient, 5),
        ("502", plain(502, "<html>"), ProviderError::Transient, 5),
        ("503", transient(503), ProviderError::Transient, 5),
        (
            "504",
            body(504, "timeout_error", "Slow."),
            ProviderError::Transient,
            5,
        ),
        ("529", overloaded(), ProviderError::Transient, 5),
        (
            "no connection",
            Reply::NoConnection,
            ProviderError::Transient,
            5,
        ),
    ]
}

#[tokio::test(start_paused = true)]
async fn t33_every_error_answer() {
    for (what, reply, error, requests) in table() {
        let r = R::new(vec![reply; requests]);
        let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
        assert_eq!(end, Event::Error(error), "{what}");
        assert_eq!(r.cl.seen().len(), requests, "{what}");
        assert_eq!(usage.failures.len(), requests, "{what}");
        assert_eq!((usage.input_tokens, usage.complete), (None, false));
    }
    for status in [301, 405, 422] {
        let r = R::new([body(status, "invalid_request_error", "Odd.")]);
        let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
        assert!(
            matches!(end, Event::Error(ProviderError::InvalidRequest { .. })),
            "{status}: {end:?}"
        );
        assert_eq!(usage.attempts, 1, "{status}");
    }
}

/// What a 400 with this message becomes.
async fn of_message(message: &str) -> ProviderError {
    let r = R::new([body(400, "invalid_request_error", message)]);
    let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
    assert_eq!(usage.attempts, 1, "{message}");
    match end {
        Event::Error(error) => error,
        other => panic!("{other:?}"),
    }
}

const fn rejected(message: Option<u32>) -> ProviderError {
    ProviderError::ReasoningRejected { message }
}

#[tokio::test(start_paused = true)]
async fn t34_which_400_is_which() {
    let bound = "Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to \"drop_block\". That setting requires the `thinking-binding-controls-2026-08-01` value in the `anthropic-beta` header.";
    for (message, want) in [
        (
            format!("messages.1.content.0: {bound} The `system` prompt differs from the one this block was created with."),
            rejected(Some(1)),
        ),
        (
            format!("messages.13.content.2: {bound} Content before this block differs from when it was created, first at `messages.2.content.0`."),
            rejected(Some(13)),
        ),
        (
            "messages.3.content.0: Invalid `signature` in `thinking` block".to_owned(),
            rejected(Some(3)),
        ),
        (
            "messages.5.content.1.thinking.signature: Field required".to_owned(),
            rejected(Some(5)),
        ),
        (
            "messages.7.content.0: `thinking` or `redacted_thinking` blocks in the latest assistant message cannot be modified. These blocks must remain as they were in the original response.".to_owned(),
            rejected(Some(7)),
        ),
        (
            "thinking.adaptive.display: Input should be 'summarized', 'omitted'".to_owned(),
            ProviderError::SettingRefused,
        ),
        (
            "Unexpected value(s) `thinking-display-updates-2026-08-18` for the `anthropic-beta` header.".to_owned(),
            ProviderError::SettingRefused,
        ),
        (
            "You have reached your specified API usage limits. You will regain access on 2027-01-01.".to_owned(),
            SPEND_LIMIT,
        ),
        (
            "You have reached your specified workspace API usage limits. You will regain access on 2027-01-01.".to_owned(),
            SPEND_LIMIT,
        ),
        (
            "Your credit balance is too low to access the Anthropic API.".to_owned(),
            NO_BALANCE,
        ),
        (
            "prompt is too long: 1000123 tokens > 1000000 maximum".to_owned(),
            ProviderError::ChatTooLong,
        ),
    ] {
        assert_eq!(of_message(&message).await, want, "{message}");
    }
    let r = R::new([body(
        402,
        "billing_error",
        "Your credit balance is too low.",
    )]);
    let (end, _, _) = end_of(&r, RetryPolicy::Standard).await;
    assert_eq!(end, Event::Error(NO_BALANCE));
}

#[tokio::test(start_paused = true)]
async fn t34_any_other_400_keeps_claudes_words() {
    for message in [
        "Unexpected value(s) `context-9m-2026-01-01` for the `anthropic-beta` header.",
        "output_config.display: Extra inputs are not permitted",
        "messages.0.content.0.display: Extra inputs are not permitted",
        "The account says: You have reached your specified API usage limits",
        "Sorry. You have reached your specified workspace API usage limits",
        "messages.0: Your credit balance is too low",
        "output_config.effort: Input should be 'low', 'medium', 'high', 'xhigh' or 'max'",
        "The request body is not valid JSON: expected value at line 1 column 1",
        "messages.0.content.0.text: Bad value \"the signature on display says credit balance\"",
        "messages.0.content.0.text: Bad value \"Invalid `signature`: `thinking` blocks cannot be modified\"",
        "messages.0.content.0.text: Bad value \"Your credit balance is too low\"",
        "messages.0.content.0.text: Bad value \"thinking-display-updates-2026-08-18\"",
        "messages.0.content.0.text: Bad value \"prompt is too long\"",
    ] {
        assert_eq!(of_message(message).await, invalid(message));
    }
}

/// X1's first row: "says a reasoning block is bound to a different conversation", whatever stands before it.
#[tokio::test(start_paused = true)]
async fn t34_a_block_bound_elsewhere_is_rejected_reasoning() {
    for message in [
        "messages.1.content.0: The `thinking` block is bound to a different conversation.",
        "messages.1.content.0: This `redacted_thinking` block is bound to a different conversation. Remove the block.",
    ] {
        assert_eq!(of_message(message).await, rejected(Some(1)), "{message}");
    }
}

/// X1's row for settings: the message starts with `thinking.` and names `display`, also after the colon.
#[tokio::test(start_paused = true)]
async fn t34_a_refused_display_wherever_it_is_named() {
    let message = "thinking.adaptive: `display` is not supported for this model.";
    assert_eq!(of_message(message).await, ProviderError::SettingRefused);
}

#[tokio::test(start_paused = true)]
async fn t35_retries_and_their_number() {
    let half = |waits: &[f64], gaps: &[f64]| {
        assert_eq!(waits.len(), gaps.len(), "{gaps:?}");
        for (wait, gap) in waits.iter().zip(gaps) {
            assert!(close(*wait, *gap), "{waits:?} {gaps:?}");
        }
    };
    for (reply, error) in [
        (limited(), rate_limited(None)),
        (overloaded(), ProviderError::Transient),
    ] {
        let r = R::new(vec![reply; 5]);
        let (end, _, gaps) = end_of(&r, RetryPolicy::Standard).await;
        assert_eq!(end, Event::Error(error));
        half(&[1.0, 2.0, 4.0, 8.0], &gaps);
    }

    let r = R::new([limited(), overloaded(), limited(), says("Here.")]);
    let (events, usage) = r.run_simple().await;
    let heard: Vec<(u32, RetryReason)> = retries(&events).iter().map(|e| (e.0, e.2)).collect();
    let (rate, server) = (RetryReason::RateLimited, RetryReason::Transient);
    assert_eq!(heard, [(2, rate), (3, server), (4, rate)]);
    assert_eq!((usage.attempts, usage.complete), (4, true));
    assert_eq!(usage.failures.len(), 3);
    half(&[1.0, 2.0, 4.0], &r.gaps());

    let r = R::new([Reply::NoConnection, says("Here.")]);
    let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
    assert!(matches!(end, Event::Finished { .. }), "{end:?}");
    assert_eq!(usage.attempts, 2);
}

/// One counter for every kind: the fifth failure ends the call.
#[tokio::test(start_paused = true)]
async fn t35_five_failures_of_any_kind_are_the_end() {
    let r = R::new([
        limited(),
        overloaded(),
        limited(),
        Reply::NoConnection,
        limited(),
    ]);
    let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
    assert_eq!(end, Event::Error(rate_limited(None)));
    assert_eq!(usage.attempts, 5);
}

#[tokio::test(start_paused = true)]
async fn t36_claudes_word_against_another_try() {
    let no = [("x-should-retry", "false")];
    for (reply, error) in [
        (overloaded().headers(&no), ProviderError::Transient),
        (limited().headers(&no), rate_limited(None)),
        (
            limited().headers(&[no[0], ("retry-after", "5")]),
            rate_limited(Some(5.0)),
        ),
        (
            overloaded().headers(&[("retry-after", "5"), no[0]]),
            ProviderError::Transient,
        ),
    ] {
        let r = R::new([reply]);
        let (end, ..) = end_of(&r, RetryPolicy::Standard).await;
        assert_eq!(end, Event::Error(error));
        assert_eq!(r.cl.seen().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn t36_claudes_word_for_another_try_adds_none() {
    let yes = [("x-should-retry", "true")];
    let r = R::new([body(400, "invalid_request_error", "No.").headers(&yes)]);
    let (end, ..) = end_of(&r, RetryPolicy::Standard).await;
    assert_eq!(end, Event::Error(invalid("No.")));
    let r = R::new(vec![limited().headers(&yes); 5]);
    let (end, ..) = end_of(&r, RetryPolicy::Standard).await;
    assert_eq!(end, Event::Error(rate_limited(None)));
    assert_eq!(r.cl.seen().len(), 5);
}

#[tokio::test(start_paused = true)]
async fn t36_how_long_claude_asks_to_wait() {
    for refused in [limited, overloaded] {
        for (value, wait) in [
            ("0", 0.0),
            ("7", 7.0),
            ("2.5", 2.5),
            ("300", 300.0),
            ("Thu, 31 Dec 2026 12:00:00 GMT", 1.0),
            ("-1", 1.0),
            ("abc", 1.0),
            ("", 1.0),
            ("NaN", 1.0),
            ("inf", 1.0),
        ] {
            for (name, flag) in [("x-should-retry", "true"), ("request-id", "x")] {
                let reply = refused().headers(&[("retry-after", value), (name, flag)]);
                let r = R::new([reply, says("Here.")]);
                let (events, _) = r.run_simple().await;
                assert!(close(r.gaps()[0], wait), "{value:?}: {:?}", r.gaps());
                assert!(close(retries(&events)[0].1, wait), "{value:?}");
            }
        }
    }
    let server = body(500, "api_error", "Broken.");
    for (reply, value, error) in [
        (limited(), "301", rate_limited(Some(301.0))),
        (limited(), "900", rate_limited(Some(900.0))),
        (overloaded(), "900", ProviderError::Transient),
        (server, "900", ProviderError::Transient),
    ] {
        let r = R::new([reply.headers(&[("retry-after", value)])]);
        let (end, usage, _) = end_of(&r, RetryPolicy::Standard).await;
        assert_eq!(end, Event::Error(error), "{value}");
        assert_eq!(usage.attempts, 1, "{value}: no wait");
    }
}

#[tokio::test(start_paused = true)]
async fn t36_no_other_header_changes_anything() {
    let odd = [
        ("anthropic-ratelimit-requests-remaining", "0"),
        ("anthropic-ratelimit-requests-reset", "2027-01-01T00:00:00Z"),
        ("retry-after-ms", "9000"),
        ("x-should-retry-later", "false"),
    ];
    let r = R::new([
        limited().headers(&odd),
        overloaded().headers(&odd),
        says("Here."),
    ]);
    let (end, usage, gaps) = end_of(&r, RetryPolicy::Standard).await;
    assert!(matches!(end, Event::Finished { .. }), "{end:?}");
    assert_eq!(usage.attempts, 3);
    assert!(close(gaps[0], 1.0) && close(gaps[1], 2.0), "{gaps:?}");
}

#[tokio::test(start_paused = true)]
async fn t42_no_other_model_steps_in() {
    let first = start(OPUS, &usage(10, 0, 0, 1));
    let inside = stream(&[first, error_event("overloaded_error", "Overloaded")]);
    let mut script = vec![answer(&[text("Well,")], "refusal")];
    script.extend(vec![overloaded(); 5]);
    script.push(body(404, "not_found_error", "model: claude-opus-5-6"));
    script.extend(vec![inside; 5]);
    let r = R::new(script);
    let declined = ProviderError::Declined {
        category: None,
        explanation: None,
    };
    for error in [
        declined,
        ProviderError::Transient,
        ProviderError::ModelNotFound,
        ProviderError::Transient,
    ] {
        let (events, _) = r.run_simple().await;
        assert_eq!(last(&events), &Event::Error(error));
    }
    let seen = r.cl.seen();
    assert_eq!((seen.len(), r.cl.left()), (12, 0));
    for one in &seen {
        assert_eq!(one.json()["model"], OPUS);
        assert_eq!(one.body, seen[0].body, "the same request every time");
        assert!(!one.text().contains("fallback"));
        assert_eq!(one.headers, seen[0].headers);
    }
}

/// Gemini's answer of the same kind: the status, or one it also knows, and the same delay.
fn geminis(status: u16, retry_after: Option<&str>) -> FakeExchange {
    let mut body = error_body("synthetic-503");
    if status == 429 {
        body = error_body("synthetic-429-per-minute");
        let details = body["error"]["details"].as_array_mut().expect("details");
        details.retain(|d| d["@type"] != "type.googleapis.com/google.rpc.RetryInfo");
    }
    let headers: Vec<(&str, &str)> = retry_after
        .map(|v| ("retry-after", v))
        .into_iter()
        .collect();
    let text = body.to_string().into_bytes();
    p13::steps(status, &headers, vec![BodyStep::Chunk(text)])
}

#[tokio::test(start_paused = true)]
async fn t45_the_other_policies_are_geminis() {
    for (status, known) in [
        (429, 429),
        (500, 500),
        (502, 502),
        (503, 503),
        (504, 504),
        (408, 503),
        (409, 503),
        (529, 503),
    ] {
        for after in [
            None,
            Some("0"),
            Some("7"),
            Some("60"),
            Some("61"),
            Some("301"),
        ] {
            for retry in [RetryPolicy::Standard, RetryPolicy::Judge, RetryPolicy::None] {
                let what = format!("{status} {after:?} {retry:?}");
                let headers: Vec<(&str, &str)> =
                    after.map(|v| ("retry-after", v)).into_iter().collect();
                let reply = error(status, "api_error", "Try again.").headers(&headers);
                let r = R::new(vec![reply; 5]);
                let (events, claude) = r.run(asking(retry)).await;
                let gm = H::new(vec![geminis(known, after); 5]);
                let request = CallRequest {
                    retry,
                    ..p13::simple()
                };
                let (gemini_events, gemini) = gm.run(request).await;
                assert_eq!(last(&events), last(&gemini_events), "{what}");
                assert_eq!(claude.attempts, gemini.attempts, "{what}");
                assert_eq!(r.gaps().len(), gm.gaps().len(), "{what}");
                for (ours, theirs) in r.gaps().iter().zip(gm.gaps()) {
                    assert!(close(*ours, theirs), "{what}: {ours} {theirs}");
                }
                let waits = |usage: &Usage| {
                    let failures = usage.failures.iter().map(|failed| failed.retry_after_ms);
                    failures.collect::<Vec<_>>()
                };
                assert_eq!(waits(&claude), waits(&gemini), "{what}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t45_the_kind_is_the_same_under_every_policy() {
    for retry in [RetryPolicy::Judge, RetryPolicy::None] {
        for (what, reply, error, requests) in table() {
            let tries = if what == "429" && retry == RetryPolicy::Judge {
                2
            } else {
                1
            };
            let r = R::new(vec![reply; tries]);
            let (end, ..) = end_of(&r, retry).await;
            assert_eq!(end, Event::Error(error), "{what} {retry:?} {requests}");
            assert_eq!(r.cl.seen().len(), tries, "{what} {retry:?}");
        }
        let said = [
            start(OPUS, &usage(10, 0, 0, 1)),
            error_event("overloaded_error", "Overloaded"),
        ];
        let r = R::new([stream(&said)]);
        let (end, ..) = end_of(&r, retry).await;
        assert_eq!(end, Event::Error(ProviderError::Transient), "{retry:?}");
    }
}

/// A check waits a minute at most, and only once.
#[tokio::test(start_paused = true)]
async fn t45_a_check_waits_as_long_as_a_check_may() {
    let r = R::new([limited(), says("yes")]);
    let (end, usage, gaps) = end_of(&r, RetryPolicy::Judge).await;
    assert!(matches!(end, Event::Finished { .. }), "{end:?}");
    assert_eq!(usage.attempts, 2);
    assert!(close(gaps[0], 60.0), "{gaps:?}");
    let whole: Vec<Value> = events(&[text("yes")], "end_turn");
    let r = R::new([stream(&whole)]);
    let (_, usage, _) = end_of(&r, RetryPolicy::None).await;
    assert_eq!(usage.attempts, 1);
}
