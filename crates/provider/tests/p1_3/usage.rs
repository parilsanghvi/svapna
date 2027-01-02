//! Usage and dropping the stream (T-P1.3-70 to 73, 103 to 107).

use serde_json::{Value, json};
use svapna_provider::{BodyStep, Event, FakeExchange, GeminiOptions, Provider as _};

use super::support::{
    H, MODEL, chunk, event, last, pass, respond, simple, sse, steps, usage_event,
};

/// T-P1.3-70: dropping mid-response lets go of the transport at once (A11, I1, V8).
#[tokio::test(start_paused = true)]
async fn t70_drop_mid_response() {
    let a = event(&chunk(&json!([{ "text": "a" }]), None, None));
    let b = event(&chunk(
        &json!([{ "text": "b" }]),
        None,
        Some(&json!({ "promptTokenCount": 9, "candidatesTokenCount": 2 })),
    ));
    let h = H::new(vec![steps(
        200,
        &[],
        vec![
            BodyStep::Chunk(a.into_bytes()),
            BodyStep::Chunk(b.into_bytes()),
            BodyStep::Stall,
        ],
    )]);
    let call = h.provider.call(simple(), pass());
    let mut events = call.events;
    let mut deltas = 0;
    while deltas < 2 {
        if let Some(Event::TextDelta { .. }) = events.next().await {
            deltas += 1;
        }
    }
    assert_eq!(h.fake.in_flight(), 1);
    let t0 = tokio::time::Instant::now();
    drop(events);
    assert_eq!(h.fake.in_flight(), 0, "the body was not dropped");
    assert_eq!(t0.elapsed(), std::time::Duration::ZERO);
    let u = call.usage.get();
    assert_eq!(
        (
            u.attempts,
            u.complete,
            u.input_tokens,
            u.output_tokens,
            u.total_tokens
        ),
        (1, false, Some(9), Some(2), Some(0))
    );
}

/// T-P1.3-71: dropping during a back-off wait sends nothing more (A11, I1).
#[tokio::test(start_paused = true)]
async fn t71_drop_during_backoff() {
    let h = H::new(vec![
        super::support::variant("synthetic-429-per-minute", |b| {
            for d in b["error"]["details"].as_array_mut().expect("details") {
                if d.get("retryDelay").is_some() {
                    d["retryDelay"] = json!("30s");
                }
            }
        }),
        respond("synthetic-text-answer"),
    ]);
    let call = h.provider.call(simple(), pass());
    let mut events = call.events;
    loop {
        if let Some(Event::Retrying { .. }) = events.next().await {
            break;
        }
    }
    drop(events);
    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    assert_eq!(h.requests().len(), 1);
    assert_eq!(h.fake.in_flight(), 0);
    let u = call.usage.get();
    assert_eq!((u.attempts, u.complete, u.input_tokens), (1, false, None));
}

/// T-P1.3-72: dropping while waiting for headers, and during countTokens (I1, A11).
#[tokio::test(start_paused = true)]
async fn t72_drop_waiting() {
    let h = H::new(vec![FakeExchange::Stall]);
    let call = h.provider.call(simple(), pass());
    let mut events = call.events;
    let poll = tokio::time::timeout(std::time::Duration::from_secs(10), events.next()).await;
    assert!(poll.is_err(), "an event before any response: {poll:?}");
    assert_eq!(h.fake.in_flight(), 1);
    drop(events);
    assert_eq!(h.fake.in_flight(), 0);
    assert_eq!(call.usage.get().attempts, 1);

    let h = H::with_tpm(vec![FakeExchange::Stall], &[(MODEL, 1)]);
    let call = h.provider.call(simple(), pass());
    let mut events = call.events;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(10), events.next()).await;
    assert_eq!(h.count_requests().len(), 1);
    drop(events);
    assert_eq!(h.fake.in_flight(), 0);
    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    assert!(h.stream_requests().is_empty());
    assert_eq!(call.usage.get().attempts, 0);
}

/// T-P1.3-73: the usage handle after a normal finish, and before the first poll (I8).
#[tokio::test(start_paused = true)]
async fn t73_usage_handle() {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let call = h.provider.call(simple(), pass());
    let handle = call.usage.clone();
    let events = call.events.collect().await;
    let u = usage_event(&events).expect("usage");
    assert_eq!(handle.get(), u);
    assert_eq!(handle.get(), u);
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let call = h.provider.call(simple(), pass());
    drop(call.events);
    let u = call.usage.get();
    assert_eq!(u32::try_from(h.requests().len()).expect("n"), u.attempts);
    assert!(!u.complete);
}

fn with_usage(meta: &Value) -> FakeExchange {
    sse(&[chunk(&json!([{ "text": "x" }]), Some("STOP"), Some(meta))])
}

async fn tokens(exchange: FakeExchange) -> (Option<u64>, Option<u64>, Option<u64>) {
    let h = H::new(vec![exchange]);
    let (events, _) = h.run_simple().await;
    let u = usage_event(&events).expect("usage");
    (u.input_tokens, u.output_tokens, u.total_tokens)
}

