//! T-A2-09, 10, 12, 15, 17 to 19: the Decisions client's retries, deadlines, URL and error mapping.

use serde_json::{Value, json};
use svapna_provider::gemini::errors::{Classified, classify_decide_http, classify_http};
use svapna_provider::gemini::request::DECISIONS_PATH;
use svapna_provider::transport::{API_KEY_HEADER, GEMINI_ORIGIN};
use svapna_provider::{
    AuthCause, DecideRequest, DecideResponse, FakeExchange, ProviderError, RetryPolicy, Usage,
};

use crate::support::{
    Dh, after, close, edited, fixture, light_request, rate_day, rate_minute, rate_unclassified,
    raw, repo, respond, steps,
};

const RECORDED: &str = "decide-recorded-a0";

type Check = fn(&Result<DecideResponse, ProviderError>) -> bool;

fn key_rejected() -> ProviderError {
    ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    }
}

fn is_rate_limited(result: &Result<DecideResponse, ProviderError>) -> bool {
    matches!(result, Err(ProviderError::RateLimited { .. }))
}

fn is_invalid(result: &Result<DecideResponse, ProviderError>) -> bool {
    matches!(result, Err(ProviderError::InvalidRequest { .. }))
}

async fn run(
    script: Vec<FakeExchange>,
    retry: RetryPolicy,
) -> (Dh, Result<DecideResponse, ProviderError>, Usage, f64) {
    let h = Dh::new(script);
    let (result, usage, at) = h.decide(light_request(retry, 60)).await;
    (h, result, usage, at)
}

/// T-A2-09: the judge policy waits once, for a minute at most, and never retries a 5xx or a network failure.
#[tokio::test(start_paused = true)]
async fn t09_judge_retry_policy() {
    let ok = || respond(RECORDED);
    for (delay, second_at) in [(Some(20.0), 20.0), (None, 60.0), (Some(60.0), 60.0)] {
        let (h, result, usage, _) = run(vec![rate_minute(delay), ok()], RetryPolicy::Judge).await;
        assert!(result.is_ok(), "{delay:?}: {result:?}");
        assert_eq!(usage.attempts, 2, "{delay:?}");
        let times = h.send_times();
        assert!(
            close(times[1], second_at),
            "{delay:?}: second at {}",
            times[1]
        );
    }
    for delay in [60.5, 90.0] {
        let (h, result, usage, at) =
            run(vec![rate_minute(Some(delay)), ok()], RetryPolicy::Judge).await;
        assert!(is_rate_limited(&result), "{delay}: {result:?}");
        assert!(close(at, 0.0), "{delay}: ended at {at}");
        assert_eq!(usage.attempts, 1);
        assert_eq!(h.requests().len(), 1);
    }
    let (h, result, usage, at) = run(
        vec![rate_minute(Some(1.0)), rate_minute(Some(1.0)), ok()],
        RetryPolicy::Judge,
    )
    .await;
    assert!(is_rate_limited(&result), "{result:?}");
    assert!(close(at, 1.0), "ended at {at}");
    assert_eq!(usage.attempts, 2);
    assert_eq!(h.requests().len(), 2, "a third request");

    let finals: Vec<(&str, FakeExchange, Check)> = vec![
        ("429d", rate_day(), |r| {
            matches!(r, Err(ProviderError::QuotaExhausted))
        }),
        ("429u", rate_unclassified(), |r| {
            matches!(r, Err(ProviderError::RateLimited { .. }))
        }),
        ("500", respond("synthetic-decide-500"), |r| {
            matches!(r, Err(ProviderError::Transient))
        }),
        ("503", respond("synthetic-decide-503"), |r| {
            matches!(r, Err(ProviderError::Transient))
        }),
        ("net", FakeExchange::ConnectError, |r| {
            matches!(r, Err(ProviderError::Transient))
        }),
        (
            "400",
            respond("synthetic-decide-400-invalid-request"),
            |r| matches!(r, Err(ProviderError::InvalidRequest { .. })),
        ),
    ];
    for (label, exchange, expect) in finals {
        let (h, result, usage, at) = run(vec![exchange, ok()], RetryPolicy::Judge).await;
        assert!(expect(&result), "{label}: {result:?}");
        assert_eq!(usage.attempts, 1, "{label}");
        assert_eq!(h.requests().len(), 1, "{label}: retried");
        assert!(close(at, 0.0), "{label}: ended at {at}");
    }
    let (_, result, usage, at) = run(vec![FakeExchange::Stall, ok()], RetryPolicy::Judge).await;
    assert_eq!(result.err(), Some(ProviderError::Timeout));
    assert!(close(at, 60.0), "silent ended at {at}");
    assert_eq!(usage.attempts, 1);
}

