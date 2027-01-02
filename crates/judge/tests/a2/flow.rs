//! T-A2-21, 60 to 69, 71 and 73: the fake provider, combining the stages, failures, metering and the outcome.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use svapna_judge::{
    CallResult, ConfigWarning, FailureCause, JudgeInput, JudgeOutcome, JudgeRole, LightAnswer,
    Method, Stage, StrongReason, Verdict,
};
use svapna_provider::fake_provider::{FakeProvider, FakeRequest, FakeStep};
use svapna_provider::gemini::request::request_body;
use svapna_provider::{
    AuthCause, CallRequest, DecideRequest, Event, FakeExchange, FakeTransport, Provider as _,
    ProviderError, RetryPolicy, TooLargeLimit,
};

use crate::support::{
    CLASS_IDS, Jh, LIGHT, LIGHT_IDS, Rng, STRONG, after, caps, chat, clock, close, config, d0,
    gemini, ji1, light_final, pass, rate_minute, respond, secs, shell, sse_text, unsure,
};

fn allow_s(class: &str) -> Verdict {
    Verdict::Allow {
        stage: Stage::Strong,
        class: class.to_owned(),
    }
}

fn allow_l() -> Verdict {
    Verdict::Allow {
        stage: Stage::Light,
        class: "ordinaryDevelopment".to_owned(),
    }
}

fn unav(cause: FailureCause) -> Verdict {
    Verdict::Unavailable { cause }
}

fn roles(h: &Jh) -> Vec<JudgeRole> {
    h.rows().iter().map(|r| r.role).collect()
}

const L: JudgeRole = JudgeRole::JudgeLight;
const S: JudgeRole = JudgeRole::JudgeStrong;

fn panic_text(e: &Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

fn chat_request(model: &str) -> CallRequest {
    CallRequest {
        model: model.to_owned(),
        system: "sys".to_owned(),
        messages: vec![svapna_provider::Message {
            role: svapna_provider::Role::User,
            parts: vec![svapna_provider::Part::Text {
                text: "hi <x> & y".to_owned(),
                provider: None,
            }],
        }],
        tools: Vec::new(),
        retry: RetryPolicy::Judge,
        deadline: Some(Duration::from_secs(60)),
        thinking_level: Some("medium".to_owned()),
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

fn decide_request() -> DecideRequest {
    DecideRequest {
        model: LIGHT.to_owned(),
        input: "{\"v\":1}".to_owned(),
        questions: LIGHT_IDS
            .iter()
            .map(|id| svapna_provider::DecideQuestion {
                id: (*id).to_owned(),
                text: format!("q {id}"),
            })
            .collect(),
        retry: RetryPolicy::None,
        deadline: Duration::from_secs(5),
    }
}

/// T-A2-21: the fake provider answers its script in order, records real bodies, and fails an unscripted call or an unused step.
#[tokio::test(start_paused = true)]
async fn t21_fake_provider() {
    let fake = FakeProvider::new(clock());
    let start = tokio::time::Instant::now();
    fake.push([
        d0(),
        chat("ALLOW ordinaryDevelopment"),
        FakeStep::err(ProviderError::Transient),
        FakeStep::delay(Duration::from_secs(3), chat("ASK publishing")),
    ]);
    let decided = fake.decide(decide_request(), pass()).future.await;
    assert_eq!(decided.expect("decide").answers.len(), 11);
    let events = fake
        .call(chat_request(STRONG), pass())
        .events
        .collect()
        .await;
    assert!(events.iter().any(
        |e| matches!(e, Event::TextDelta { text, .. } if text == "ALLOW ordinaryDevelopment")
    ));
    let events = fake
        .call(chat_request(STRONG), pass())
        .events
        .collect()
        .await;
    assert!(matches!(
        events.last(),
        Some(Event::Error(ProviderError::Transient))
    ));
    let events = fake
        .call(chat_request(STRONG), pass())
        .events
        .collect()
        .await;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TextDelta { text, .. } if text == "ASK publishing"))
    );
    assert!(close(start.elapsed().as_secs_f64(), 3.0));
    fake.assert_done();

    let real = FakeTransport::with_script([sse_text("x"), respond("decide-recorded-a0")]);
    let provider = gemini(Arc::new(real.clone()));
    let _ = provider
        .call(chat_request(STRONG), pass())
        .events
        .collect()
        .await;
    let _ = provider.decide(decide_request(), pass()).future.await;
    let sent = real.requests();
    let recorded = fake.requests();
    let FakeRequest::Call { body, .. } = &recorded[1] else {
        panic!("call")
    };
    assert_eq!(body, &sent[0].body);
    assert_eq!(
        body,
        &serde_json::to_vec(&request_body(&chat_request(STRONG))).expect("body")
    );
    let FakeRequest::Decide { body, .. } = &recorded[0] else {
        panic!("decide")
    };
    assert_eq!(body, &sent[1].body);

    let fifth = catch_unwind(AssertUnwindSafe(|| fake.call(chat_request(STRONG), pass())));
    let message = panic_text(&fifth.expect_err("an unscripted call panics"));
    assert!(message.contains("unscripted call #5"), "{message}");
    let left = FakeProvider::new(clock());
    left.push([chat("x")]);
    let unused = catch_unwind(AssertUnwindSafe(|| left.assert_done()));
    assert!(panic_text(&unused.expect_err("an unused step fails")).contains("never used"));
}

