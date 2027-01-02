//! What a dream's calls need of the provider, and that no other call changes (T-D6-29 n and o, 38 to 41, 58 b; D6 PV1).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::{
    AttemptErrorKind, AuthCause, BodyStep, CacheUse, CallOptions, CallRequest, Event, FakeExchange,
    Provider as _, ProviderError, RetryPolicy, Tier, TooLargeLimit, ToolDeclaration,
};

use super::support::{
    H, MODEL, body_json, chunk, close, error_body, event, last, looked, raw, respond, simple, sse,
    steps, variant,
};

/// A dream's request.
fn dream(tier: Tier) -> CallRequest {
    CallRequest {
        retry: RetryPolicy::None,
        thinking_level: Some("medium".to_owned()),
        options: CallOptions {
            tier,
            max_output_tokens: Some(8_000),
            first_byte: (tier == Tier::Flex).then_some(Duration::from_mins(15)),
            counted_input: Some(3_000),
            answer_schema: None,
            ..CallOptions::default()
        },
        ..simple()
    }
}

fn answer(tier: Option<&Value>) -> FakeExchange {
    let mut usage =
        json!({ "promptTokenCount": 13, "candidatesTokenCount": 2, "thoughtsTokenCount": 5 });
    if let Some(tier) = tier {
        usage["serviceTier"] = tier.clone();
    }
    sse(&[chunk(
        &json!([{ "text": "ok" }]),
        Some("STOP"),
        Some(&usage),
    )])
}

async fn sent(request: CallRequest) -> String {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run(request).await;
    String::from_utf8(h.requests()[0].body.clone()).expect("text")
}