/// T-P1.3-103: usage mapping (I7, V8).
#[tokio::test(start_paused = true)]
async fn t103_usage_mapping() {
    let full = json!({ "promptTokenCount": 100, "toolUsePromptTokenCount": 20,
        "candidatesTokenCount": 50, "thoughtsTokenCount": 30, "totalTokenCount": 205,
        "cachedContentTokenCount": 77 });
    assert_eq!(
        tokens(with_usage(&full)).await,
        (Some(120), Some(80), Some(205))
    );
    let partial =
        json!({ "promptTokenCount": 100, "candidatesTokenCount": 50, "totalTokenCount": 150 });
    assert_eq!(
        tokens(with_usage(&partial)).await,
        (Some(100), Some(50), Some(150))
    );
    assert_eq!(
        tokens(with_usage(&json!({}))).await,
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(tokens(with_usage(&Value::Null)).await, (None, None, None));
    let absent = sse(&[chunk(&json!([{ "text": "x" }]), Some("STOP"), None)]);
    assert_eq!(tokens(absent).await, (None, None, None));
    let big = 1_u64 << 40;
    let large =
        json!({ "promptTokenCount": big, "candidatesTokenCount": big, "totalTokenCount": big * 2 });
    assert_eq!(
        tokens(with_usage(&large)).await,
        (Some(big), Some(big), Some(big * 2))
    );
}

/// T-P1.3-104: usage merged per field across chunks (V7, V8).
#[tokio::test(start_paused = true)]
async fn t104_usage_across_chunks() {
    let early = |m: Value| chunk(&json!([{ "text": "a" }]), None, Some(&m));
    let fin = |m: Option<Value>| chunk(&json!([{ "text": "b" }]), Some("STOP"), m.as_ref());
    let a = sse(&[
        early(json!({ "promptTokenCount": 5 })),
        fin(Some(
            json!({ "promptTokenCount": 6, "candidatesTokenCount": 3, "totalTokenCount": 9 }),
        )),
    ]);
    assert_eq!(tokens(a).await, (Some(6), Some(3), Some(9)));
    let b = sse(&[
        early(json!({ "promptTokenCount": 5, "candidatesTokenCount": 3, "totalTokenCount": 8 })),
        fin(Some(json!({ "promptTokenCount": 6 }))),
    ]);
    assert_eq!(tokens(b).await, (Some(6), Some(3), Some(8)));
    let h = H::new(vec![sse(&[
        early(json!({ "promptTokenCount": 5, "totalTokenCount": 5 })),
        fin(None),
    ])]);
    let (events, _) = h.run_simple().await;
    let u = usage_event(&events).expect("usage");
    assert_eq!((u.input_tokens, u.complete), (Some(5), true));
}

/// T-P1.3-105: `modelVersion` (I4, G6).
#[tokio::test(start_paused = true)]
async fn t105_model_version() {
    let mut no_version = chunk(&json!([{ "text": "x" }]), Some("STOP"), None);
    no_version
        .as_object_mut()
        .expect("chunk")
        .remove("modelVersion");
    let mut v1 = chunk(&json!([{ "text": "x" }]), None, None);
    v1["modelVersion"] = json!("v-one");
    let mut v2 = chunk(&json!([{ "text": "y" }]), Some("STOP"), None);
    v2["modelVersion"] = json!("v-two");
    for (exchange, want) in [
        (
            respond("synthetic-text-answer"),
            Some("gemini-4-hydrogen-001"),
        ),
        (sse(&[no_version]), None),
        (sse(&[v1, v2]), Some("v-two")),
    ] {
        let h = H::new(vec![exchange]);
        let (events, _) = h.run_simple().await;
        assert_eq!(
            usage_event(&events)
                .expect("usage")
                .model_version
                .as_deref(),
            want
        );
    }
}

/// T-P1.3-106: attempts accounting (I8, V9).
#[tokio::test(start_paused = true)]
async fn t106_attempts() {
    let h = H::with_tpm(
        vec![
            super::support::raw(200, &["{\"totalTokens\": 1}"]),
            respond("synthetic-text-answer"),
        ],
        &[(MODEL, 1)],
    );
    let (_, u) = h.run_simple().await;
    assert_eq!(
        (u.attempts, h.requests().len()),
        (1, 2),
        "countTokens counted"
    );
    let h = H::new(vec![
        FakeExchange::ConnectError,
        respond("synthetic-text-answer"),
    ]);
    let (_, u) = h.run_simple().await;
    assert_eq!(u.attempts, 2, "a refused connection is an attempt (V9)");
    // Two concurrent calls keep their own counters.
    let busy = H::new(
        (0..5)
            .map(|_| respond("synthetic-429-per-minute"))
            .collect(),
    );
    let quick = H::new(vec![respond("synthetic-text-answer")]);
    let (a, b) = tokio::join!(busy.run_simple(), quick.run_simple());
    assert_eq!((a.1.attempts, b.1.attempts), (5, 1));
}

/// T-P1.3-107: `usage` on endings with no 2xx stream (V6).
#[tokio::test(start_paused = true)]
async fn t107_usage_without_stream() {
    for (script, attempts) in [
        (vec![respond("synthetic-429-per-day")], 1),
        (vec![respond("synthetic-401")], 1),
        ((0..5).map(|_| respond("synthetic-503")).collect(), 5),
    ] {
        let h = H::build(script, GeminiOptions::default(), true, 0.0);
        let (events, _) = h.run_simple().await;
        let u = usage_event(&events).expect("usage");
        assert_eq!(
            (
                u.input_tokens,
                u.output_tokens,
                u.total_tokens,
                u.attempts,
                u.complete
            ),
            (None, None, None, attempts, false)
        );
        assert!(matches!(last(&events), Event::Error(_)));
    }
}
