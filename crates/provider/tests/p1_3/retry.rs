//! Back-off and retries (T-P1.3-15 to 26, 37 to 45, 116, 118 to 121, T-POL1-01 and 02).

use serde_json::{Value, json};
use svapna_provider::{BodyStep, Event, FakeExchange, GeminiOptions, ProviderError, RetryReason};

use super::support::{
    H, close, error_body, last, raw, respond, retries, sse, steps, text_of, usage_event, variant,
};

fn set_delay(body: &mut Value, delay: Option<&str>) {
    let details = body["error"]["details"].as_array_mut().expect("details");
    details.retain(|d| d["@type"] != json!("type.googleapis.com/google.rpc.RetryInfo"));
    if let Some(d) = delay {
        details
            .push(json!({ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": d }));
    }
}

fn per_minute(delay: Option<&str>) -> FakeExchange {
    variant("synthetic-429-per-minute", |b| set_delay(b, delay))
}

fn fixture_delay(name: &str) -> f64 {
    let body = error_body(name);
    let d = body["error"]["details"]
        .as_array()
        .expect("details")
        .iter()
        .find_map(|d| d["retryDelay"].as_str())
        .expect("retryDelay")
        .trim_end_matches('s')
        .parse::<f64>()
        .expect("seconds");
    assert!(d > 0.0);
    d
}

fn rate_limited(after: Option<f64>) -> Event {
    Event::Error(ProviderError::RateLimited {
        retry_after_seconds: after,
    })
}

/// T-P1.3-15: per-minute 429 with a server delay, to the attempt cap (A4, E2, V2).
#[tokio::test(start_paused = true)]
async fn t15_per_minute_with_delay_to_cap() {
    let d = fixture_delay("synthetic-429-per-minute");
    let h = H::new(
        (0..6)
            .map(|_| respond("synthetic-429-per-minute"))
            .collect(),
    );
    let (events, _) = h.run_simple().await;
    let r = retries(&events);
    assert_eq!(
        r.iter().map(|x| x.0).collect::<Vec<_>>(),
        vec![2, 3, 4, 5],
        "{events:?}"
    );
    assert!(
        r.iter()
            .all(|x| close(x.1, d) && x.2 == RetryReason::RateLimited)
    );
    assert!(h.gaps().iter().all(|g| close(*g, d)), "{:?}", h.gaps());
    let u = usage_event(&events).expect("usage");
    assert_eq!((u.attempts, u.input_tokens, u.complete), (5, None, false));
    assert_eq!(last(&events), &rate_limited(Some(d)));
    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    assert_eq!(h.requests().len(), 5);
    assert_eq!(h.fake.remaining(), 1);
}

/// T-P1.3-16: no server delay: full jitter within min(60, 2^n) (E2, V3, V25).
#[tokio::test(start_paused = true)]
async fn t16_full_jitter_bounds() {
    for fraction in [0.0, 1.0, 0.37] {
        let h = H::build(
            (0..5).map(|_| per_minute(None)).collect(),
            GeminiOptions::default(),
            true,
            fraction,
        );
        let (events, _) = h.run_simple().await;
        assert_eq!(h.jitter.windows(), vec![2.0, 4.0, 8.0, 16.0]);
        let waits: Vec<f64> = retries(&events).iter().map(|r| r.1).collect();
        for (n, (w, gap)) in waits.iter().zip(h.gaps()).enumerate() {
            let window = [2.0, 4.0, 8.0, 16.0][n];
            assert!(close(*w, fraction * window) || (*w - fraction * window).abs() < 0.001);
            assert!((gap - w).abs() < 0.001, "wait {w} but gap {gap}");
        }
        assert_eq!(last(&events), &rate_limited(None), "V3");
    }
}

/// T-P1.3-17: server-delay boundaries, the 60 s and 300 s caps (E2, V2).
#[tokio::test(start_paused = true)]
async fn t17_server_delay_bounds() {
    for (delay, secs) in [
        ("0s", 0.0),
        ("1.5s", 1.5),
        ("60s", 60.0),
        ("61s", 61.0),
        ("299s", 299.0),
        ("300s", 300.0),
    ] {
        let h = H::new(vec![
            per_minute(Some(delay)),
            respond("synthetic-text-answer"),
        ]);
        let (events, u) = h.run_simple().await;
        let r = retries(&events);
        assert_eq!(r.len(), 1, "{delay}: {events:?}");
        assert!(close(r[0].1, secs), "{delay}: waitSeconds {}", r[0].1);
        assert!(close(h.gaps()[0], secs), "{delay}: gap {:?}", h.gaps());
        assert_eq!(u.attempts, 2);
    }
    for (delay, secs) in [("301s", 301.0), ("3600s", 3600.0)] {
        let h = H::new(vec![
            per_minute(Some(delay)),
            respond("synthetic-text-answer"),
        ]);
        let (events, u) = h.run_simple().await;
        assert!(retries(&events).is_empty(), "{delay}");
        assert_eq!(last(&events), &rate_limited(Some(secs)), "{delay}");
        assert_eq!(u.attempts, 1);
    }
}

/// T-P1.3-18: a server delay on one 429 and none on the next.
#[tokio::test(start_paused = true)]
async fn t18_delay_then_no_delay() {
    let h = H::build(
        vec![
            per_minute(Some("5s")),
            per_minute(None),
            respond("synthetic-text-answer"),
        ],
        GeminiOptions::default(),
        true,
        1.0,
    );
    let (_, u) = h.run_simple().await;
    let g = h.gaps();
    assert!(close(g[0], 5.0) && g[1] <= 4.0 + 1e-9, "{g:?}");
    assert_eq!(u.attempts, 3);
}

/// T-P1.3-19: a per-day 429 stops at once (A4, E2, V6).
#[tokio::test(start_paused = true)]
async fn t19_per_day() {
    let h = H::new(vec![
        respond("synthetic-429-per-day"),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    assert!(retries(&events).is_empty(), "retried: {events:?}");
    let u = usage_event(&events).expect("usage");
    assert_eq!((u.attempts, u.input_tokens, u.complete), (1, None, false));
    assert_eq!(last(&events), &Event::Error(ProviderError::QuotaExhausted));
    tokio::time::sleep(std::time::Duration::from_hours(24)).await;
    assert_eq!(h.requests().len(), 1);
}

fn violation(qid: &str, metric: &str) -> Value {
    json!({ "quotaId": qid, "quotaMetric": metric })
}

fn quota_body(violations: &[Value]) -> FakeExchange {
    raw(
        429,
        &[&json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
            "details": [{ "@type": "type.googleapis.com/google.rpc.QuotaFailure", "violations": violations }] } })
        .to_string()],
    )
}

/// T-P1.3-20 and 21: per-day wins over per-minute, the window named in the quota id or metric (E2).
#[tokio::test(start_paused = true)]
async fn t20_t21_classification() {
    let day_id = violation(
        "GenerateRequestsPerDayPerProjectPerModel-FreeTier",
        "m/requests",
    );
    let min_id = violation(
        "GenerateRequestsPerMinutePerProjectPerModel-FreeTier",
        "m/requests",
    );
    let day_metric = violation("GenerateRequests-FreeTier", "m/requests_per_day");
    let min_metric = violation("GenerateRequests-FreeTier", "m/requests_per_minute");
    for v in [
        vec![day_id.clone(), min_id.clone()],
        vec![min_id.clone(), day_id.clone()],
        vec![day_metric],
    ] {
        let h = H::new(vec![quota_body(&v), respond("synthetic-text-answer")]);
        let (events, u) = h.run_simple().await;
        assert_eq!(
            last(&events),
            &Event::Error(ProviderError::QuotaExhausted),
            "{v:?}"
        );
        assert_eq!(u.attempts, 1);
    }
    for v in [vec![min_id], vec![min_metric]] {
        let h = H::new(vec![quota_body(&v), respond("synthetic-text-answer")]);
        let (events, u) = h.run_simple().await;
        assert_eq!(retries(&events)[0].2, RetryReason::RateLimited, "{v:?}");
        assert_eq!(u.attempts, 2);
    }
}

/// T-P1.3-22: an unclassifiable 429 backs off, then quota exhausted (E2, V4).
#[tokio::test(start_paused = true)]
async fn t22_unclassifiable() {
    let bodies: Vec<(&str, String)> = vec![
        ("fixture", String::new()),
        (
            "no QuotaFailure",
            json!({ "error": { "code": 429, "details": [{ "@type": "type.googleapis.com/google.rpc.Help" }] } })
                .to_string(),
        ),
        (
            "per-hour window",
            json!({ "error": { "code": 429, "details": [{ "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                "violations": [{ "quotaId": "GenerateRequestsPerHour", "quotaMetric": "m/requests" }] }] } })
            .to_string(),
        ),
        ("empty object", "{}".to_owned()),
        ("empty body", String::new()),
        ("html", "<html><body>Too many requests</body></html>".to_owned()),
    ];
    for (what, body) in bodies {
        let one = || {
            if what == "fixture" {
                respond("synthetic-429-unclassifiable")
            } else {
                raw(429, &[&body])
            }
        };
        let h = H::new((0..5).map(|_| one()).collect());
        let (events, _) = h.run_simple().await;
        let r = retries(&events);
        assert_eq!(r.len(), 4, "{what}: {events:?}");
        assert!(r.iter().all(|x| x.2 == RetryReason::QuotaUnclear), "{what}");
        assert_eq!(usage_event(&events).expect("usage").attempts, 5, "{what}");
        assert_eq!(
            last(&events),
            &Event::Error(ProviderError::QuotaExhausted),
            "{what}"
        );
    }
}

/// T-P1.3-23: an unclassifiable 429 with a server delay (V4).
#[tokio::test(start_paused = true)]
async fn t23_unclassifiable_with_delay() {
    let with = |d: &str| {
        variant("synthetic-429-unclassifiable", |b| {
            b["error"]["details"] =
                json!([{ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": d }]);
        })
    };
    let h = H::new((0..5).map(|_| with("7s")).collect());
    let (events, _) = h.run_simple().await;
    assert!(h.gaps().iter().all(|g| close(*g, 7.0)), "{:?}", h.gaps());
    assert_eq!(retries(&events).len(), 4);
    assert_eq!(last(&events), &Event::Error(ProviderError::QuotaExhausted));
    let h = H::new(vec![with("301s"), respond("synthetic-text-answer")]);
    let (events, u) = h.run_simple().await;
    assert!(retries(&events).is_empty(), "retried: {events:?}");
    assert_eq!(last(&events), &Event::Error(ProviderError::QuotaExhausted));
    assert_eq!(u.attempts, 1);
}

/// T-P1.3-24 and 25: a 429 then success; four 429s then success (A4, E2, I8).
#[tokio::test(start_paused = true)]
async fn t24_t25_then_success() {
    for n in [1_u32, 4] {
        let mut script: Vec<FakeExchange> = (0..n).map(|_| per_minute(None)).collect();
        script.push(respond("synthetic-text-answer"));
        let h = H::new(script);
        let (events, _) = h.run_simple().await;
        assert_eq!(u32::try_from(retries(&events).len()).expect("len"), n);
        let u = usage_event(&events).expect("usage");
        assert_eq!(u.attempts, n + 1);
        assert_eq!(
            u.input_tokens,
            Some(12),
            "tokens from the producing attempt"
        );
        assert_eq!(text_of(&events), "Hello, world!");
        assert!(matches!(last(&events), Event::Finished { .. }));
    }
}

/// T-P1.3-26: classification changes during a call.
#[tokio::test(start_paused = true)]
async fn t26_minute_then_day() {
    let h = H::new(vec![
        per_minute(None),
        respond("synthetic-429-per-day"),
        respond("synthetic-text-answer"),
    ]);
    let (events, u) = h.run_simple().await;
    assert_eq!(retries(&events).len(), 1);
    assert_eq!(last(&events), &Event::Error(ProviderError::QuotaExhausted));
    assert_eq!(u.attempts, 2);
}

/// Makes one failed attempt.
type Failing = fn() -> FakeExchange;

fn e503() -> FakeExchange {
    respond("synthetic-503")
}

fn refused() -> FakeExchange {
    FakeExchange::ConnectError
}

fn answer() -> FakeExchange {
    respond("synthetic-text-answer")
}

/// A 2xx with no body.
fn empty() -> FakeExchange {
    raw(200, &[])
}

/// A 429 whose body breaks off, so nothing says which limit it was (V9).
fn half_429() -> FakeExchange {
    let body = error_body("synthetic-429-per-minute")
        .to_string()
        .into_bytes();
    let half = body[..body.len() / 2].to_vec();
    steps(429, &[], vec![BodyStep::Chunk(half), BodyStep::Fail])
}

/// The headers come and the body never starts.
fn silent() -> FakeExchange {
    steps(200, &[], vec![BodyStep::Stall])
}

/// The first four back-off windows, in seconds (E2).
const WINDOWS: [f64; 4] = [2.0, 4.0, 8.0, 16.0];

/// T-POL1-01 a to d, T-P1.3-37, 40 and 44 (TA1, TA2, V9): five attempts whatever the failure, then `transient`, and nothing more in the next hour.
#[tokio::test(start_paused = true)]
async fn pol1_t01_five_attempts_then_stop() {
    let rows: [(&str, [Failing; 5]); 5] = [
        ("503", [e503; 5]),
        ("refused", [refused; 5]),
        (
            "each 5xx",
            [
                || status_body(500),
                || status_body(502),
                || status_body(503),
                || status_body(504),
                || status_body(500),
            ],
        ),
        ("an empty 2xx", [empty; 5]),
        ("a 429 cut short", [half_429; 5]),
    ];
    for (row, failures) in rows {
        for fraction in [0.0, 1.0] {
            let mut script: Vec<FakeExchange> = failures.iter().map(|f| f()).collect();
            script.push(answer());
            let h = H::build(script, GeminiOptions::default(), true, fraction);
            let (events, _) = h.run_simple().await;
            let r = retries(&events);
            let attempts: Vec<u32> = r.iter().map(|x| x.0).collect();
            assert_eq!(attempts, [2, 3, 4, 5], "{row}: {events:?}");
            assert!(r.iter().all(|x| x.2 == RetryReason::Transient), "{row}");
            assert_eq!(h.jitter.windows(), WINDOWS, "{row}");
            for ((said, gap), window) in r.iter().map(|x| x.1).zip(h.gaps()).zip(WINDOWS) {
                assert!(close(said, fraction * window), "{row}: {r:?}");
                assert!((gap - said).abs() < 0.001, "{row}: wait {said}, gap {gap}");
            }
            let u = usage_event(&events).expect("usage");
            assert_eq!((u.attempts, u.complete), (5, false), "{row}");
            assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
            tokio::time::sleep(std::time::Duration::from_hours(1)).await;
            assert_eq!((h.requests().len(), h.fake.remaining()), (5, 1), "{row}");
        }
    }
}

/// T-POL1-01 e, T-P1.3-38 and 40: four failures, then an answer.
#[tokio::test(start_paused = true)]
async fn pol1_t01_the_fifth_attempt_answers() {
    for failure in [e503 as Failing, refused] {
        let mut script: Vec<FakeExchange> = (0..4).map(|_| failure()).collect();
        script.push(answer());
        let h = H::new(script);
        let (events, u) = h.run_simple().await;
        assert!(matches!(last(&events), Event::Finished { .. }));
        assert_eq!(text_of(&events), "Hello, world!");
        assert_eq!(u.attempts, 5);
    }
}

/// T-POL1-01 f, g (TA2, E2): a 503's own delay is kept up to 300 seconds, and a longer one ends the call at once.
#[tokio::test(start_paused = true)]
async fn pol1_t01_a_named_delay() {
    let named = |delay: &str| {
        let info =
            json!({ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay });
        variant("synthetic-503", |b| b["error"]["details"] = json!([info]))
    };
    let h = H::new(vec![named("300s"), answer()]);
    let (events, u) = h.run_simple().await;
    assert!(close(h.gaps()[0], 300.0), "{:?}", h.gaps());
    assert!(matches!(last(&events), Event::Finished { .. }));
    assert_eq!(u.attempts, 2);
    let h = H::new(vec![named("301s"), answer()]);
    let (events, _) = h.run_simple().await;
    assert!(retries(&events).is_empty(), "{events:?}");
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    assert_eq!(h.requests().len(), 1);
}

/// T-POL1-02, T-P1.3-116 and 118 (TA1, `TA1a`, V1): one counter for every kind of failure, and the latest one decides whether four or five attempts are the limit.
#[tokio::test(start_paused = true)]
async fn pol1_t02_one_counter() {
    let per_min: Failing = || per_minute(None);
    let never: Failing = || FakeExchange::Stall;
    let transient = || Some(Event::Error(ProviderError::Transient));
    let limited = || Some(rate_limited(None));
    let rows: Vec<(&str, Vec<Failing>, usize, Option<Event>)> = vec![
        (
            "a",
            vec![per_min, e503, per_min, refused, e503],
            5,
            transient(),
        ),
        ("b", vec![e503, e503, e503, e503, per_min], 5, limited()),
        ("c", vec![per_min, per_min, per_min, e503, answer], 5, None),
        ("d", vec![silent; 4], 4, transient()),
        ("d, no headers", vec![never; 4], 4, transient()),
        ("e", vec![silent, never, silent, e503, answer], 5, None),
        ("f", vec![e503, e503, e503, silent], 4, transient()),
        ("g", vec![e503, silent, e503, e503, silent], 5, transient()),
        (
            "118, 1",
            vec![e503, per_min, e503, per_min, e503],
            5,
            transient(),
        ),
        (
            "118, 2",
            vec![per_min, per_min, per_min, e503, per_min],
            5,
            limited(),
        ),
        (
            "118, 3",
            vec![e503, e503, e503, per_min, per_min],
            5,
            limited(),
        ),
    ];
    for (row, failures, attempts, end) in rows {
        let mut script: Vec<FakeExchange> = failures.iter().map(|f| f()).collect();
        script.push(answer());
        let h = H::build(script, GeminiOptions::default(), true, 1.0);
        let (events, u) = h.run_simple().await;
        assert_eq!(h.requests().len(), attempts, "{row}: {events:?}");
        assert_eq!(usize::try_from(u.attempts), Ok(attempts), "{row}");
        match end {
            Some(end) => assert_eq!(last(&events), &end, "{row}"),
            None => assert!(matches!(last(&events), Event::Finished { .. }), "{row}"),
        }
        let waits: Vec<f64> = retries(&events).iter().map(|r| r.1).collect();
        assert_eq!(waits, WINDOWS[..attempts - 1], "{row}: the shared counter");
    }
}

fn status_body(status: u16) -> FakeExchange {
    raw(
        status,
        &[&json!({ "error": { "code": status, "message": "server says no" } }).to_string()],
    )
}

/// T-P1.3-39: each retryable 5xx, and non-retryable 501 and 505 (E4, E5).
#[tokio::test(start_paused = true)]
async fn t39_statuses() {
    for status in [500_u16, 502, 503, 504] {
        let h = H::new(vec![status_body(status), respond("synthetic-text-answer")]);
        let (events, u) = h.run_simple().await;
        assert!(matches!(last(&events), Event::Finished { .. }), "{status}");
        assert_eq!(u.attempts, 2, "{status}");
    }
    for status in [501_u16, 505] {
        let h = H::new(vec![status_body(status), respond("synthetic-text-answer")]);
        let (events, u) = h.run_simple().await;
        match last(&events) {
            Event::Error(ProviderError::InvalidRequest { message }) => {
                assert!(message.contains(&status.to_string()), "{status}: {message}");
            }
            other => panic!("{status}: {other:?}"),
        }
        assert_eq!(u.attempts, 1);
    }
}

/// T-P1.3-41: a stream cut after output, and a clean end with no finishReason (A6, E4, N3, V7).
#[tokio::test(start_paused = true)]
async fn t41_stream_cut() {
    let cut = super::support::fixture("synthetic-stream-cut");
    let failing = {
        let mut r = svapna_provider::FakeResponse::from(&cut);
        r.body.push(BodyStep::Fail);
        FakeExchange::Respond(r)
    };
    for exchange in [FakeExchange::from(&cut), failing] {
        let h = H::new(vec![exchange, respond("synthetic-text-answer")]);
        let (events, _) = h.run_simple().await;
        assert_eq!(text_of(&events), "Partial answer");
        let u = usage_event(&events).expect("usage");
        assert_eq!(
            (u.complete, u.input_tokens, u.attempts),
            (false, Some(33), 1)
        );
        assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        assert_eq!(h.requests().len(), 1);
    }
}

/// T-P1.3-42: an error inside the stream surfaces at once (A6, G4, E4).
#[tokio::test(start_paused = true)]
async fn t42_in_stream_errors() {
    let pre = super::support::chunk(&json!([{ "text": "Starting" }]), None, None);
    let cases: Vec<(Value, Event)> = vec![
        (
            json!({ "code": 503, "message": "overloaded", "status": "UNAVAILABLE" }),
            Event::Error(ProviderError::Transient),
        ),
        (
            error_body("synthetic-429-per-minute")["error"].clone(),
            rate_limited(Some(7.0)),
        ),
        (
            error_body("synthetic-429-per-day")["error"].clone(),
            Event::Error(ProviderError::QuotaExhausted),
        ),
        (
            json!({ "code": 400, "message": "bad thing", "status": "INVALID_ARGUMENT" }),
            Event::Error(ProviderError::InvalidRequest {
                message: "bad thing".to_owned(),
            }),
        ),
        (
            error_body("synthetic-400-api-key-invalid")["error"].clone(),
            Event::Error(ProviderError::AuthFailed {
                cause: svapna_provider::AuthCause::KeyRejected,
            }),
        ),
    ];
    let h = H::new(vec![
        respond("synthetic-in-stream-error"),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    assert_eq!(text_of(&events), "Starting");
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    assert_eq!(h.requests().len(), 1);
    for (error, want) in cases {
        let h = H::new(vec![
            sse(&[pre.clone(), json!({ "error": error })]),
            respond("synthetic-text-answer"),
        ]);
        let (events, u) = h.run_simple().await;
        assert!(retries(&events).is_empty(), "{want:?}");
        assert_eq!(last(&events), &want);
        assert_eq!(u.attempts, 1, "{want:?}");
    }
}

/// T-P1.3-43: only a keep-alive byte arrived, then the cut (N3).
#[tokio::test(start_paused = true)]
async fn t43_keepalive_then_cut() {
    let h = H::new(vec![
        raw(200, &[": keep-alive\n\n"]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    let u = usage_event(&events).expect("usage");
    assert_eq!((u.attempts, u.complete, u.input_tokens), (1, false, None));
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    assert_eq!(h.requests().len(), 1);
}

/// T-P1.3-44: a 2xx with an empty body is retried (V9).
#[tokio::test(start_paused = true)]
async fn t44_empty_2xx_retried() {
    let h = H::new(vec![
        raw(200, &[]),
        raw(200, &[""]),
        respond("synthetic-text-answer"),
    ]);
    let (events, u) = h.run_simple().await;
    assert_eq!(
        retries(&events).iter().map(|r| r.2).collect::<Vec<_>>(),
        vec![RetryReason::Transient; 2]
    );
    assert_eq!(u.attempts, 3);
    assert!(matches!(last(&events), Event::Finished { .. }));
}

/// T-P1.3-45: a cut inside an event, also inside a multi-byte character.
#[tokio::test(start_paused = true)]
async fn t45_cut_inside_event() {
    let full = super::support::event(&super::support::chunk(
        &json!([{ "text": "café → done" }]),
        Some("STOP"),
        None,
    ));
    let bytes = full.as_bytes();
    let at = full.find('é').expect("é") + 1; // inside the two-byte é
    for cut in [20, at] {
        let h = H::new(vec![
            steps(200, &[], vec![BodyStep::Chunk(bytes[..cut].to_vec())]),
            respond("synthetic-text-answer"),
        ]);
        let (events, u) = h.run_simple().await;
        assert_eq!(text_of(&events), "", "cut {cut}: {events:?}");
        assert!(!format!("{events:?}").contains('\u{fffd}'));
        assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
        assert_eq!((u.complete, u.attempts), (false, 1));
    }
}

/// T-P1.3-116: first-byte and idle timeouts on the injected clock (G7, V15); four in a row are T-POL1-02 d.
#[tokio::test(start_paused = true)]
async fn t116_timeouts() {
    let stall_body = || steps(200, &[], vec![BodyStep::Stall]);
    // No first byte: retried at exactly 300 s after the send.
    let h = H::new(vec![stall_body(), respond("synthetic-text-answer")]);
    let (events, u) = h.run_simple().await;
    assert_eq!(retries(&events)[0].2, RetryReason::Transient);
    let t = h.send_times();
    let wait = retries(&events)[0].1;
    assert!(close(t[1] - t[0], 300.0 + wait), "{t:?} wait {wait}");
    assert_eq!(u.attempts, 2);
    // No response at all: the same.
    let h = H::new(vec![FakeExchange::Stall, respond("synthetic-text-answer")]);
    let (events, _) = h.run_simple().await;
    assert!(close(
        h.send_times()[1] - h.send_times()[0],
        300.0 + retries(&events)[0].1
    ));
    // Mid-stream gaps: 119 s is fine, 120 s ends the call.
    let first = super::support::event(&super::support::chunk(
        &json!([{ "text": "a" }]),
        None,
        None,
    ));
    let end = super::support::event(&super::support::chunk(
        &json!([{ "text": "b" }]),
        Some("STOP"),
        None,
    ));
    let h = H::new(vec![steps(
        200,
        &[],
        vec![BodyStep::Chunk(first.clone().into_bytes()), BodyStep::Stall],
    )]);
    let start = tokio::time::Instant::now();
    let (events, u) = h.run_simple().await;
    assert!(
        close(start.elapsed().as_secs_f64(), 120.0),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(text_of(&events), "a");
    assert_eq!((u.complete, u.attempts), (false, 1));
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    let h = gap_provider(vec![(0, first.into_bytes()), (119, end.into_bytes())]);
    let events =
        svapna_provider::Provider::call(&h, super::support::simple(), super::support::pass())
            .events
            .collect()
            .await;
    super::support::check_grammar(&events);
    assert_eq!(text_of(&events), "ab");
    assert!(
        matches!(last(&events), Event::Finished { .. }),
        "{events:?}"
    );
}

/// A transport whose one 200 body delivers each chunk after a paused-clock delay, for the idle timeout.
struct GapTransport(std::sync::Mutex<Option<Vec<Delayed>>>);

/// A chunk and the seconds before it arrives.
type Delayed = (u64, Vec<u8>);

struct GapBody(std::collections::VecDeque<Delayed>);

impl svapna_provider::ResponseBody for GapBody {
    fn next_chunk(
        &mut self,
    ) -> svapna_provider::clock::BoxFuture<
        '_,
        Result<Option<Vec<u8>>, svapna_provider::TransportError>,
    > {
        let next = self.0.pop_front();
        Box::pin(async move {
            match next {
                None => Ok(None),
                Some((secs, bytes)) => {
                    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                    Ok(Some(bytes))
                }
            }
        })
    }
}

impl svapna_provider::Transport for GapTransport {
    fn send(
        &self,
        _request: svapna_provider::HttpRequest,
    ) -> svapna_provider::clock::BoxFuture<
        'static,
        Result<svapna_provider::HttpResponse, svapna_provider::TransportError>,
    > {
        let chunks = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        Box::pin(async move {
            let chunks = chunks.ok_or(svapna_provider::TransportError::Connect)?;
            Ok(svapna_provider::HttpResponse {
                status: 200,
                headers: vec![],
                body: Box::new(GapBody(chunks.into())),
            })
        })
    }
}

fn gap_provider(chunks: Vec<Delayed>) -> svapna_provider::GeminiProvider {
    use svapna_provider::KeyStore as _;
    let keys = svapna_provider::MemoryKeyStore::new();
    keys.set(
        &super::support::entry(),
        &svapna_protocol::Secret::new(super::support::canary_key()),
    )
    .expect("set");
    svapna_provider::GeminiProvider::new(svapna_provider::GeminiParts {
        transport: std::sync::Arc::new(GapTransport(std::sync::Mutex::new(Some(chunks)))),
        keys: std::sync::Arc::new(keys),
        entry: super::support::entry(),
        clock: std::sync::Arc::new(svapna_provider::TokioClock::new()),
        jitter: std::sync::Arc::new(super::support::ScriptJitter::new(0.0)),
        options: GeminiOptions::default(),
    })
}

/// T-P1.3-119: error bodies are read in full; a cut error body is retried (E4, V9).
#[tokio::test(start_paused = true)]
async fn t119_error_bodies() {
    let body = error_body("synthetic-429-per-minute").to_string();
    let pieces: Vec<BodyStep> = body
        .as_bytes()
        .chunks(body.len() / 5 + 1)
        .map(|c| BodyStep::Chunk(c.to_vec()))
        .collect();
    let h = H::new(vec![
        steps(429, &[], pieces),
        respond("synthetic-text-answer"),
    ]);
    let (events, u) = h.run_simple().await;
    assert_eq!(retries(&events)[0].2, RetryReason::RateLimited);
    assert!(close(retries(&events)[0].1, 7.0));
    assert_eq!(u.attempts, 2);
    let half = body.as_bytes()[..body.len() / 2].to_vec();
    let h = H::new(vec![
        steps(429, &[], vec![BodyStep::Chunk(half), BodyStep::Fail]),
        respond("synthetic-text-answer"),
    ]);
    let (events, u) = h.run_simple().await;
    assert_eq!(retries(&events)[0].2, RetryReason::Transient);
    assert_eq!(u.attempts, 2);
    assert!(matches!(last(&events), Event::Finished { .. }));
}

/// T-P1.3-121: `Retry-After` header and 5xx delays (V5).
#[tokio::test(start_paused = true)]
async fn t121_retry_after_and_5xx_delays() {
    let no_info = variant("synthetic-429-per-minute", |b| set_delay(b, None));
    let no_info = match no_info {
        FakeExchange::Respond(mut r) => {
            r.headers.push(("Retry-After".to_owned(), "9".to_owned()));
            FakeExchange::Respond(r)
        }
        other => other,
    };
    let both = match per_minute(Some("4s")) {
        FakeExchange::Respond(mut r) => {
            r.headers.push(("retry-after".to_owned(), "9".to_owned()));
            FakeExchange::Respond(r)
        }
        other => other,
    };
    let s503_info = variant("synthetic-503", |b| {
        b["error"]["details"] =
            json!([{ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "6s" }]);
    });
    let s503_header = steps(
        503,
        &[("retry-after", "6")],
        vec![BodyStep::Chunk(
            error_body("synthetic-503").to_string().into_bytes(),
        )],
    );
    for (exchange, want) in [
        (no_info, 9.0),
        (both, 4.0),
        (s503_info, 6.0),
        (s503_header, 6.0),
    ] {
        let h = H::new(vec![exchange, respond("synthetic-text-answer")]);
        let (events, u) = h.run_simple().await;
        assert!(close(h.gaps()[0], want), "want {want}: {:?}", h.gaps());
        assert_eq!(u.attempts, 2);
        assert!(matches!(last(&events), Event::Finished { .. }));
    }
    let long = variant("synthetic-503", |b| {
        b["error"]["details"] =
            json!([{ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "301s" }]);
    });
    let h = H::new(vec![long, respond("synthetic-text-answer")]);
    let (events, u) = h.run_simple().await;
    assert_eq!(u.attempts, 1);
    // R-1 is open; the code ends it with `transient`.
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
}