/// T-D6-38 and T-CW-06: a chat's and a judge's bodies are the bytes they were before the tier and the output limit existed, and `store` (GS1); all but the chat's switch cache writes off (GV CW1, CW2).
#[tokio::test(start_paused = true)]
async fn d6_t38_other_callers_send_the_same_bytes() {
    let used = |cache| CallOptions {
        cache,
        ..CallOptions::default()
    };
    let chat = CallRequest {
        options: used(CacheUse::Conversation {
            previous_task: 0,
            current_task: 0,
        }),
        tools: vec![ToolDeclaration {
            name: "read".to_owned(),
            description: "Reads.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        thinking_level: Some("high".to_owned()),
        ..simple()
    };
    let judge = CallRequest {
        retry: RetryPolicy::Judge,
        deadline: Some(Duration::from_secs(60)),
        thinking_level: Some("medium".to_owned()),
        options: used(CacheUse::FixedInstructions),
        ..simple()
    };
    let off = r#""cacheControl":{"mode":"OFF"},"#;
    let start = r#""contents":[{"parts":[{"text":"Say hello."}],"role":"user"}],"#;
    let system = r#""store":false,"systemInstruction":{"parts":[{"text":"You are svapna."}]}"#;
    let level = |level| {
        format!(r#""generationConfig":{{"thinkingConfig":{{"thinkingLevel":"{level}"}}}},"#)
    };
    let tools = r#","tools":[{"functionDeclarations":[{"description":"Reads.","name":"read","parametersJsonSchema":{"type":"object"}}]}]"#;
    assert_eq!(sent(simple()).await, format!("{{{off}{start}{system}}}"));
    assert_eq!(
        sent(chat).await,
        format!("{{{start}{}{system}{tools}}}", level("high"))
    );
    assert_eq!(
        sent(judge).await,
        format!("{{{off}{start}{}{system}}}", level("medium"))
    );
}

/// T-D6-38 and T-CW-09: a dream's body has both fields in their places, the standard tier isn't named, and neither tier writes to the cache (GV CW1).
#[tokio::test(start_paused = true)]
async fn d6_t38_a_dreams_body() {
    for (tier, named) in [(Tier::Flex, 1), (Tier::Standard, 0)] {
        let text = sent(dream(tier)).await;
        let body: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(text.matches("serviceTier").count(), named, "{text}");
        assert_eq!(body["serviceTier"] == json!("flex"), named == 1, "{text}");
        assert_eq!(body["cacheControl"], json!({ "mode": "OFF" }), "{text}");
        let config =
            json!({ "maxOutputTokens": 8_000, "thinkingConfig": { "thinkingLevel": "medium" } });
        assert_eq!(body["generationConfig"], config);
    }
    let mut plain = dream(Tier::Standard);
    plain.thinking_level = None;
    let body: Value = serde_json::from_str(&sent(plain).await).expect("json");
    assert_eq!(
        body["generationConfig"],
        json!({ "maxOutputTokens": 8_000 })
    );
}

/// T-D4-24: a dream's question names the form of its answer beside its other settings, and one without a form is as before.
#[tokio::test(start_paused = true)]
async fn d4_t24_the_form_of_an_answer() {
    let schema =
        r#"{"type":"object","properties":{"cause":{"type":"string"}},"required":["cause"]}"#;
    let mut asked = dream(Tier::Flex);
    asked.options.answer_schema = Some(schema);
    let with: Value = serde_json::from_str(&sent(asked.clone()).await).expect("json");
    let config = json!({
        "maxOutputTokens": 8_000,
        "responseJsonSchema": serde_json::from_str::<Value>(schema).expect("json"),
        "responseMimeType": "application/json",
        "thinkingConfig": { "thinkingLevel": "medium" },
    });
    assert_eq!(with["generationConfig"], config);
    let plain: Value = serde_json::from_str(&sent(dream(Tier::Flex)).await).expect("json");
    let mut without = with;
    let config = without["generationConfig"]
        .as_object_mut()
        .expect("a config");
    config.remove("responseJsonSchema");
    config.remove("responseMimeType");
    assert_eq!(without, plain, "nothing else changes");
}

/// T-D6-38: 15 minutes for flex and 5 for the standard tier until the first byte, then 120 seconds between bytes, and no second attempt.
#[tokio::test(start_paused = true)]
async fn d6_t38_time_limits() {
    let first = event(&chunk(&json!([{ "text": "a" }]), None, None)).into_bytes();
    let stalls = || {
        steps(
            200,
            &[],
            vec![BodyStep::Chunk(first.clone()), BodyStep::Stall],
        )
    };
    let none = || steps(200, &[], vec![BodyStep::Stall]);
    let kinds = (
        AttemptErrorKind::FirstByteTimeout,
        AttemptErrorKind::IdleTimeout,
    );
    for (tier, limit) in [(Tier::Flex, 900.0), (Tier::Standard, 300.0)] {
        for (script, took, kind) in [
            (FakeExchange::Stall, limit, kinds.0),
            (none(), limit, kinds.0),
            (stalls(), 120.0, kinds.1),
        ] {
            let h = H::new(vec![script]);
            let start = tokio::time::Instant::now();
            let (events, usage) = h.run(dream(tier)).await;
            assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
            let waited = start.elapsed().as_secs_f64();
            assert!(close(waited, took), "{tier:?} {kind:?}: {waited}");
            assert_eq!(usage.failures.last().and_then(|f| f.error_kind), Some(kind));
            assert_eq!((usage.attempts, h.requests().len()), (1, 1), "{tier:?}");
        }
        let late = Duration::from_secs_f64(limit - 1.0);
        let h = H::new(vec![FakeExchange::After(late, Box::new(answer(None)))]);
        let (events, _) = h.run(dream(tier)).await;
        assert!(
            matches!(last(&events), Event::Finished { .. }),
            "{tier:?}: {events:?}"
        );
    }
}

/// T-D6-39: only flex is refused for load, by a 503 or a 429 that names no quota.
#[tokio::test(start_paused = true)]
async fn d6_t39_refused_for_load() {
    let limited = |seconds| ProviderError::RateLimited {
        retry_after_seconds: seconds,
    };
    let full = ProviderError::Overloaded;
    let unnamed = || {
        variant("synthetic-429-unclassifiable", |body| {
            body["error"]["details"] = json!([]);
        })
    };
    let rows = [
        (
            "503",
            respond("synthetic-503"),
            full.clone(),
            ProviderError::Transient,
        ),
        ("429, no quota", unnamed(), full.clone(), limited(None)),
        (
            "429, a day",
            respond("synthetic-429-per-day"),
            ProviderError::QuotaExhausted,
            ProviderError::QuotaExhausted,
        ),
        (
            "429, a minute",
            respond("synthetic-429-per-minute"),
            limited(Some(7.0)),
            limited(Some(7.0)),
        ),
        (
            "500",
            raw(500, &["{}"]),
            ProviderError::Transient,
            ProviderError::Transient,
        ),
        (
            "502",
            raw(502, &["{}"]),
            ProviderError::Transient,
            ProviderError::Transient,
        ),
    ];
    for (what, script, flex, standard) in rows {
        for (tier, want) in [(Tier::Flex, flex), (Tier::Standard, standard)] {
            let h = H::new(vec![script.clone()]);
            let (events, usage) = h.run(dream(tier)).await;
            assert_eq!(last(&events), &Event::Error(want), "{what} {tier:?}");
            assert_eq!(
                (usage.attempts, usage.complete),
                (1, false),
                "{what} {tier:?}"
            );
        }
    }
}

/// T-D6-41: the tier comes from `usageMetadata`; the header isn't read, and an unknown word is none.
#[tokio::test(start_paused = true)]
async fn d6_t41_the_tier_an_answer_names() {
    for (word, want) in [
        (Some(json!("flex")), Some(Tier::Flex)),
        (Some(json!("standard")), Some(Tier::Standard)),
        (Some(json!("priority")), None),
        (Some(json!(7)), None),
        (None, None),
    ] {
        for header in [false, true] {
            let mut script = answer(word.as_ref());
            if let (true, FakeExchange::Respond(response)) = (header, &mut script) {
                let name = "X-Gemini-Service-Tier".to_owned();
                response.headers.push((name, "flex".to_owned()));
            }
            let (_, usage) = H::new(vec![script]).run(dream(Tier::Flex)).await;
            assert_eq!(usage.service_tier, want, "{word:?} {header}");
            assert_eq!(
                (usage.input_tokens, usage.output_tokens),
                (Some(13), Some(7))
            );
            let text = serde_json::to_string(&usage).expect("json");
            assert_eq!(text.contains("serviceTier"), want.is_some(), "{text}");
        }
    }
}

/// T-D6-29 n and o, T-D6-58 b: the count is a `countTokens` request without the dream's own fields; what isn't a key's or a model's fault gives the estimate.
#[tokio::test(start_paused = true)]
async fn d6_t29_the_count() {
    let told = |tokens: u64| raw(200, &[&json!({ "totalTokens": tokens }).to_string()]);
    let count = async |script: Vec<FakeExchange>| {
        let h = H::with_tpm(script, &[(MODEL, 1_000_000)]);
        let got = h.provider.count(dream(Tier::Flex), &looked()).await;
        assert_eq!(
            (h.stream_requests().len(), h.count_requests().len()),
            (0, 1)
        );
        let body = h.requests()[0].body.clone();
        (got, String::from_utf8(body).expect("text"))
    };
    let (got, body) = count(vec![told(3_000)]).await;
    assert_eq!(got, Ok(3_000));
    for never in ["serviceTier", "generationConfig", "cacheControl"] {
        assert!(!body.contains(never), "{body}");
    }
    let estimate = sent(dream(Tier::Flex)).await.len().div_ceil(3) as u64;
    for failing in [
        raw(400, &["{}"]),
        raw(429, &["{}"]),
        raw(500, &["{}"]),
        raw(200, &["not json"]),
        FakeExchange::ConnectError,
        FakeExchange::Stall,
    ] {
        let what = format!("{failing:?}");
        assert_eq!(count(vec![failing]).await.0, Ok(estimate), "{what}");
    }
    let rejected = ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    for (status, error) in [
        (401, rejected.clone()),
        (403, rejected),
        (404, ProviderError::ModelNotFound),
    ] {
        assert_eq!(
            count(vec![raw(status, &["{}"])]).await.0,
            Err(error),
            "{status}"
        );
    }
    assert_eq!(count(vec![told(1_000_000)]).await.0, Ok(1_000_000));
    let too_large = ProviderError::RequestTooLarge {
        limit: TooLargeLimit::AccountTokensPerMinute,
        input_tokens: 1_000_001,
        max: 1_000_000,
    };
    assert_eq!(count(vec![told(1_000_001)]).await.0, Err(too_large));
}

/// T-D6-29 o, T-D6-36: with no key nothing is sent.
#[tokio::test(start_paused = true)]
async fn d6_t29_no_key_no_count() {
    let h = H::build(
        vec![],
        svapna_provider::GeminiOptions::default(),
        false,
        0.5,
    );
    let missing = ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    };
    assert_eq!(
        h.provider.count(dream(Tier::Flex), &looked()).await,
        Err(missing)
    );
    assert_eq!(h.requests().len(), 0);
}

/// T-D6-33: a call that was counted already isn't counted again, however near the minute's limit it is.
#[tokio::test(start_paused = true)]
async fn d6_t33_counted_once() {
    let h = H::with_tpm(vec![respond("synthetic-text-answer")], &[(MODEL, 10)]);
    let (events, _) = h.run(dream(Tier::Flex)).await;
    assert!(
        matches!(last(&events), Event::Finished { .. }),
        "{events:?}"
    );
    assert_eq!(
        (h.count_requests().len(), h.stream_requests().len()),
        (0, 1)
    );
    let body = body_json(&h.requests()[0]);
    assert!(body.get("countedInput").is_none(), "{body}");
}

/// T-D6-40: the 400 seen live is `invalidRequest`, and a bad key stays a bad key.
#[tokio::test(start_paused = true)]
async fn d6_t40_a_400_to_flex() {
    assert_eq!(
        error_body("synthetic-400-invalid-argument")["error"]["status"],
        "INVALID_ARGUMENT"
    );
    for (name, bad_key) in [
        ("synthetic-400-invalid-argument", false),
        ("synthetic-400-api-key-invalid", true),
    ] {
        let h = H::new(vec![respond(name)]);
        let (events, usage) = h.run(dream(Tier::Flex)).await;
        let Event::Error(error) = last(&events) else {
            panic!("{events:?}");
        };
        assert_eq!(
            matches!(error, ProviderError::AuthFailed { .. }),
            bad_key,
            "{error:?}"
        );
        assert_eq!(
            matches!(error, ProviderError::InvalidRequest { .. }),
            !bad_key,
            "{error:?}"
        );
        assert_eq!(usage.failures.last().and_then(|f| f.http_status), Some(400));
    }
}