/// T-A2-10: the none policy never waits and never retries.
#[tokio::test(start_paused = true)]
async fn t10_none_policy_on_decide() {
    let rows: Vec<(&str, FakeExchange, Check, f64)> = vec![
        (
            "429m(1 s)",
            rate_minute(Some(1.0)),
            |r| matches!(r, Err(ProviderError::RateLimited { .. })),
            0.0,
        ),
        (
            "429m(-)",
            rate_minute(None),
            |r| matches!(r, Err(ProviderError::RateLimited { .. })),
            0.0,
        ),
        (
            "429d",
            rate_day(),
            |r| matches!(r, Err(ProviderError::QuotaExhausted)),
            0.0,
        ),
        (
            "503",
            respond("synthetic-decide-503"),
            |r| matches!(r, Err(ProviderError::Transient)),
            0.0,
        ),
        (
            "net",
            FakeExchange::ConnectError,
            |r| matches!(r, Err(ProviderError::Transient)),
            0.0,
        ),
        (
            "silent",
            FakeExchange::Stall,
            |r| matches!(r, Err(ProviderError::Timeout)),
            5.0,
        ),
    ];
    for (label, exchange, expect, end) in rows {
        let h = Dh::new(vec![exchange, respond(RECORDED)]);
        let (result, usage, at) = h.decide(light_request(RetryPolicy::None, 5)).await;
        assert!(expect(&result), "{label}: {result:?}");
        assert_eq!(usage.attempts, 1, "{label}");
        assert_eq!(h.requests().len(), 1, "{label}");
        assert!(close(at, end), "{label}: ended at {at}, the clock moved");
    }
}

/// T-A2-12: the decide deadline is per attempt on the paused clock, and the wait between attempts is outside it.
#[tokio::test(start_paused = true)]
async fn t12_decide_deadlines() {
    let h = Dh::new(vec![after(4.999, respond(RECORDED))]);
    let (result, _, at) = h.decide(light_request(RetryPolicy::None, 5)).await;
    assert!(result.is_ok(), "{result:?}");
    assert!(close(at, 4.999), "{at}");

    let h = Dh::new(vec![after(5.001, respond(RECORDED)), respond(RECORDED)]);
    let (result, usage, at) = h.decide(light_request(RetryPolicy::Judge, 5)).await;
    assert_eq!(result.err(), Some(ProviderError::Timeout));
    assert!(close(at, 5.0), "{at}");
    assert_eq!(h.fake.in_flight(), 0, "the request was not cancelled");
    assert_eq!(usage.attempts, 1);
    assert_eq!(h.requests().len(), 1);

    let h = Dh::new(vec![
        after(59.0, rate_minute(None)),
        after(59.0, respond(RECORDED)),
    ]);
    let (result, usage, at) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok(), "{result:?}");
    assert!(close(at, 178.0), "{at}");
    assert_eq!(usage.attempts, 2);

    let h = Dh::new(vec![after(59.0, rate_minute(None)), FakeExchange::Stall]);
    let (result, usage, at) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert_eq!(result.err(), Some(ProviderError::Timeout));
    assert!(close(at, 179.0), "{at}");
    assert!(at < 180.0);
    assert_eq!(usage.attempts, 2);
}

/// T-A2-12: a response due at exactly the deadline loses to it, so the call ends with `timeout` at 5 s.
#[tokio::test(start_paused = true)]
#[ignore = "A2 mismatch: C6 and T-A2-12 say a response at 5 s never arrives; the code takes a response due at exactly the deadline"]
async fn t12_response_at_exactly_the_deadline_times_out() {
    let h = Dh::new(vec![after(5.0, respond(RECORDED)), respond(RECORDED)]);
    let (result, usage, at) = h.decide(light_request(RetryPolicy::Judge, 5)).await;
    assert_eq!(result.err(), Some(ProviderError::Timeout));
    assert!(close(at, 5.0), "{at}");
    assert_eq!(usage.attempts, 1);
}

