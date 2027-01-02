use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::completion::{
    COMPLETION_DEADLINE, COMPLETION_INPUT_CEILING, COMPLETION_JUDGE_KEY, COMPLETION_PROMPT,
    COMPLETION_THINKING_LEVEL,
};
use svapna_judge::{
    CompletionCallResult, CompletionCause, CompletionDiff, CompletionTask, CompletionVerdict,
    ConfigWarning, DEFAULT_JUDGE_STRONG, Judge, JudgeAction, JudgeConfig, JudgeInput, JudgeRole,
    render_completion,
};
use svapna_policy::{Change, ChangeStatus};
use svapna_provider::fake_provider::{FakeProvider, FakeStep};
use svapna_provider::{
    AuthCause, FakeExchange, Provider, ProviderError, ProviderId, RetryPolicy, TooLargeLimit,
};
use svapna_store::{LimitUnit, NoRoom, Unreadable};

use crate::support::{
    Ch, DEFAULT_MODEL, Rows, after, caps, chat, chunk, ci1, clock, close, cnr, other, parts,
    patch_file, rate_minute, reask_note, respond, s, secs, sized, sse, sse_text, task, text_part,
    thought, tool_call, typed, versioned,
};

#[test]
fn t07_role_value() {
    assert_eq!(JudgeRole::CompletionJudge.as_str(), "completionJudge");
    assert_eq!(JudgeRole::JudgeLight.as_str(), "judgeLight");
    assert_eq!(JudgeRole::JudgeStrong.as_str(), "judgeStrong");
}

