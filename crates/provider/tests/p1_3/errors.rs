//! Status and finish-reason mapping (T-P1.3-46 to 49, 51, 68, 78, 112).

use serde_json::{Value, json};
use svapna_provider::{AuthCause, Event, FinishKind, KeyStore as _, ProviderError};

use super::support::{
    H, chunk, error_body, last, raw, respond, retries, sse, sse_variant, text_of, tool_calls,
    usage_event,
};

fn rejected() -> ProviderError {
    ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    }
}

/// Runs one exchange followed by a success that must never be used.
async fn one(exchange: svapna_provider::FakeExchange) -> (Vec<Event>, H) {
    let h = H::new(vec![exchange, respond("synthetic-text-answer")]);
    let (events, _) = h.run_simple().await;
    (events, h)
}

/// T-P1.3-46 and 68: every E5 status, none retried (A7, A10, E5, V6).
#[tokio::test(start_paused = true)]
async fn t46_t68_statuses() {
    let message = error_body("synthetic-400-invalid-argument")["error"]["message"]
        .as_str()
        .expect("message")
        .to_owned();
    let cases = [
        ("synthetic-400-api-key-invalid", rejected()),
        ("synthetic-401", rejected()),
        ("synthetic-403", rejected()),
        (
            "synthetic-400-invalid-argument",
            ProviderError::InvalidRequest { message },
        ),
        ("synthetic-404", ProviderError::ModelNotFound),
        ("synthetic-402", ProviderError::QuotaExhausted),
    ];
    for (name, want) in cases {
        let (events, h) = one(respond(name)).await;
        assert!(retries(&events).is_empty(), "{name}");
        let u = usage_event(&events).expect("usage");
        assert_eq!(
            (u.attempts, u.input_tokens, u.complete),
            (1, None, false),
            "{name}"
        );
        assert_eq!(last(&events), &Event::Error(want), "{name}");
        assert_eq!(h.requests().len(), 1, "{name}");
    }
    let (events, _) = one(respond("synthetic-418")).await;
    match last(&events) {
        Event::Error(ProviderError::InvalidRequest { message }) => {
            assert!(message.contains("418"), "{message}");
        }
        other => panic!("418: {other:?}"),
    }
}

/// T-P1.3-47: `invalidRequest` never carries the request or the key (E5, N2, V30).
#[tokio::test(start_paused = true)]
async fn t47_invalid_request_text() {
    let canary_text = "REQUEST-CANARY-5e1d";
    let h = H::new(vec![]);
    let key = h.key.clone();
    let bodies = vec![
        raw(400, &["<html>Bad Request</html>"]),
        raw(400, &[""]),
        raw(
            400,
            &[&json!({ "error": { "code": 400, "message": format!("API key {key} is not valid here") } })
                .to_string()],
        ),
        raw(
            400,
            &[&json!({ "error": { "code": 400, "message": format!("url key={}", super::support::percent_all(&key)) } })
                .to_string()],
        ),
    ];
    let mut script = bodies;
    script.push(respond("synthetic-text-answer"));
    let h2 = H::new(script);
    // The bodies above quote the first harness's key: store it here too.
    h2.keys
        .set(
            &super::support::entry(),
            &svapna_protocol::Secret::new(key.clone()),
        )
        .expect("set");
    for i in 0..4 {
        let (events, _) = h2
            .run(super::support::request(vec![super::support::user(
                canary_text,
            )]))
            .await;
        let Event::Error(ProviderError::InvalidRequest { message }) = last(&events) else {
            panic!("case {i}: {events:?}");
        };
        assert!(!message.is_empty(), "case {i}");
        assert!(!message.contains(canary_text), "case {i}: {message}");
        assert!(
            super::support::leak(message, &key).is_none(),
            "case {i}: {message}"
        );
        assert!(
            !message.contains("<html>"),
            "case {i}: body bytes in {message}"
        );
        if i >= 2 {
            assert!(message.contains("[redacted]"), "case {i}: {message}");
        }
    }
}

fn finish(reason: &str) -> svapna_provider::FakeExchange {
    sse(&[
        chunk(
            &json!([{ "text": "x" }]),
            None,
            Some(&json!({ "promptTokenCount": 5 })),
        ),
        chunk(
            &json!([{ "text": "" }]),
            Some(reason),
            Some(
                &json!({ "promptTokenCount": 5, "candidatesTokenCount": 1, "totalTokenCount": 6 }),
            ),
        ),
    ])
}