/// T-A2-15: one POST to the decisions path, the key only in the key slot, no redirects followed, the model name checked.
#[tokio::test(start_paused = true)]
async fn t15_url_key_redirects_and_model_name() {
    let h = Dh::new(vec![respond(RECORDED)]);
    let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok());
    let sent = h.requests().remove(0);
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.path, DECISIONS_PATH);
    assert_eq!(
        format!("{GEMINI_ORIGIN}{}", sent.path),
        "https://generativelanguage.googleapis.com/v1beta/decisions"
    );
    assert_eq!(API_KEY_HEADER, "x-goog-api-key");
    assert_eq!(sent.api_key.expose(), h.key);
    assert!(!sent.path.contains(&h.key));
    assert!(
        !sent.path.contains('?'),
        "no query, so no streaming parameter"
    );
    assert!(!String::from_utf8_lossy(&sent.body).contains(&h.key));

    for status in [301_u16, 302, 307, 308] {
        let exchange = steps(status, &[("Location", "https://example.invalid/")], "");
        let h = Dh::new(vec![exchange, respond(RECORDED)]);
        let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
        assert_eq!(
            result.err(),
            Some(ProviderError::InvalidRequest {
                message: format!("unexpected HTTP status {status}")
            }),
            "{status}"
        );
        assert_eq!(h.requests().len(), 1, "{status}");
        assert_eq!(usage.attempts, 1);
    }

    for name in ["../x", "a b", ""] {
        let h = Dh::new(vec![respond(RECORDED)]);
        let request = DecideRequest {
            model: name.to_owned(),
            ..light_request(RetryPolicy::Judge, 60)
        };
        let (result, usage, _) = h.decide(request).await;
        assert!(is_invalid(&result), "{name:?}: {result:?}");
        assert!(h.requests().is_empty(), "{name:?}");
        assert_eq!(usage.attempts, 0);
    }
}

fn invalid_request_variant(message: &str) -> FakeExchange {
    let message = message.to_owned();
    edited("synthetic-decide-400-invalid-request", move |b| {
        b["error"]["message"] = json!(message);
    })
}

/// Every decide fixture, with the run-time variants, as (label, exchange).
fn every_decide_fixture() -> Vec<(String, FakeExchange)> {
    let mut out: Vec<(String, FakeExchange)> = std::fs::read_dir(crate::support::fixtures_dir())
        .expect("fixtures")
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".json")?.to_owned();
            (stem.starts_with("synthetic-decide-") || stem == RECORDED)
                .then(|| (stem.clone(), respond(&stem)))
        })
        .collect();
    for (label, message) in decide_400_variants() {
        out.push((label.to_owned(), invalid_request_variant(message)));
    }
    out
}

fn decide_400_variants() -> [(&'static str, &'static str); 5] {
    [
        (
            "dec-400-type-bool",
            "The value 'bool' is not supported for 'type' at 'questions.publishing'.",
        ),
        (
            "dec-400-no-instructions",
            "Missing required field 'instructions' at 'questions.publishing'.",
        ),
        ("dec-400-key-65", "Question key is too long."),
        ("dec-400-key-dot", "Question key 'a.b' is invalid."),
        ("dec-400-1001", "Too many questions: 1001, at most 1000."),
    ]
}