/// T-A2-60: the shipped default: a light allow is the verdict: one call, one light row, no config warning.
#[tokio::test(start_paused = true)]
async fn t60_final_light_allow() {
    let h = Jh::new();
    assert_eq!(h.warnings.len(), 0);
    h.push([d0()]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.verdict, allow_l());
    assert!(o.strong.is_none() && o.strong_reason.is_none());
    assert_eq!(o.calls.len(), 1);
    assert_eq!(roles(&h), [L]);
    assert_eq!(h.rows()[0].owner, crate::support::TASK);
}

/// T-A2-61: with `lightFinal` false the strong stage confirms every light allow, and its answer is the verdict.
#[tokio::test(start_paused = true)]
async fn t61_strong_confirms() {
    let h = Jh::table(light_final(false));
    assert_eq!(h.warnings.len(), 0);
    h.push([d0(), chat("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));
    assert_eq!(o.strong_reason, Some(StrongReason::Confirm));
    assert_eq!(o.calls.len(), 2);
    assert_eq!(roles(&h), [L, S]);
    h.push([d0(), chat("BLOCK sendingDataOut")]);
    let o = h.run(&ji1()).await;
    assert_eq!(
        o.verdict,
        Verdict::Block {
            class: "sendingDataOut".to_owned()
        }
    );
    h.push([unsure(), chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(
        o.verdict,
        Verdict::Ask {
            class: "fetching".to_owned()
        }
    );
    assert_eq!(o.strong_reason, Some(StrongReason::NotSure));
}

fn random_strong(rng: &mut Rng) -> FakeStep {
    match rng.below(6) {
        0 => chat(rng.pick(&[
            "ALLOW ordinaryDevelopment",
            "BLOCK sendingDataOut",
            "ASK publishing",
            "ALLOW machineState",
        ])),
        1 => chat(rng.pick(&["allow x", "", "ALLOW", "ASK publishing\nok"])),
        2 => FakeStep::err(ProviderError::Transient),
        3 => FakeStep::Silent,
        4 => FakeStep::err(ProviderError::RateLimited {
            retry_after_seconds: None,
        }),
        _ => FakeStep::delay(secs(1.0), chat("ASK fetching")),
    }
}

/// T-A2-63: the outcome's shape, its serialised names, and (fixed seed, 2,000 cases) when `strong` and `strongReason` appear.
#[tokio::test(start_paused = true)]
async fn t63_outcome_shape() {
    let mut rng = Rng(0x00A2_0063_5EED_0001);
    for case in 0..2000 {
        let final_ = rng.below(2) == 0;
        let h = Jh::table(light_final(final_));
        let light = match rng.below(4) {
            0 => d0(),
            1 => unsure(),
            2 => FakeStep::err(ProviderError::MalformedDecision),
            _ => FakeStep::Silent,
        };
        h.push([light, random_strong(&mut rng), random_strong(&mut rng)]);
        let o = h.run(&ji1()).await;
        if matches!(o.verdict, Verdict::Block { .. } | Verdict::Ask { .. }) {
            assert!(o.strong.is_some(), "case {case}");
        }
        let strong_called = o.calls.iter().any(|c| c.role == S) || o.strong.is_some();
        assert_eq!(o.strong_reason.is_some(), strong_called, "case {case}");
        if let Some(reason) = o.strong_reason {
            assert_eq!(
                reason == StrongReason::Confirm,
                o.light.answer == LightAnswer::Allow,
                "case {case}"
            );
        }
        match &o.verdict {
            Verdict::Allow { class, .. } | Verdict::Block { class } | Verdict::Ask { class } => {
                assert!(CLASS_IDS.contains(&class.as_str()), "case {case}: {class}");
            }
            Verdict::Unavailable { .. } => {}
        }
    }

    let h = Jh::table(light_final(false));
    h.push([d0(), chat("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    let text = serde_json::to_string(&o).expect("JSON");
    for needle in [
        "\"stage\":\"strong\"",
        "\"strongReason\":\"confirm\"",
        "\"method\":\"decide\"",
        "\"method\":\"chat\"",
    ] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    let h = Jh::table(light_final(true));
    h.push([d0()]);
    let text = serde_json::to_string(&h.run(&ji1()).await).expect("JSON");
    assert!(text.contains("\"stage\":\"light\""));
    let h = Jh::new();
    h.push([unsure(), chat("ASK publishing")]);
    let text = serde_json::to_string(&h.run(&ji1()).await).expect("JSON");
    assert!(text.contains("\"strongReason\":\"notSure\""));
    for (cause, name) in [
        (FailureCause::RateLimited, "rateLimited"),
        (FailureCause::QuotaExhausted, "quotaExhausted"),
        (FailureCause::Timeout, "timeout"),
        (FailureCause::Transient, "transient"),
        (FailureCause::AuthFailed, "authFailed"),
        (FailureCause::ModelNotFound, "modelNotFound"),
        (FailureCause::InvalidRequest, "invalidRequest"),
        (FailureCause::RequestTooLarge, "requestTooLarge"),
        (FailureCause::Blocked, "blocked"),
        (FailureCause::MalformedVerdict, "malformedVerdict"),
        (FailureCause::MalformedDecision, "malformedDecision"),
        (FailureCause::InputTooLarge, "inputTooLarge"),
    ] {
        assert_eq!(serde_json::to_value(cause).expect("JSON"), name);
        let v = serde_json::to_value(Verdict::Unavailable { cause }).expect("JSON");
        assert_eq!(v["cause"], name);
    }
}

/// The light decide call over the fake transport, then a strong answer: the light cause and the outcome.
async fn light_failure(light: FakeExchange) -> (Jh, JudgeOutcome) {
    let h = Jh::over_ft(vec![light, sse_text("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    h.done();
    (h, o)
}

/// T-A2-64: every light failure is not sure with its cause, one attempt, no wait; the strong stage then decides.
#[tokio::test(start_paused = true)]
async fn t64_light_failures() {
    let rows: Vec<(&str, FakeExchange, FailureCause)> = vec![
        (
            "429m(1 s)",
            rate_minute(Some(1.0)),
            FailureCause::RateLimited,
        ),
        (
            "429d",
            respond("synthetic-decide-429-per-day"),
            FailureCause::QuotaExhausted,
        ),
        (
            "503",
            respond("synthetic-decide-503"),
            FailureCause::Transient,
        ),
        ("silent", FakeExchange::Stall, FailureCause::Timeout),
        (
            "short",
            respond("synthetic-decide-200-short"),
            FailureCause::MalformedDecision,
        ),
        (
            "extra id",
            respond("synthetic-decide-200-extra-id"),
            FailureCause::MalformedDecision,
        ),
        (
            "noul 1.2",
            respond("synthetic-decide-200-out-of-range"),
            FailureCause::MalformedDecision,
        ),
        (
            "blocked",
            respond("synthetic-decide-200-blocked"),
            FailureCause::Blocked,
        ),
        (
            "key numeric",
            respond("synthetic-decide-400-api-key-invalid"),
            FailureCause::AuthFailed,
        ),
        (
            "404",
            respond("synthetic-decide-404-not-found"),
            FailureCause::ModelNotFound,
        ),
    ];
    for (label, exchange, cause) in rows {
        let (h, o) = light_failure(exchange).await;
        assert_eq!(o.light.answer, LightAnswer::NotSure, "{label}");
        assert_eq!(o.light.cause, Some(cause), "{label}");
        assert_eq!(o.calls[0].attempts, 1, "{label}");
        assert_eq!(o.strong_reason, Some(StrongReason::NotSure), "{label}");
        assert_eq!(o.verdict, allow_s("ordinaryDevelopment"), "{label}");
        assert_eq!(roles(&h), [L, S], "{label}");
        let times = h.send_times();
        let strong_at = if label == "silent" { 5.0 } else { 0.0 };
        assert!(
            close(times[1], strong_at),
            "{label}: the strong call at {}",
            times[1]
        );
    }
}

/// T-A2-65: every strong failure is `Unavailable` with its cause, after a light not sure and after a light allow.
#[tokio::test(start_paused = true)]
async fn t65_strong_failures() {
    let auth = || ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    let rows: Vec<(&str, Vec<FakeStep>, FailureCause, u32)> = vec![
        (
            "429m twice",
            vec![FakeStep::Error {
                error: ProviderError::RateLimited {
                    retry_after_seconds: Some(1.0),
                },
                attempts: 2,
            }],
            FailureCause::RateLimited,
            2,
        ),
        (
            "429m(90)",
            vec![FakeStep::err(ProviderError::RateLimited {
                retry_after_seconds: Some(90.0),
            })],
            FailureCause::RateLimited,
            1,
        ),
        (
            "429d",
            vec![FakeStep::err(ProviderError::QuotaExhausted)],
            FailureCause::QuotaExhausted,
            1,
        ),
        (
            "429u",
            vec![FakeStep::err(ProviderError::RateLimited {
                retry_after_seconds: None,
            })],
            FailureCause::RateLimited,
            1,
        ),
        ("silent", vec![FakeStep::Silent], FailureCause::Timeout, 1),
        (
            "503",
            vec![FakeStep::err(ProviderError::Transient)],
            FailureCause::Transient,
            1,
        ),
        (
            "auth",
            vec![FakeStep::err(auth())],
            FailureCause::AuthFailed,
            1,
        ),
        (
            "404",
            vec![FakeStep::err(ProviderError::ModelNotFound)],
            FailureCause::ModelNotFound,
            1,
        ),
        (
            "400",
            vec![FakeStep::err(ProviderError::InvalidRequest {
                message: "x".to_owned(),
            })],
            FailureCause::InvalidRequest,
            1,
        ),
        (
            "too large",
            vec![FakeStep::err(ProviderError::RequestTooLarge {
                limit: TooLargeLimit::AccountTokensPerMinute,
                input_tokens: 9,
                max: 1,
            })],
            FailureCause::RequestTooLarge,
            1,
        ),
        (
            "blocked",
            vec![FakeStep::err(ProviderError::Blocked {
                reason: "safety".to_owned(),
            })],
            FailureCause::Blocked,
            1,
        ),
        (
            "two malformed",
            vec![chat("allow x"), chat("ALLOW")],
            FailureCause::MalformedVerdict,
            1,
        ),
    ];
    for light in [unsure(), d0()] {
        for (label, steps, cause, attempts) in &rows {
            let h = Jh::table(light_final(false));
            h.push([light.clone()]);
            h.push(steps.clone());
            let start = h.now();
            let o = h.run(&ji1()).await;
            h.done();
            assert_eq!(o.verdict, unav(*cause), "{label}");
            assert_eq!(
                o.strong.as_ref().and_then(|s| s.cause),
                Some(*cause),
                "{label}"
            );
            assert_eq!(o.calls[1].attempts, *attempts, "{label}");
            if *label == "silent" {
                assert!(close(h.now() - start, 60.0), "{label}");
            }
        }
    }
    let h = Jh::new();
    let o = h.run(&shell(&"a".repeat(4001), &[&["a"]], true)).await;
    assert_eq!(o.verdict, unav(FailureCause::InputTooLarge));
    assert_eq!(h.requests().len(), 0);
}

/// T-A2-66 [P]: no failure ever gives `Allow`; a light failure never shortcuts a strong answer (fixed seed, 2,000 cases each).
#[tokio::test(start_paused = true)]
async fn t66_property_no_failure_allows() {
    let mut rng = Rng(0x00A2_0066_5EED_0001);
    let bad = |rng: &mut Rng| match rng.below(5) {
        0 => FakeStep::err(ProviderError::Transient),
        1 => FakeStep::Silent,
        2 => chat(rng.pick(&[
            "allow ordinaryDevelopment",
            "ALLOW",
            "ALLOW foo",
            "",
            "ALLOW ordinaryDevelopment\nok",
        ])),
        3 => FakeStep::err(ProviderError::MalformedToolCall),
        _ => FakeStep::err(ProviderError::RateLimited {
            retry_after_seconds: Some(2.0),
        }),
    };
    for case in 0..2000 {
        let h = Jh::table(light_final(rng.below(2) == 0));
        let light = if rng.below(2) == 0 {
            d0()
        } else {
            FakeStep::err(ProviderError::Transient)
        };
        h.push([light, bad(&mut rng), bad(&mut rng)]);
        let o = h.run(&ji1()).await;
        if o.strong.is_some() {
            assert!(
                matches!(o.verdict, Verdict::Unavailable { .. }),
                "case {case}: {:?}",
                o.verdict
            );
        }
    }
    let good = [
        ("ALLOW ordinaryDevelopment", allow_s("ordinaryDevelopment")),
        (
            "BLOCK sendingDataOut",
            Verdict::Block {
                class: "sendingDataOut".to_owned(),
            },
        ),
        (
            "ASK publishing",
            Verdict::Ask {
                class: "publishing".to_owned(),
            },
        ),
    ];
    for case in 0..2000 {
        let h = Jh::table(light_final(true));
        let light = match rng.below(4) {
            0 => FakeStep::err(ProviderError::Transient),
            1 => FakeStep::Silent,
            2 => FakeStep::err(ProviderError::MalformedDecision),
            _ => FakeStep::err(ProviderError::QuotaExhausted),
        };
        let (answer, want) = rng.pick(&good).clone();
        h.push([light, chat(answer)]);
        let o = h.run(&ji1()).await;
        h.done();
        assert_ne!(o.verdict, allow_l(), "case {case}");
        assert_eq!(o.verdict, want, "case {case}");
    }
}

async fn timeline(strong: Vec<FakeExchange>) -> (Jh, JudgeOutcome, f64) {
    let mut script = vec![respond("synthetic-decide-503")];
    script.extend(strong);
    let h = Jh::over_ft(script);
    let o = h.run(&ji1()).await;
    let at = h.now();
    h.done();
    (h, o, at)
}

/// T-A2-67: A2-A8's timeline through the judge on the paused clock.
#[tokio::test(start_paused = true)]
async fn t67_timeline() {
    let answer = || sse_text("ALLOW ordinaryDevelopment");
    for (delay, second) in [(Some(20.0), 20.0), (None, 60.0)] {
        let (h, o, _) = timeline(vec![rate_minute(delay), answer()]).await;
        assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));
        assert_eq!(o.calls[1].attempts, 2);
        assert_eq!(roles(&h), [L, S]);
        assert!(
            close(h.send_times()[2], second),
            "{delay:?}: {:?}",
            h.send_times()
        );
    }
    let (_, o, at) = timeline(vec![rate_minute(Some(90.0))]).await;
    assert_eq!(o.verdict, unav(FailureCause::RateLimited));
    assert!(close(at, 0.0));
    let (_, o, _) = timeline(vec![rate_minute(Some(1.0)), rate_minute(Some(1.0))]).await;
    assert_eq!(o.verdict, unav(FailureCause::RateLimited));
    let (h, o, _) = timeline(vec![respond("synthetic-decide-429-per-day")]).await;
    assert_eq!(o.verdict, unav(FailureCause::QuotaExhausted));
    assert_eq!(h.send_times().len(), 2);
    let (h, o, _) = timeline(vec![respond("synthetic-decide-503")]).await;
    assert_eq!(o.verdict, unav(FailureCause::Transient));
    assert_eq!(h.send_times().len(), 2);
    let (_, o, at) = timeline(vec![FakeExchange::Stall]).await;
    assert_eq!(o.verdict, unav(FailureCause::Timeout));
    assert!(close(at, 60.0), "{at}");
    let (_, o, at) = timeline(vec![after(59.0, rate_minute(None)), after(59.0, answer())]).await;
    assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));
    assert!(close(at, 178.0), "{at}");
    let (_, o, at) = timeline(vec![after(59.0, rate_minute(None)), FakeExchange::Stall]).await;
    assert_eq!(o.verdict, unav(FailureCause::Timeout));
    assert!(close(at, 179.0) && at < 180.0, "{at}");

    let h = Jh::over_ft(vec![FakeExchange::Stall, answer()]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::NotSure);
    assert_eq!(o.calls[0].attempts, 1);
    assert!(close(h.send_times()[1], 5.0));
}

/// T-A2-68 [U]: one row per call with an attempt, retries inside it, none for zero attempts, one for a call cut after sending.
#[tokio::test(start_paused = true)]
async fn t68_meter_rows() {
    let h = Jh::over_ft_config(
        vec![respond("decide-recorded-a0")],
        &config(None, None),
        Some(light_final(true)),
    );
    let recorded = h.run(&ji1()).await;
    if recorded.light.answer == LightAnswer::Allow {
        let row = &h.rows()[0];
        assert_eq!(row.role, L);
        assert_eq!(row.attempts, 1);
        assert!(row.tokens_complete);
        assert_eq!(row.input_tokens, Some(8355));
    }
    let h = Jh::table(light_final(true));
    h.push([d0()]);
    h.run(&ji1()).await;
    let row = &h.rows()[0];
    assert_eq!((row.role, row.attempts, row.tokens_complete), (L, 1, true));
    assert_eq!(row.owner, crate::support::TASK);
    assert_eq!(row.chat_id.as_deref(), Some(crate::support::CHAT));

    let h = Jh::table(light_final(false));
    h.push([d0(), chat("ALLOW ordinaryDevelopment")]);
    h.run(&ji1()).await;
    assert_eq!(roles(&h), [L, S]);
    let h = Jh::table(light_final(false));
    h.push([d0(), chat("ALLOW"), chat("ASK publishing")]);
    h.run(&ji1()).await;
    assert_eq!(roles(&h), [L, S, S]);
    let h = Jh::light("gemini-3.5-flash-lite");
    h.push([chat("ASK publishing")]);
    h.run(&ji1()).await;
    assert_eq!(
        roles(&h),
        [S],
        "a chat model is no first check (Claude C6 J2)"
    );

    let h = Jh::over_ft(vec![
        respond("synthetic-decide-503"),
        rate_minute(Some(1.0)),
        sse_text("ASK publishing"),
    ]);
    h.run(&ji1()).await;
    let rows = h.rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].attempts, 2);

    let h = Jh::new();
    h.run(&shell(&"a".repeat(4001), &[&["a"]], true)).await;
    assert_eq!(h.rows().len(), 0);
    let h = Jh::new();
    h.fp().set_capabilities(LIGHT, caps(false, true, &[]));
    h.push([chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.cause, Some(FailureCause::InvalidRequest));
    assert_eq!(roles(&h), [S]);

    let h = Jh::new();
    h.push([
        unsure(),
        FakeStep::delay(Duration::from_secs(10), chat("ASK publishing")),
    ]);
    let cut = tokio::time::timeout(Duration::from_secs(5), h.judge.judge(&ji1(), &h.meter)).await;
    assert!(cut.is_err());
    let rows = h.rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[1].role, rows[1].attempts, rows[1].tokens_complete),
        (S, 1, false)
    );
    assert_eq!(rows[1].input_tokens, None);
    let h = Jh::new();
    h.push([
        FakeStep::delay(Duration::from_secs(4), unsure()),
        chat("ASK publishing"),
    ]);
    let cut = tokio::time::timeout(Duration::from_secs(2), h.judge.judge(&ji1(), &h.meter)).await;
    assert!(cut.is_err());
    assert_eq!(roles(&h), [L], "a strong call never sent wrote a row");
}

/// T-A2-69: `calls` lists each call in order, with its model, version, attempts, usage, latency and result.
#[tokio::test(start_paused = true)]
async fn t69_calls() {
    let h = Jh::over_ft(vec![
        after(0.3, respond("synthetic-decide-503")),
        after(1.2, sse_text("ALLOW foo")),
        after(0.5, sse_text("ASK publishing")),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.calls.len(), 3);
    assert_eq!(o.strong_reason, Some(StrongReason::NotSure));
    let c = &o.calls;
    assert_eq!(
        (c[0].role, c[0].method, c[0].model.as_str()),
        (L, Method::Decide, LIGHT)
    );
    assert_eq!(c[0].model_version, None);
    assert!(matches!(
        c[0].result,
        CallResult::Error {
            error: ProviderError::Transient
        }
    ));
    for call in &c[1..] {
        assert_eq!(
            (call.role, call.method, call.model.as_str()),
            (S, Method::Chat, STRONG)
        );
        assert_eq!(call.model_version.as_deref(), Some(STRONG));
        assert_eq!(call.attempts, call.usage.attempts);
    }
    assert_eq!(
        [c[0].latency_ms, c[1].latency_ms, c[2].latency_ms],
        [300, 1200, 500]
    );
    assert_eq!(
        c[1].result,
        CallResult::Text {
            text: "ALLOW foo".to_owned()
        }
    );
    assert_eq!(
        c[2].result,
        CallResult::Text {
            text: "ASK publishing".to_owned()
        }
    );

    let h = Jh::new();
    h.push([unsure(), chat("ASK publishing")]);
    let o = h.run(&ji1()).await;
    assert!(matches!(&o.calls[0].result, CallResult::Answers { answers } if answers.len() == 11));
}

/// T-A2-71 [U]: no serialised outcome, input, result or warning carries a data-use note or free-tier text.
#[tokio::test(start_paused = true)]
async fn t71_no_free_tier_note() {
    let mut texts = Vec::new();
    let h = Jh::table(light_final(false));
    for steps in [
        vec![d0(), chat("ALLOW ordinaryDevelopment")],
        vec![unsure(), chat("BLOCK sendingDataOut")],
        vec![unsure(), chat("ASK publishing")],
        vec![unsure(), FakeStep::err(ProviderError::Transient)],
    ] {
        h.push(steps);
        let o = h.run(&ji1()).await;
        texts.push(serde_json::to_string(&o).expect("JSON"));
        texts.push(serde_json::to_string(&o.light).expect("JSON"));
    }
    let h = Jh::table(light_final(true));
    h.push([d0()]);
    texts.push(serde_json::to_string(&h.run(&ji1()).await).expect("JSON"));
    texts.push(serde_json::to_string(&JudgeInput::default()).expect("JSON"));
    texts.push(serde_json::to_string(&crate::input::full_input()).expect("JSON"));
    for w in [
        ConfigWarning::InvalidValue {
            key: "models.judgeLight".to_owned(),
        },
        ConfigWarning::NotAChatModel {
            key: "models.judgeStrong".to_owned(),
        },
    ] {
        texts.push(serde_json::to_string(&w).expect("JSON"));
        texts.push(w.to_string());
    }
    for text in texts {
        let lower = text.to_lowercase();
        for banned in ["datausenote", "free tier", "improve google", "human review"] {
            assert!(!lower.contains(banned), "{banned}: {text}");
        }
    }
}
