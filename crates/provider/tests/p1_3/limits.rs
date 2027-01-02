//! Request size, model names and capabilities (T-P1.3-27 to 36, 96, 97, 102).

use serde_json::json;
use svapna_provider::gemini::model::DEFAULT_WAKE_MODEL;
use svapna_provider::{
    Event, FakeExchange, GeminiOptions, ModelCapabilities, Provider as _, ProviderError,
    TooLargeLimit, ToolDeclaration,
};

use super::support::{
    Capture, H, MODEL, PFX, last, raw, request, respond, retries, simple, usage_event, user,
};

fn count(n: u64) -> FakeExchange {
    raw(200, &[&json!({ "totalTokens": n }).to_string()])
}

fn too_large(input: u64, max: u64) -> Event {
    Event::Error(ProviderError::RequestTooLarge {
        limit: TooLargeLimit::AccountTokensPerMinute,
        input_tokens: input,
        max,
    })
}

/// A request whose body is about `bytes` long.
fn sized(bytes: usize) -> svapna_provider::CallRequest {
    request(vec![user(&"x".repeat(bytes))])
}

/// The body length the provider sends for `req`, measured with no TPM (no pre-send check).
async fn body_len(req: svapna_provider::CallRequest) -> usize {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run(req).await;
    h.requests()[0].body.len()
}

/// T-P1.3-27 and T-GV-02: counted input over the TPM: only countTokens is sent, on the one prefix (A5, E3, D4, V6, GV2).
#[tokio::test(start_paused = true)]
async fn t27_counted_over_tpm() {
    let capture = Capture::install();
    let h = H::with_tpm(
        vec![count(1500), respond("synthetic-text-answer")],
        &[(MODEL, 1000)],
    );
    let (events, handle) = h.run(sized(3000)).await;
    assert_eq!(h.count_requests().len(), 1);
    assert!(h.stream_requests().is_empty());
    assert_eq!(
        h.count_requests()[0].path,
        format!("{PFX}gemini-helium:countTokens")
    );
    assert_eq!(h.count_requests()[0].api_key.expose(), h.key);
    assert!(usage_event(&events).is_none(), "V6: {events:?}");
    assert_eq!(events, vec![too_large(1500, 1000)]);
    assert_eq!(handle.attempts, 0);
    let log = capture.text();
    assert!(log.contains("countTokens"), "no diagnostics line: {log}");
    assert!(super::support::leak(&log, &h.key).is_none());
    assert!(!log.contains("xxxxxxxxxx"), "conversation text in the log");
}

/// T-P1.3-28: the estimate threshold is inclusive (V12).
#[tokio::test(start_paused = true)]
async fn t28_estimate_threshold() {
    // Pad until the estimate is a multiple of 4, so 0.8 x TPM can equal it.
    let mut pad = 3000;
    let estimate = loop {
        let est = u64::try_from(body_len(sized(pad)).await.div_ceil(3)).expect("est");
        if est % 4 == 0 {
            break est;
        }
        pad += 1;
    };
    let exact = estimate * 5 / 4; // 0.8 x exact == estimate
    for (tpm, counts) in [(exact, true), (exact + 1, false), (exact - 1, true)] {
        let h = H::with_tpm(
            vec![count(1), respond("synthetic-text-answer")],
            &[(MODEL, tpm)],
        );
        let _ = h.run(sized(pad)).await;
        assert_eq!(
            h.count_requests().len(),
            usize::from(counts),
            "estimate {estimate}, tpm {tpm}"
        );
        assert_eq!(h.stream_requests().len(), 1);
    }
}

/// T-P1.3-29: the count decides, strictly above (E3).
#[tokio::test(start_paused = true)]
async fn t29_count_strictly_above() {
    for (n, sent) in [(1000_u64, true), (990, true), (1001, false)] {
        let h = H::with_tpm(
            vec![count(n), respond("synthetic-text-answer")],
            &[(MODEL, 1000)],
        );
        let (events, u) = h.run(sized(3600)).await; // estimate about 1200
        if sent {
            assert_eq!(h.stream_requests().len(), 1, "{n}");
            assert_eq!(u.attempts, 1);
            assert!(matches!(last(&events), Event::Finished { .. }));
        } else {
            assert!(h.stream_requests().is_empty());
            assert_eq!(last(&events), &too_large(1001, 1000));
        }
    }
}