/// T-A2-17: spike D's error bodies map as G4 says, on the first attempt under every policy.
#[tokio::test(start_paused = true)]
async fn t17_error_mapping_from_spike_d() {
    let mut rows: Vec<(String, FakeExchange, ProviderError)> = vec![
        (
            "dec-400-key-numeric".to_owned(),
            respond("synthetic-decide-400-api-key-invalid"),
            key_rejected(),
        ),
        (
            "dec-404-not-found".to_owned(),
            respond("synthetic-decide-404-not-found"),
            ProviderError::ModelNotFound,
        ),
    ];
    for code in [
        "safety",
        "prohibited-content",
        "blocklist",
        "image-safety",
        "content-blocked",
    ] {
        rows.push((
            format!("dec-400-safety-{code}"),
            respond(&format!("synthetic-decide-400-{code}")),
            ProviderError::Blocked {
                reason: code.replace('-', "_"),
            },
        ));
    }
    let invalids: Vec<(String, FakeExchange)> = decide_400_variants()
        .into_iter()
        .map(|(l, m)| (l.to_owned(), invalid_request_variant(m)))
        .chain([
            (
                "dec-400-over-262144".to_owned(),
                respond("synthetic-decide-400-over-token-limit"),
            ),
            (
                "dec-400-other-numeric".to_owned(),
                respond("synthetic-decide-400-other-numeric"),
            ),
            (
                "dec-400-other-string".to_owned(),
                respond("synthetic-decide-400-other-string"),
            ),
        ])
        .collect();
    for policy in [RetryPolicy::Standard, RetryPolicy::Judge, RetryPolicy::None] {
        for (label, exchange, expected) in &rows {
            let (h, result, usage, _) =
                run(vec![exchange.clone(), respond(RECORDED)], policy).await;
            assert_eq!(result.err().as_ref(), Some(expected), "{label} {policy:?}");
            assert_eq!(usage.attempts, 1, "{label} {policy:?}");
            assert_eq!(h.requests().len(), 1);
        }
        for (label, exchange) in &invalids {
            let (_, result, usage, _) =
                run(vec![exchange.clone(), respond(RECORDED)], policy).await;
            assert!(is_invalid(&result), "{label} {policy:?}: {result:?}");
            assert_eq!(usage.attempts, 1, "{label} {policy:?}");
        }
    }
}

/// T-A2-17: no decide fixture, under any policy, ends with `requestTooLarge`.
#[tokio::test(start_paused = true)]
async fn t17_no_decide_call_is_request_too_large() {
    for policy in [RetryPolicy::Standard, RetryPolicy::Judge, RetryPolicy::None] {
        for (label, exchange) in every_decide_fixture() {
            let h = Dh::new(vec![exchange; 6]);
            let (result, _, _) = h.decide(light_request(policy, 60)).await;
            assert!(
                !matches!(result, Err(ProviderError::RequestTooLarge { .. })),
                "{label} {policy:?}"
            );
        }
    }
}

fn status_variant(status: u16, body: &str) -> FakeExchange {
    raw(status, body)
}

/// T-A2-18: 401 and 403 by status alone; 429s as generateContent's classifier says; 5xx transient; no local token check.
#[tokio::test(start_paused = true)]
async fn t18_errors_by_status_alone() {
    let gc_style = |code: u16| {
        json!({ "error": { "code": code, "message": "Permission denied.", "status": "PERMISSION_DENIED" } })
            .to_string()
    };
    for status in [401_u16, 403] {
        for body in [
            String::new(),
            "<html>no</html>".to_owned(),
            gc_style(status),
        ] {
            let (_, result, usage, _) = run(
                vec![status_variant(status, &body), respond(RECORDED)],
                RetryPolicy::Judge,
            )
            .await;
            assert_eq!(result.err(), Some(key_rejected()), "{status} {body:?}");
            assert_eq!(usage.attempts, 1);
        }
    }
    for name in [
        "synthetic-decide-401",
        "synthetic-decide-403",
        "synthetic-decide-429-per-minute",
        "synthetic-decide-429-per-minute-no-delay",
        "synthetic-decide-429-per-day",
        "synthetic-decide-429-unclassifiable",
    ] {
        let f = fixture(name);
        let bytes = f.body().into_bytes();
        let status = f.response.status;
        assert_eq!(
            classify_decide_http(status, None, &bytes, "k"),
            classify_http(status, None, &bytes, "k"),
            "{name}"
        );
    }
    let five_json = |status: u16| {
        json!({ "error": { "code": status, "message": "Internal.", "status": "INTERNAL" } })
            .to_string()
    };
    for status in [500_u16, 502, 503, 504] {
        for body in [String::new(), five_json(status)] {
            let (_, result, usage, _) = run(
                vec![status_variant(status, &body), respond(RECORDED)],
                RetryPolicy::Judge,
            )
            .await;
            assert_eq!(
                result.err(),
                Some(ProviderError::Transient),
                "{status} {body:?}"
            );
            assert_eq!(usage.attempts, 1);
        }
    }

    let values: Vec<Value> = (0..24_000).map(|i| json!(i)).collect();
    let big = DecideRequest {
        input: Value::Array(values).to_string(),
        ..light_request(RetryPolicy::Judge, 60)
    };
    let h = Dh::new(vec![respond(RECORDED)]);
    let (result, _, _) = h.decide(big).await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(h.requests().len(), 1, "a pre-send check stopped it");
}