#[tokio::test(start_paused = true)]
async fn t07_auto_judge_never_writes_completion_rows() {
    let fake = Arc::new(FakeProvider::new(clock()));
    let provider: Arc<dyn Provider> = fake.clone();
    let (judge, _) = Judge::from_config(&JudgeConfig::default(), provider, clock());
    let rows = Arc::new(Rows::default());
    let sink: Arc<dyn svapna_judge::Meter> = rows.clone();
    let meter = svapna_judge::MeterHandle {
        owner: "t".to_owned(),
        chat_id: None,
        meter: sink,
    };
    let input = JudgeInput {
        action: JudgeAction::file("read_file", "W\\src\\main.rs", true),
        ..JudgeInput::default()
    };
    fake.push([
        FakeStep::err(ProviderError::Transient),
        chat("ALLOW ordinaryDevelopment"),
    ]);
    judge.judge(&input, &meter).await;
    fake.assert_done();
    let roles: Vec<JudgeRole> = rows.all().iter().map(|r| r.role).collect();
    assert!(!roles.is_empty(), "{roles:?}");
    assert!(
        roles
            .iter()
            .all(|r| matches!(r, JudgeRole::JudgeLight | JudgeRole::JudgeStrong)),
        "{roles:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn t15_default_model_one_source() {
    let h = Ch::new();
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    assert_eq!(h.judge.model(), DEFAULT_MODEL);
    assert_eq!(h.judge.model(), DEFAULT_JUDGE_STRONG);
    h.push([chat("DONE")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.model, DEFAULT_JUDGE_STRONG);
    assert_eq!(h.requests()[0].model, DEFAULT_JUDGE_STRONG);

    let h = Ch::with(Some("gemini-4-flash"), &[]);
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    h.push([chat("DONE")]);
    h.ci1().await;
    assert_eq!(h.requests()[0].model, "gemini-4-flash");
}

#[tokio::test(start_paused = true)]
async fn t16_bad_values_fall_back() {
    let invalid = ConfigWarning::InvalidValue {
        key: COMPLETION_JUDGE_KEY.to_owned(),
    };
    let not_chat = ConfigWarning::NotAChatModel {
        key: COMPLETION_JUDGE_KEY.to_owned(),
    };
    let rows: [(&str, Vec<ConfigWarning>, &str); 4] = [
        ("../bad", vec![invalid.clone()], DEFAULT_MODEL),
        ("", vec![invalid], DEFAULT_MODEL),
        ("gemini-decision-1", vec![not_chat], DEFAULT_MODEL),
        ("my-model", vec![], "my-model"),
    ];
    for (value, warnings, model) in rows {
        let h = Ch::with(Some(value), &[]);
        assert_eq!(h.warnings, warnings, "{value:?}");
        assert_eq!(h.judge.model(), model, "{value:?}");
        for w in &h.warnings {
            assert_eq!(w.key(), "models.completionJudge");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t19_pinned_thinking_level() {
    assert_eq!(COMPLETION_THINKING_LEVEL, "medium");
    let h = Ch::new();
    h.push([chat("done"), chat("DONE")]);
    h.ci1().await;
    h.done();
    for (request, body) in h.requests().iter().zip(h.bodies()) {
        assert_eq!(request.thinking_level.as_deref(), Some("medium"));
        assert_eq!(
            body["generationConfig"],
            json!({ "thinkingConfig": { "thinkingLevel": "medium" } })
        );
    }
    for levels in [&["low", "high"][..], &[][..]] {
        let h = Ch::with(Some("test-model"), &[("test-model", caps(None, levels))]);
        h.push([chat("DONE")]);
        h.ci1().await;
        assert_eq!(h.requests()[0].thinking_level, None, "{levels:?}");
        assert!(
            h.bodies()[0].get("generationConfig").is_none(),
            "{levels:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t20_golden_request() {
    let h = Ch::new();
    h.push([chat("DONE")]);
    h.ci1().await;
    h.done();
    let (task, diff) = ci1();
    let expected = json!({
        "cacheControl": { "mode": "OFF" },
        "contents": [{ "role": "user", "parts": [{ "text": render_completion(&task, &diff) }] }],
        "systemInstruction": { "parts": [{ "text": COMPLETION_PROMPT }] },
        "generationConfig": { "thinkingConfig": { "thinkingLevel": "medium" } },
        "store": false
    });
    assert_eq!(h.bodies()[0], expected);
    assert!(!h.raw_bodies()[0].contains("\\r"));
    let request = &h.requests()[0];
    assert_eq!(request.retry, RetryPolicy::Judge);
    assert_eq!(request.deadline, Some(Duration::from_secs(60)));
    assert_eq!(COMPLETION_DEADLINE, Duration::from_secs(60));
    assert_eq!(request.model, "gemini-helium");
    assert!(request.tools.is_empty(), "{:?}", request.tools);
    assert!(!request.no_tool_calls);
    assert_eq!(request.system, COMPLETION_PROMPT);
    assert_eq!(request.messages.len(), 1);
}

fn prefix(body: &Value) -> (Value, Value, Value, bool) {
    (
        body["cacheControl"].clone(),
        body["systemInstruction"].clone(),
        body["generationConfig"].clone(),
        body.get("tools").is_some(),
    )
}

/// T-O5-21 and T-CW-08: the second ask and every other check begin alike, and none writes to Gemini's cache (GV CW1).
#[tokio::test(start_paused = true)]
async fn t21_stable_prefix() {
    let h = Ch::new();
    let (task1, diff1) = ci1();
    let task2 = CompletionTask {
        user_messages: vec![vec![typed("Something else entirely.")]],
        ..task1.clone()
    };
    let diff2 = other(vec![sized("src/big.rs", 6000)]);
    h.push([chat("DONE"), chat("DONE"), chat("done"), chat("DONE")]);
    h.run(&task1, &diff1).await;
    h.run(&task2, &diff2).await;
    h.run(&task1, &diff1).await;
    h.done();
    let bodies = h.bodies();
    assert_eq!(bodies.len(), 4);
    let first = prefix(&bodies[0]);
    assert_eq!(first.0, json!({ "mode": "OFF" }));
    for b in &bodies {
        assert_eq!(prefix(b), first);
    }
    assert_ne!(bodies[0]["contents"], bodies[1]["contents"]);
    let h2 = Ch::new();
    h2.push([chat("DONE")]);
    h2.run(&task1, &diff1).await;
    assert_eq!(prefix(&h2.bodies()[0]), first);
}

#[tokio::test(start_paused = true)]
async fn t22_retry_and_deadline() {
    for (delay, second) in [(Some(20.0), 20.0), (Some(60.0), 60.0), (None, 60.0)] {
        let h = Ch::over_ft(vec![rate_minute(delay), sse_text("DONE")]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, CompletionVerdict::Done, "{delay:?}");
        assert!(
            close(h.send_times()[1], second),
            "{delay:?}: {:?}",
            h.send_times()
        );
        assert_eq!(h.rows().len(), 1);
        assert_eq!(h.rows()[0].attempts, 2);
    }
    let h = Ch::over_ft(vec![rate_minute(Some(60.5))]);
    let o = h.ci1().await;
    assert_eq!(o.verdict, cnr(CompletionCause::RateLimited));
    assert!(close(h.now(), 0.0), "{}", h.now());
    assert_eq!(h.rows()[0].attempts, 1);

    let h = Ch::over_ft(vec![rate_minute(Some(1.0)), rate_minute(Some(1.0))]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::RateLimited));
    assert_eq!(h.rows()[0].attempts, 2);

    let rows: [(FakeExchange, CompletionCause); 4] = [
        (
            respond("synthetic-decide-429-per-day"),
            CompletionCause::QuotaExhausted,
        ),
        (respond("synthetic-decide-503"), CompletionCause::Transient),
        (respond("synthetic-decide-500"), CompletionCause::Transient),
        (FakeExchange::ConnectError, CompletionCause::Transient),
    ];
    for (exchange, cause) in rows {
        let h = Ch::over_ft(vec![exchange]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, cnr(cause));
        assert_eq!(h.send_times().len(), 1, "{cause:?}: no retry");
        assert_eq!(h.rows()[0].attempts, 1, "{cause:?}");
    }

    let h = Ch::over_ft(vec![FakeExchange::Stall]);
    let o = h.ci1().await;
    assert_eq!(o.verdict, cnr(CompletionCause::Timeout));
    assert!(close(h.now(), 60.0), "{}", h.now());
    assert_eq!(h.rows()[0].attempts, 1);

    let h = Ch::over_ft(vec![after(59.999, sse_text("DONE"))]);
    assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done);

    let h = Ch::over_ft(vec![after(59.0, rate_minute(None)), FakeExchange::Stall]);
    let o = h.ci1().await;
    assert_eq!(o.verdict, cnr(CompletionCause::Timeout));
    assert!(close(h.now(), 179.0) && h.now() < 180.0, "{}", h.now());
}

#[tokio::test(start_paused = true)]
async fn t23_errors_map_to_causes() {
    let fp_rows: Vec<(ProviderError, u32, CompletionCause, usize)> = vec![
        (
            ProviderError::AuthFailed {
                cause: AuthCause::KeyMissing,
            },
            0,
            CompletionCause::AuthFailed,
            0,
        ),
        (
            ProviderError::AuthFailed {
                cause: AuthCause::KeyRejected,
            },
            1,
            CompletionCause::AuthFailed,
            1,
        ),
        (
            ProviderError::ModelNotFound,
            1,
            CompletionCause::ModelNotFound,
            1,
        ),
        (
            ProviderError::InvalidRequest {
                message: "x".to_owned(),
            },
            1,
            CompletionCause::InvalidRequest,
            1,
        ),
        (
            ProviderError::RequestTooLarge {
                limit: TooLargeLimit::AccountTokensPerMinute,
                input_tokens: 10,
                max: 5,
            },
            0,
            CompletionCause::RequestTooLarge,
            0,
        ),
        (
            ProviderError::Blocked {
                reason: "SAFETY".to_owned(),
            },
            1,
            CompletionCause::Blocked,
            1,
        ),
    ];
    for (error, attempts, cause, rows) in fp_rows {
        let h = Ch::new();
        h.push([FakeStep::Error { error, attempts }]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, cnr(cause));
        assert_eq!(h.rows().len(), rows, "{cause:?}");
        assert_eq!(h.requests().len(), 1, "{cause:?}: no re-ask");
    }

    let h = Ch::over_ft_key(Vec::new(), false);
    let o = h.ci1().await;
    assert_eq!(o.verdict, cnr(CompletionCause::AuthFailed));
    assert_eq!(h.rows().len(), 0);
    assert_eq!(o.model, DEFAULT_MODEL);
    assert_eq!(o.model_version, None);

    let ft_rows: [(&str, CompletionCause); 6] = [
        (
            "synthetic-decide-400-api-key-invalid",
            CompletionCause::AuthFailed,
        ),
        ("synthetic-decide-401", CompletionCause::AuthFailed),
        ("synthetic-decide-403", CompletionCause::AuthFailed),
        (
            "synthetic-decide-404-not-found",
            CompletionCause::ModelNotFound,
        ),
        (
            "synthetic-decide-400-invalid-request",
            CompletionCause::InvalidRequest,
        ),
        (
            "synthetic-decide-400-other-string",
            CompletionCause::InvalidRequest,
        ),
    ];
    for (name, cause) in ft_rows {
        let h = Ch::over_ft(vec![respond(name)]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, cnr(cause), "{name}");
        assert_eq!(h.rows().len(), 1, "{name}");
    }
    let blocked_prompt = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
    for exchange in [
        sse(&[blocked_prompt]),
        sse(&[chunk(&json!([{ "text": "DONE" }]), Some("SAFETY"))]),
    ] {
        let h = Ch::over_ft(vec![exchange, sse_text("DONE")]);
        let o = h.ci1().await;
        assert_eq!(o.verdict, cnr(CompletionCause::Blocked));
        assert_eq!(h.ft().remaining(), 1, "no re-ask after a block");
        assert_eq!(h.rows().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn t24_answer_is_non_thought_text() {
    let rows: Vec<(Vec<svapna_provider::Part>, CompletionVerdict)> = vec![
        (
            vec![text_part("DO"), text_part("NE")],
            CompletionVerdict::Done,
        ),
        (
            vec![text_part("NOT_DONE a"), text_part(" b")],
            crate::support::not_done("a b"),
        ),
        (
            vec![thought("NOT_DONE SENTINEL-t-7f3a", "s1"), text_part("DONE")],
            CompletionVerdict::Done,
        ),
        (
            vec![
                text_part("NOT_DONE parser"),
                thought("UNSURE SENTINEL-u-7f3a", "s2"),
            ],
            crate::support::not_done("parser"),
        ),
    ];
    for (answer, want) in rows {
        let h = Ch::new();
        h.push([parts(answer)]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, want);
        let record = format!("{o:?}");
        assert!(
            !record.contains("SENTINEL-t") && !record.contains("SENTINEL-u"),
            "{record}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t25_tool_calls_and_cut_stream() {
    let h = Ch::new();
    h.push([parts(vec![tool_call("read_file", &json!({ "path": "x" }))])]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
    assert_eq!(h.requests().len(), 1);
    assert_eq!(h.rows().len(), 1);
    assert_eq!(o.calls.len(), 1);
    assert_eq!(o.calls[0].result, CompletionCallResult::MalformedVerdict);

    for step in [
        FakeStep::err(ProviderError::MalformedToolCall),
        parts(vec![text_part("DONE"), tool_call("x", &json!({}))]),
    ] {
        let h = Ch::new();
        h.push([step]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
        assert_eq!(h.requests().len(), 1);
        assert_eq!(o.calls[0].result, CompletionCallResult::MalformedVerdict);
    }

    let h = Ch::new();
    h.push([chat("done"), parts(vec![tool_call("x", &json!({}))])]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
    assert_eq!(h.requests().len(), 2);
    assert_eq!(h.rows().len(), 2);

    let tool = json!([{ "functionCall": { "name": "run_shell", "args": { "command": "ls" } } }]);
    for exchange in [
        sse(&[chunk(&tool, Some("STOP"))]),
        sse(&[chunk(&json!([]), Some("MALFORMED_FUNCTION_CALL"))]),
    ] {
        let h = Ch::over_ft(vec![exchange, sse_text("DONE")]);
        let o = h.ci1().await;
        assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
        assert_eq!(h.ft().remaining(), 1, "no re-ask after a tool call");
        assert_eq!(o.calls[0].result, CompletionCallResult::MalformedVerdict);
    }

    let cut = sse(&[chunk(&json!([{ "text": "DONE" }]), None)]);
    let h = Ch::over_ft(vec![cut, sse_text("DONE")]);
    let o = h.ci1().await;
    assert_eq!(o.verdict, cnr(CompletionCause::Transient));
    assert_eq!(h.ft().remaining(), 1, "no re-ask after a cut stream");
}

#[tokio::test(start_paused = true)]
async fn t26_reask_built_exactly() {
    let h = Ch::new();
    let mut first = parts(vec![thought("hm", "sigA"), text_part("done")]);
    if let FakeStep::Chat(c) = &mut first {
        c.usage.model_version = Some("v1".to_owned());
    }
    h.push([first, chat("DONE")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    let raw = h.raw_bodies();
    let bodies = h.bodies();
    assert_eq!(bodies.len(), 2);
    assert_eq!(
        bodies[0]["systemInstruction"],
        bodies[1]["systemInstruction"]
    );
    assert_eq!(bodies[0]["generationConfig"], bodies[1]["generationConfig"]);
    let c0 = bodies[0]["contents"][0].to_string();
    assert_eq!(bodies[1]["contents"][0].to_string(), c0);
    assert!(raw[1].contains(&serde_json::to_string(&bodies[0]["contents"][0]).expect("JSON")));
    let contents = bodies[1]["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 3);
    assert_eq!(contents[1]["role"], "model");
    let model_parts = contents[1]["parts"].as_array().expect("parts");
    assert_eq!(model_parts.len(), 2);
    assert_eq!(model_parts[0]["text"], "hm");
    assert_eq!(model_parts[0]["thoughtSignature"], "sigA");
    assert_eq!(model_parts[1]["text"], "done");
    assert_eq!(contents[2]["role"], "user");
    assert_eq!(contents[2]["parts"], json!([{ "text": reask_note() }]));
    assert_eq!(h.rows().len(), 2);
    assert_eq!(o.calls.len(), 2);
    assert!(!o.calls[0].re_ask);
    assert!(o.calls[1].re_ask);
    assert_eq!(o.calls[0].model_version.as_deref(), Some("v1"));

    let h = Ch::new();
    h.push([chat("done"), chat("DONE.")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
    assert_eq!(h.requests().len(), 2);

    let h = Ch::new();
    h.push([parts(Vec::new())]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::MalformedVerdict));
    assert_eq!(h.requests().len(), 1);
    assert_eq!(o.calls[0].result, CompletionCallResult::MalformedVerdict);

    let h = Ch::new();
    h.push([parts(vec![thought("DONE", "sigB")]), chat("DONE")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    let model = &h.bodies()[1]["contents"][1];
    assert_eq!(model["parts"][0]["thoughtSignature"], "sigB");
    assert_eq!(
        o.calls[0].result,
        CompletionCallResult::Text {
            text: String::new()
        },
        "a thought-only answer logs an empty result"
    );

    let h = Ch::new();
    h.push([chat(""), chat("DONE")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    let model = &h.bodies()[1]["contents"][1];
    assert_eq!(model["role"], "model");
    assert_eq!(model["parts"], json!([{ "text": "" }]));
}

#[tokio::test(start_paused = true)]
async fn t26_reask_over_the_real_client() {
    let thought_only = json!([{ "text": "DONE", "thought": true, "thoughtSignature": "c2lnQg==" }]);
    let empty_text = json!([{ "text": "" }]);
    let signed = json!([{ "text": "done", "thoughtSignature": "c2lnQQ==" }]);
    let h = Ch::over_ft(vec![sse(&[chunk(&signed, Some("STOP"))]), sse_text("DONE")]);
    assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done);
    let model = &h.bodies()[1]["contents"][1];
    assert_eq!(model["parts"][0]["text"], "done");
    assert_eq!(model["parts"][0]["thoughtSignature"], "c2lnQQ==");

    for (answer, label) in [(thought_only, "thought only"), (empty_text, "empty text")] {
        let h = Ch::over_ft(vec![sse(&[chunk(&answer, Some("STOP"))]), sse_text("DONE")]);
        let o = h.ci1().await;
        assert_eq!(o.verdict, CompletionVerdict::Done, "{label}");
        assert_eq!(h.ft().remaining(), 0, "{label}: one re-ask");
        let bodies = h.bodies();
        assert_eq!(bodies.len(), 2, "{label}");
        assert_eq!(bodies[1]["contents"][1]["role"], "model", "{label}");
        assert_eq!(
            bodies[1]["contents"][2]["parts"][0]["text"],
            reask_note(),
            "{label}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t27_cancel_drops_the_call() {
    let (task, diff) = ci1();
    let h = Ch::new();
    h.push([FakeStep::delay(secs(30.0), chat("DONE"))]);
    let cut = tokio::time::timeout(secs(10.0), h.judge.judge(&task, &diff, &h.meter)).await;
    assert!(cut.is_err(), "the judgement was cut off");
    let rows = h.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].attempts, 1);
    assert!(!rows[0].tokens_complete);
    assert_eq!(rows[0].input_tokens, None);
    assert_eq!(rows[0].role, JudgeRole::CompletionJudge);

    let h = Ch::new();
    h.push([chat("done"), FakeStep::delay(secs(30.0), chat("DONE"))]);
    let cut = tokio::time::timeout(secs(10.0), h.judge.judge(&task, &diff, &h.meter)).await;
    assert!(cut.is_err());
    let rows = h.rows();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].tokens_complete);
    assert!(!rows[1].tokens_complete);

    let h = Ch::over_ft(vec![rate_minute(None), sse_text("DONE")]);
    let cut = tokio::time::timeout(secs(30.0), h.judge.judge(&task, &diff, &h.meter)).await;
    assert!(cut.is_err());
    assert_eq!(h.send_times().len(), 1, "no second request");
    let rows = h.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].attempts, 1);
    assert!(!rows[0].tokens_complete);
}

fn padded(base_criteria_len: usize) -> CompletionTask {
    task(&s(base_criteria_len))
}

fn content_len(criteria: usize) -> usize {
    render_completion(&padded(criteria), &CompletionDiff::default()).len()
}

fn criteria_for_total(total: usize) -> usize {
    let empty = content_len(0);
    total - COMPLETION_PROMPT.len() - empty
}

#[tokio::test(start_paused = true)]
async fn t29_cant_fit_before_the_call() {
    let test_model = [("test-model", caps(Some(10_000), &["medium"]))];
    let n = criteria_for_total(30_000);
    assert_eq!(COMPLETION_PROMPT.len() + content_len(n), 30_000);
    let h = Ch::with(Some("test-model"), &test_model);
    h.push([chat("DONE")]);
    let o = h.run(&padded(n), &CompletionDiff::default()).await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    assert!(h.raw_bodies()[0].len() > 30_000, "framing is not counted");

    let h = Ch::with(Some("test-model"), &test_model);
    let o = h.run(&padded(n + 1), &CompletionDiff::default()).await;
    assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge));
    assert_eq!(h.requests().len(), 0);
    assert_eq!(h.rows().len(), 0);
    assert!(o.calls.is_empty(), "{:?}", o.calls);
    assert_eq!(o.model, "test-model");
    assert_eq!(o.model_version, None);

    assert_eq!(COMPLETION_INPUT_CEILING, 100_000);
    let n = criteria_for_total(300_000);
    let h = Ch::new();
    h.push([chat("DONE")]);
    let o = h.run(&padded(n), &CompletionDiff::default()).await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    let h = Ch::new();
    let o = h.run(&padded(n + 1), &CompletionDiff::default()).await;
    assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge));
    assert_eq!(h.requests().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn t29_the_smaller_of_the_cap_and_the_models_limit() {
    for (own, limit) in [
        (1_000_000, 100_000),
        (100_001, 100_000),
        (100_000, 100_000),
        (99_999, 99_999),
    ] {
        let model = [("test-model", caps(Some(own), &["medium"]))];
        let n = criteria_for_total(limit * 3);
        let h = Ch::with(Some("test-model"), &model);
        h.push([chat("DONE")]);
        let o = h.run(&padded(n), &CompletionDiff::default()).await;
        h.done();
        assert_eq!(o.verdict, CompletionVerdict::Done, "{own}");

        let h = Ch::with(Some("test-model"), &model);
        let o = h.run(&padded(n + 1), &CompletionDiff::default()).await;
        assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge), "{own}");
        assert_eq!(h.requests().len(), 0, "{own}");
        assert_eq!(h.rows().len(), 0, "{own}");
        assert!(o.calls.is_empty(), "{own}: {:?}", o.calls);
    }
}

#[tokio::test(start_paused = true)]
async fn t30_the_cap_holds_early_and_on_the_reask() {
    let large = [("test-model", caps(Some(1_000_000), &["medium"]))];
    let h = Ch::with(Some("test-model"), &large);
    let changes: Vec<Change> = (0..10_000)
        .map(|i| Change {
            path: format!("src/generated/module_{i:05}/file_0000.rs"),
            status: ChangeStatus::Added,
        })
        .collect();
    let (task, _) = ci1();
    let early = h
        .judge
        .too_large_early(&task, &changes)
        .expect("stops early");
    assert_eq!(early.verdict, cnr(CompletionCause::RequestTooLarge));
    assert!(h.judge.too_large_early(&task, &changes[..2]).is_none());

    let h = Ch::with(Some("test-model"), &large);
    h.push([chat(&format!("done {}", s(300_000)))]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge));
    assert_eq!(h.requests().len(), 1, "no re-ask");
    assert_eq!(h.rows().len(), 1, "the first call's row stays");
}

#[tokio::test(start_paused = true)]
async fn t30_cant_fit_early_and_on_the_reask() {
    let small = [("test-model", caps(Some(2_000), &["medium"]))];
    let h = Ch::with(Some("test-model"), &small);
    let changes: Vec<Change> = (0..5_000)
        .map(|i| Change {
            path: format!("src/generated/module_{i:05}/file_0000.rs"),
            status: ChangeStatus::Added,
        })
        .collect();
    let (task, _) = ci1();
    let early = h
        .judge
        .too_large_early(&task, &changes)
        .expect("stops early");
    assert_eq!(early.verdict, cnr(CompletionCause::RequestTooLarge));
    assert!(early.calls.is_empty(), "{:?}", early.calls);
    assert_eq!(early.model, "test-model");
    assert_eq!(early.model_version, None);
    assert!(h.judge.too_large_early(&task, &changes[..2]).is_none());

    let limit = [("test-model", caps(Some(10_000), &["medium"]))];
    for first in [
        chat(&format!("done {}", s(30_000))),
        parts(vec![thought(&s(30_000), "sig"), text_part("done")]),
    ] {
        let h = Ch::with(Some("test-model"), &limit);
        h.push([first]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge));
        assert_eq!(h.requests().len(), 1, "no re-ask");
        assert_eq!(h.rows().len(), 1, "the first call's row stays");
        assert_eq!(o.calls.len(), 1);
    }
}

const USED_UP: NoRoom = NoRoom::Reached {
    unit: LimitUnit::Calls,
    limit: 5,
    used: 5,
};

const UNREADABLE: NoRoom = NoRoom::Unreadable(Unreadable::Meter);

#[tokio::test(start_paused = true)]
async fn t31_the_users_own_daily_limit() {
    let (task, diff) = ci1();
    let h = Ch::new();
    h.rows.answer(&[Err(USED_UP)]);
    let o = h.run(&task, &diff).await;
    assert_eq!(o.verdict, cnr(CompletionCause::DailyLimit));
    assert_eq!(h.requests().len(), 0);
    assert_eq!(h.rows().len(), 0);
    assert!(o.calls.is_empty(), "{:?}", o.calls);
    assert_eq!(o.model, DEFAULT_MODEL);

    let h = Ch::new();
    h.push([chat("done")]);
    h.rows.answer(&[Ok(()), Err(USED_UP)]);
    let o = h.run(&task, &diff).await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::DailyLimit));
    assert_eq!(h.requests().len(), 1);
    assert_eq!(h.rows().len(), 1);
    assert_eq!(o.calls.len(), 1);

    let h = Ch::new();
    h.rows.answer(&[Err(UNREADABLE)]);
    let o = h.run(&task, &diff).await;
    assert_eq!(o.verdict, cnr(CompletionCause::LimitUnreadable));
    assert_eq!(h.requests().len(), 0);
    assert_eq!(h.rows().len(), 0);

    let h = Ch::new();
    h.push([chat("done")]);
    h.rows.answer(&[Ok(()), Err(UNREADABLE)]);
    let o = h.run(&task, &diff).await;
    h.done();
    assert_eq!(o.verdict, cnr(CompletionCause::LimitUnreadable));
    assert_eq!(h.rows().len(), 1);
    assert_eq!(o.calls.len(), 1);

    let each = (ProviderId::Gemini, JudgeRole::CompletionJudge);
    let h = Ch::new();
    h.push([chat("done"), chat("DONE")]);
    let o = h.run(&task, &diff).await;
    h.done();
    assert_eq!(o.verdict, CompletionVerdict::Done);
    assert_eq!(
        h.rows.asked(),
        [each, each],
        "one check per call, the re-ask included, and each names the call's provider"
    );
    let h = Ch::new();
    h.push([chat("done")]);
    h.rows.answer(&[Ok(()), Err(USED_UP)]);
    h.run(&task, &diff).await;
    assert_eq!(h.rows.asked(), [each, each]);
    assert_eq!(h.rows.answers_left(), 0);

    let h = Ch::with(Some("my-model"), &[]);
    h.rows.answer(&[Err(USED_UP)]);
    let o = h.run(&task, &diff).await;
    assert_eq!(o.model, "my-model");
    assert_eq!(o.model_version, None);
}

#[tokio::test(start_paused = true)]
async fn t60_outcome_shape() {
    let h = Ch::new();
    h.push([versioned("DONE", "gemini-helium-001")]);
    let o = h.ci1().await;
    assert_eq!(o.model, "gemini-helium");
    assert_eq!(o.model_version.as_deref(), Some("gemini-helium-001"));
    let h = Ch::new();
    h.push([chat("DONE")]);
    assert_eq!(h.ci1().await.model_version, None);

    let h = Ch::with(Some("gemini-decision-1"), &[]);
    let big = task(&s(400_000));
    let o = h.run(&big, &CompletionDiff::default()).await;
    assert_eq!(o.verdict, cnr(CompletionCause::RequestTooLarge));
    assert_eq!(o.model, "gemini-helium");
    assert_eq!(o.model_version, None);

    let h = Ch::new();
    let diff = other(vec![patch_file(
        "src/a.rs",
        ChangeStatus::Modified,
        "@@ -1 +1 @@\n+x\n",
    )]);
    h.rows.answer(&[Err(USED_UP)]);
    let o = h.run(&task("c"), &diff).await;
    assert_eq!(o.model, DEFAULT_MODEL);
    assert_eq!(o.model_version, None);
}