/// T-P1.3-48: every E6 finish-reason class (A7, E6, V21).
#[tokio::test(start_paused = true)]
async fn t48_finish_reasons() {
    let finished = [
        "STOP",
        "MAX_TOKENS",
        "CONTINUATION",
        "OTHER",
        "ESCALATION",
        "FINISH_REASON_UNSPECIFIED",
        "ZZ_NEW_REASON",
    ];
    let blocked = [
        "SAFETY",
        "RECITATION",
        "BLOCKLIST",
        "PROHIBITED_CONTENT",
        "SPII",
        "IMAGE_SAFETY",
        "IMAGE_PROHIBITED_CONTENT",
        "IMAGE_RECITATION",
        "IMAGE_OTHER",
        "IMAGE_ZZ_NEW",
        "LANGUAGE",
        "NO_IMAGE",
        "PUP_LIMITED_DISABLED",
    ];
    let mut cases: Vec<(String, Event)> = Vec::new();
    for r in finished {
        cases.push((
            r.to_owned(),
            Event::Finished {
                reason: r.to_owned(),
                kind: match r {
                    "STOP" => FinishKind::Answered,
                    "MAX_TOKENS" => FinishKind::CutOff,
                    _ => FinishKind::Other,
                },
            },
        ));
    }
    for r in blocked {
        cases.push((
            r.to_owned(),
            Event::Error(ProviderError::Blocked {
                reason: r.to_owned(),
            }),
        ));
    }
    for r in [
        "MALFORMED_FUNCTION_CALL",
        "UNEXPECTED_TOOL_CALL",
        "TOO_MANY_TOOL_CALLS",
    ] {
        cases.push((r.to_owned(), Event::Error(ProviderError::MalformedToolCall)));
    }
    cases.push((
        "MISSING_THOUGHT_SIGNATURE".to_owned(),
        Event::Error(ProviderError::InvalidRequest {
            message: "missing thought signature (svapna bug)".to_owned(),
        }),
    ));
    cases.push((
        "MALFORMED_RESPONSE".to_owned(),
        Event::Error(ProviderError::Transient),
    ));
    for (reason, want) in cases {
        let (events, h) = one(finish(&reason)).await;
        assert_eq!(last(&events), &want, "{reason}");
        let u = usage_event(&events).expect("usage");
        assert_eq!((u.attempts, u.complete), (1, true), "{reason}");
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        assert_eq!(h.requests().len(), 1, "{reason}: retried");
    }
}

/// T-P1.3-48: the per-class fixtures map the same way (E6).
#[tokio::test(start_paused = true)]
async fn t48_finish_fixtures() {
    for (name, want) in [
        (
            "synthetic-finish-safety",
            Event::Error(ProviderError::Blocked {
                reason: "SAFETY".to_owned(),
            }),
        ),
        (
            "synthetic-finish-max-tokens",
            Event::Finished {
                reason: "MAX_TOKENS".to_owned(),
                kind: FinishKind::CutOff,
            },
        ),
        (
            "synthetic-finish-malformed-function-call",
            Event::Error(ProviderError::MalformedToolCall),
        ),
        (
            "synthetic-finish-missing-thought-signature",
            Event::Error(ProviderError::InvalidRequest {
                message: "missing thought signature (svapna bug)".to_owned(),
            }),
        ),
        (
            "synthetic-finish-malformed-response",
            Event::Error(ProviderError::Transient),
        ),
        (
            "synthetic-finish-other",
            Event::Finished {
                reason: "OTHER".to_owned(),
                kind: FinishKind::Other,
            },
        ),
    ] {
        let (events, _) = one(respond(name)).await;
        assert_eq!(last(&events), &want, "{name}");
    }
}

/// T-P1.3-49 and 78: blocked prompts and blocked answers report usage (A13, E6, I7).
#[tokio::test(start_paused = true)]
async fn t49_t78_blocked_usage() {
    let (events, _) = one(respond("synthetic-prompt-blocked")).await;
    let u = usage_event(&events).expect("usage");
    assert_eq!(
        (u.input_tokens, u.output_tokens, u.total_tokens, u.complete),
        (Some(25), Some(0), Some(25), true)
    );
    assert_eq!(
        last(&events),
        &Event::Error(ProviderError::Blocked {
            reason: "PROHIBITED_CONTENT".to_owned()
        })
    );
    for reason in ["SAFETY", "BLOCKLIST", "OTHER"] {
        let (events, _) = one(sse_variant("synthetic-prompt-blocked", |v| {
            v[0]["promptFeedback"]["blockReason"] = json!(reason);
        }))
        .await;
        assert_eq!(
            last(&events),
            &Event::Error(ProviderError::Blocked {
                reason: reason.to_owned()
            })
        );
    }
    let (events, _) = one(respond("synthetic-finish-safety")).await;
    let u = usage_event(&events).expect("usage");
    assert_eq!(
        (u.input_tokens, u.output_tokens, u.total_tokens, u.complete),
        (Some(120), Some(10), Some(130), true)
    );
    let (events, _) = one(sse_variant("synthetic-finish-safety", |v| {
        for c in v.iter_mut() {
            c.as_object_mut().expect("chunk").remove("usageMetadata");
        }
    }))
    .await;
    let u = usage_event(&events).expect("usage");
    assert_eq!((u.input_tokens, u.output_tokens), (None, None));
}

/// T-P1.3-51: a malformed-call finish suppresses the call in its chunk (V20, N4).
#[tokio::test(start_paused = true)]
async fn t51_malformed_finish_suppresses_call() {
    let (events, _) = one(sse(&[
        chunk(&json!([{ "text": "ok" }]), None, None),
        chunk(
            &json!([{ "functionCall": { "name": "t", "args": { "a": 1 } } }]),
            Some("MALFORMED_FUNCTION_CALL"),
            None,
        ),
    ]))
    .await;
    assert!(tool_calls(&events).is_empty(), "{events:?}");
    assert_eq!(text_of(&events), "ok");
    assert_eq!(
        last(&events),
        &Event::Error(ProviderError::MalformedToolCall)
    );
}

/// T-P1.3-112: a 3xx is `invalidRequest` with its status, never followed (V16).
#[tokio::test(start_paused = true)]
async fn t112_redirects() {
    for status in [301_u16, 302, 307, 308] {
        let exchange = super::support::steps(
            status,
            &[("location", "https://elsewhere.example/steal")],
            vec![],
        );
        let (events, h) = one(exchange).await;
        let Event::Error(ProviderError::InvalidRequest { message }) = last(&events) else {
            panic!("{status}: {events:?}");
        };
        assert!(message.contains(&status.to_string()), "{status}: {message}");
        assert_eq!(h.requests().len(), 1, "{status}");
    }
    let body: Value = error_body("synthetic-503");
    assert!(body.get("error").is_some());
}