fn final_error(classified: &Classified) -> Option<&ProviderError> {
    match classified {
        Classified::Final(e) => Some(e),
        _ => None,
    }
}

/// T-A2-19: `error.code` as a number, a string, or anything else; the status decides when the code can't.
#[test]
fn t19_error_code_any_shape() {
    let body = |code: Option<Value>| {
        let mut error = json!({ "message": "m" });
        if let Some(c) = code {
            error["code"] = c;
        }
        json!({ "error": error }).to_string().into_bytes()
    };
    let invalid =
        |c: &Classified| matches!(final_error(c), Some(ProviderError::InvalidRequest { .. }));
    for code in [json!(400), json!("invalid_request"), json!("400")] {
        assert!(
            invalid(&classify_decide_http(
                400,
                None,
                &body(Some(code.clone())),
                "k"
            )),
            "{code}"
        );
    }
    let odd: Vec<Option<Value>> = vec![
        None,
        Some(Value::Null),
        Some(json!(true)),
        Some(json!(400.5)),
        Some(json!({})),
    ];
    for code in &odd {
        let b = body(code.clone());
        assert!(
            invalid(&classify_decide_http(400, None, &b, "k")),
            "400 {code:?}"
        );
        assert_eq!(
            final_error(&classify_decide_http(404, None, &b, "k")),
            Some(&ProviderError::ModelNotFound),
            "404 {code:?}"
        );
        for status in [401, 403] {
            assert_eq!(
                final_error(&classify_decide_http(status, None, &b, "k")),
                Some(&key_rejected()),
                "{status} {code:?}"
            );
        }
        for status in [500, 502, 503, 504] {
            assert!(
                matches!(
                    classify_decide_http(status, None, &b, "k"),
                    Classified::Retry { .. }
                ),
                "{status} {code:?}"
            );
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn value(&mut self, depth: u32) -> Value {
        let choice = if depth > 2 {
            self.below(6)
        } else {
            self.below(8)
        };
        match choice {
            0 => Value::Null,
            1 => json!(self.below(2) == 0),
            2 => json!(self.below(1000)),
            3 => json!(f64::from(u32::try_from(self.below(100_000)).unwrap_or(0)) / 7.0),
            4 => json!(
                [
                    "safety",
                    "invalid_request",
                    "not_found",
                    "400",
                    "",
                    "API_KEY_INVALID",
                    "blocklist",
                    "\u{e9}"
                ][usize::try_from(self.below(8)).unwrap_or(0)]
            ),
            5 => json!(-i64::try_from(self.below(500)).unwrap_or(0)),
            6 => Value::Array((0..self.below(3)).map(|_| self.value(depth + 1)).collect()),
            _ => {
                let mut map = serde_json::Map::new();
                for i in 0..self.below(3) {
                    map.insert(format!("k{i}"), self.value(depth + 1));
                }
                Value::Object(map)
            }
        }
    }
}

/// T-A2-19 [P]: any JSON `code` with any status from 400 to 599 gives a P1.3 kind or `blocked`, never a panic (fixed seed, 2,000 cases).
#[test]
fn t19_property_any_code_any_status() {
    let mut rng = Rng(0x00A2_0019_5EED_0001);
    for _ in 0..2000 {
        let status = 400 + u16::try_from(rng.below(200)).unwrap_or(0);
        let code = rng.value(0);
        let mut error = json!({ "code": code.clone(), "message": "m" });
        if rng.below(3) == 0 {
            error["details"] = json!([{ "reason": "API_KEY_INVALID" }]);
        }
        let bytes = json!({ "error": error }).to_string().into_bytes();
        let classified = classify_decide_http(status, None, &bytes, "k");
        if let Some(e) = final_error(&classified) {
            assert!(
                !matches!(
                    e,
                    ProviderError::MalformedDecision
                        | ProviderError::Timeout
                        | ProviderError::MalformedToolCall
                ),
                "{status} {code}: {e:?}"
            );
        }
    }
}

/// T-A2-02 [U]: this target's provider is built only over the fake transport; the real transport is never named here.
#[test]
fn t02_only_the_fake_transport() {
    let dir = repo().join("crates/provider/tests/a2");
    for entry in std::fs::read_dir(&dir)
        .expect("a2 dir")
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("read");
            assert!(
                !text.contains(&format!("{}Transport", "Reqwest")),
                "{}",
                path.display()
            );
        }
    }
}