/// T-P1.3-30: countTokens fails: the estimate decides; 401/403/404 end the call (A5, V12).
#[tokio::test(start_paused = true)]
async fn t30_count_fails() {
    type Failure = (&'static str, fn() -> FakeExchange);
    let failures: Vec<Failure> = vec![
        ("fixture", || respond("synthetic-count-tokens-failed")),
        ("500", || raw(500, &["{}"])),
        ("network", || FakeExchange::ConnectError),
        ("malformed", || raw(200, &["not json"])),
        ("429", || respond("synthetic-429-per-minute")),
    ];
    for (what, failure) in &failures {
        let len = body_len(sized(3600)).await;
        let estimate = u64::try_from(len.div_ceil(3)).expect("est");
        let h = H::with_tpm(
            vec![failure(), respond("synthetic-text-answer")],
            &[(MODEL, 1000)],
        );
        let (events, _) = h.run(sized(3600)).await;
        assert!(estimate > 1000);
        assert_eq!(last(&events), &too_large(estimate, 1000), "{what}");
        assert_eq!(h.count_requests().len(), 1, "{what}: retried");
        assert!(h.stream_requests().is_empty());
        // Estimate between 0.8 x TPM and the TPM: the call goes ahead.
        let h = H::with_tpm(
            vec![failure(), respond("synthetic-text-answer")],
            &[(MODEL, estimate + 100)],
        );
        let (events, _) = h.run(sized(3600)).await;
        assert_eq!(h.count_requests().len(), 1, "{what}");
        assert_eq!(h.stream_requests().len(), 1, "{what}");
        assert!(matches!(last(&events), Event::Finished { .. }), "{what}");
    }
    for (status, want) in [
        (
            401_u16,
            ProviderError::AuthFailed {
                cause: svapna_provider::AuthCause::KeyRejected,
            },
        ),
        (
            403,
            ProviderError::AuthFailed {
                cause: svapna_provider::AuthCause::KeyRejected,
            },
        ),
        (404, ProviderError::ModelNotFound),
    ] {
        let h = H::with_tpm(
            vec![raw(status, &["{}"]), respond("synthetic-text-answer")],
            &[(MODEL, 1000)],
        );
        let (events, _) = h.run(sized(3600)).await;
        assert_eq!(events, vec![Event::Error(want)], "{status}");
        assert!(h.stream_requests().is_empty());
    }
}

/// T-P1.3-31: an unknown TPM means no pre-send check (I6).
#[tokio::test(start_paused = true)]
async fn t31_unknown_tpm() {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let mut req = sized(5_000_000);
    req.model = "gemini-9-unlisted".to_owned();
    let _ = h.run(req).await;
    assert!(h.count_requests().is_empty());
    assert_eq!(h.stream_requests().len(), 1);
    // The default model has no TPM in the table yet (docs/versions.md TODO).
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run(sized(5_000_000)).await;
    assert!(h.count_requests().is_empty());
}

/// T-P1.3-32 to 35: the input-token 429 after the fact (E3, V13).
#[tokio::test(start_paused = true)]
async fn t32_to_35_input_token_429() {
    // 32: TPM unknown; countTokens on the 429 gives more than the limit.
    let h = H::new(vec![
        respond("synthetic-429-input-tokens"),
        count(1500),
        respond("synthetic-text-answer"),
    ]);
    let (events, u) = h.run_simple().await;
    assert!(retries(&events).is_empty(), "retried: {events:?}");
    assert_eq!(last(&events), &too_large(1500, 1000));
    assert_eq!((u.attempts, h.count_requests().len()), (1, 1));
    // 33: the pre-send count (900) is reused.
    let h = H::with_tpm(
        vec![
            count(900),
            super::support::variant("synthetic-429-input-tokens", |b| {
                b["error"]["details"][1]["violations"][0]["quotaValue"] = json!("800");
            }),
            respond("synthetic-text-answer"),
        ],
        &[(MODEL, 1000)],
    );
    let (events, _) = h.run(sized(3000)).await;
    assert_eq!(last(&events), &too_large(900, 800));
    assert_eq!(h.count_requests().len(), 1);
    // 34: countTokens on the 429 fails: the estimate.
    let h = H::new(vec![
        respond("synthetic-429-input-tokens"),
        raw(500, &["{}"]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run(sized(6000)).await;
    let estimate = u64::try_from(h.stream_requests()[0].body.len().div_ceil(3)).expect("est");
    assert_eq!(last(&events), &too_large(estimate, 1000));
    // 35: a limit not below the input, or an input-token violation without a quota value, is a rate limit.
    let high = super::support::variant("synthetic-429-input-tokens", |b| {
        b["error"]["details"][1]["violations"][0]["quotaValue"] = json!("1000000");
    });
    let none = super::support::variant("synthetic-429-input-tokens", |b| {
        b["error"]["details"][1]["violations"][0]
            .as_object_mut()
            .expect("violation")
            .remove("quotaValue");
    });
    for script in [
        vec![high, count(10), respond("synthetic-text-answer")],
        vec![none, respond("synthetic-text-answer")],
    ] {
        let h = H::new(script);
        let (events, u) = h.run_simple().await;
        assert_eq!(
            retries(&events)[0].2,
            svapna_provider::RetryReason::RateLimited,
            "{events:?}"
        );
        assert!(
            matches!(last(&events), Event::Finished { .. }),
            "{events:?}"
        );
        assert_eq!(u.attempts, 2);
    }
}

/// T-P1.3-36: TPM override rules (I6, D3, V27).
#[tokio::test(start_paused = true)]
async fn t36_tpm_overrides() {
    let h = H::new(vec![]);
    assert_eq!(h.provider.capabilities(MODEL).input_tpm, None, "D3: unset");
    for (value, kept) in [
        (1_u64, true),
        (100_000_000, true),
        (0, false),
        (100_000_001, false),
    ] {
        let mut options = GeminiOptions::default();
        options.input_tpm.insert(MODEL.to_owned(), value);
        options
            .input_tpm
            .insert("gemini-9-unlisted".to_owned(), value);
        let h = H::build(vec![], options, true, 0.5);
        let want = kept.then_some(value);
        assert_eq!(h.provider.capabilities(MODEL).input_tpm, want, "{value}");
        assert_eq!(
            h.provider.capabilities("gemini-9-unlisted").input_tpm,
            want,
            "{value}"
        );
    }
}

/// T-P1.3-96: unsafe model names are rejected before any request (A17, G1, V14).
#[tokio::test(start_paused = true)]
async fn t96_unsafe_model_names() {
    let names = [
        "models/gemini-4-hydrogen",
        "a/b",
        "a?b",
        "a..b",
        "..",
        ".",
        ".hidden",
        "../x",
        "a\\b",
        "a b",
        "a%2Fb",
        "a#b",
        "a:b",
        "a&b",
        "a@b",
        "a\nb",
        "a\u{0}b",
        "",
        "gemini-4-hydr\u{043e}gen",
        "\u{ff47}emini",
    ];
    for name in names {
        let h = H::with_tpm(
            vec![count(1), respond("synthetic-text-answer")],
            &[(name, 1)],
        );
        let mut req = simple();
        req.model = name.to_owned();
        let (events, u) = h.run(req).await;
        assert_eq!(
            events,
            vec![Event::Error(ProviderError::InvalidRequest {
                message: "invalid model name".to_owned()
            })],
            "{name:?}"
        );
        assert_eq!(u.attempts, 0);
        assert!(h.requests().is_empty(), "{name:?} reached the transport");
    }
    // V14: the model name is checked before the key.
    let h = H::build(vec![], GeminiOptions::default(), false, 0.5);
    let mut req = simple();
    req.model = "a/b".to_owned();
    let (events, _) = h.run(req).await;
    assert!(matches!(
        last(&events),
        Event::Error(ProviderError::InvalidRequest { .. })
    ));
}

/// T-P1.3-97 and T-GV-04: safe model names reach the URL unchanged, on the one prefix (G1, GV1).
#[tokio::test(start_paused = true)]
async fn t97_safe_model_names() {
    for name in [
        "gemini-helium",
        "gemini-4-hydrogen",
        "gemini-2.5-flash",
        "a_b",
        "x.",
        "-x",
        "A9",
    ] {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let mut req = simple();
        req.model = name.to_owned();
        let _ = h.run(req).await;
        assert_eq!(
            h.requests()[0].path,
            format!("{PFX}{name}:streamGenerateContent?alt=sse")
        );
    }
}

/// T-P1.3-102: the capability table and defaults (I6, G6, V27).
#[tokio::test(start_paused = true)]
async fn t102_capabilities() {
    let h = H::new(vec![]);
    assert_eq!(DEFAULT_WAKE_MODEL, "gemini-helium");
    let unknown = ModelCapabilities {
        context_tokens: None,
        tools: true,
        images: false,
        input_tpm: None,
        decide: false,
        chat: true,
        flex: true,
        max_output_tokens: None,
        thinking_levels: &[],
        default_thinking_level: None,
    };
    for name in ["gemini-9-unlisted", "gemini-4-helium", "gemini-decision-3"] {
        assert_eq!(h.provider.capabilities(name), unknown, "{name}");
    }
    let helium = ModelCapabilities {
        context_tokens: Some(1_048_576),
        tools: true,
        images: false,
        input_tpm: None,
        decide: false,
        chat: true,
        flex: true,
        max_output_tokens: None,
        thinking_levels: &["minimal", "low", "medium", "high", "xhigh"],
        default_thinking_level: Some("high"),
    };
    assert_eq!(h.provider.capabilities("gemini-helium"), helium);
    let hydrogen = ModelCapabilities {
        context_tokens: None,
        thinking_levels: &["low", "medium", "high", "xhigh"],
        ..helium
    };
    assert_eq!(h.provider.capabilities("gemini-4-hydrogen"), hydrogen);
    let decider = ModelCapabilities {
        tools: false,
        decide: true,
        chat: false,
        context_tokens: None,
        thinking_levels: &[],
        default_thinking_level: None,
        ..helium
    };
    for name in ["gemini-decision-2", "gemini-decision-1"] {
        assert_eq!(h.provider.capabilities(name), decider, "{name}");
    }
    let mut options = GeminiOptions::default();
    options.input_tpm.insert("gemini-helium".to_owned(), 5000);
    let overridden = H::build(vec![], options, true, 0.5);
    assert_eq!(
        overridden.provider.capabilities("gemini-helium"),
        ModelCapabilities {
            input_tpm: Some(5000),
            ..helium
        }
    );
    assert_eq!(
        overridden.provider.capabilities("gemini-4-hydrogen"),
        hydrogen
    );
    // Tools go out on a tool-capable model; no-tools is untestable: no entry has `tools: false` yet.
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let mut req = simple();
    req.tools = vec![ToolDeclaration {
        name: "t".to_owned(),
        description: "d".to_owned(),
        parameters: json!({ "type": "object" }),
    }];
    let _ = h.run(req).await;
    assert_eq!(h.requests().len(), 1);
}

/// T-P1.3-30 (finding 3): a `countTokens` 401 on an input-token 429 ends with `keyRejected` (V12).
#[tokio::test(start_paused = true)]
async fn bug_post_hoc_count_auth_error() {
    let h = H::new(vec![
        respond("synthetic-429-input-tokens"),
        raw(401, &["{}"]),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run(sized(6000)).await;
    assert_eq!(
        last(&events),
        &Event::Error(ProviderError::AuthFailed {
            cause: svapna_provider::AuthCause::KeyRejected
        })
    );
}

/// T-P1.3-32 and 42 (finding 4): an in-stream input-token limit is checked via `countTokens` (E3, G4).
#[tokio::test(start_paused = true)]
async fn bug_in_stream_input_tokens_count() {
    let error = super::support::error_body("synthetic-429-input-tokens")["error"].clone();
    let h = H::new(vec![
        super::support::sse(&[json!({ "error": error })]),
        count(1500),
    ]);
    let (events, _) = h.run_simple().await;
    assert_eq!(
        h.count_requests().len(),
        1,
        "no countTokens on the in-stream 429"
    );
    assert_eq!(last(&events), &too_large(1500, 1000));
}
