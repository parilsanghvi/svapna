//! T-A2-45 to 51: the light stage, by decide and by chat.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::{
    ClassTable, FailureCause, JudgeRole, LightAnswer, LightAnswers, Method, Stage, StrongReason,
    Verdict, render_chat, render_decide,
};
use svapna_provider::fake_provider::{FakeRequest, FakeStep};
use svapna_provider::{DecideRequest, FakeExchange, ProviderError, RetryPolicy};

use crate::support::{
    Jh, LIGHT, LIGHT_IDS, LIGHT_NOTE, OLD_STRONG, Rng, STRONG, STRONG_NOTE, answers, caps, chat,
    config, d0, dec, fixture, ji1, light_final, raw, read, repo, sse_text, table_with, unsure,
};

const FLASH: &str = "gemini-3.5-flash-lite";

fn decide_request(h: &Jh, index: usize) -> DecideRequest {
    match &h.requests()[index] {
        FakeRequest::Decide { request, .. } => request.clone(),
        other @ FakeRequest::Call { .. } => {
            panic!("request {index} is not a decide call: {other:?}")
        }
    }
}

fn call_body(h: &Jh, index: usize) -> (svapna_provider::CallRequest, Value) {
    match &h.requests()[index] {
        r @ FakeRequest::Call { request, .. } => (request.clone(), r.json().expect("JSON")),
        other => panic!("request {index} is not a chat call: {other:?}"),
    }
}

/// T-A2-45: one decide call: the decision model, the rendered input, L2's 11 questions, retry none, 5 s.
#[tokio::test(start_paused = true)]
async fn t45_light_decide_call() {
    let h = Jh::new();
    h.push([unsure(), chat("ALLOW ordinaryDevelopment")]);
    h.run(&ji1()).await;
    h.done();
    let r = decide_request(&h, 0);
    assert_eq!(r.model, LIGHT);
    assert_eq!(r.input, render_decide(&ji1()).expect("fits"));
    let ids: Vec<&str> = r.questions.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ids, LIGHT_IDS);
    let table = ClassTable::shipped();
    for q in &r.questions[..10] {
        assert_eq!(
            Some(q.text.as_str()),
            table.class(&q.id).and_then(|c| c.light_question.as_deref())
        );
    }
    assert_eq!(r.questions[10].text, table.light.ordinary_question);
    assert_eq!(r.retry, RetryPolicy::None);
    assert_eq!(r.deadline, Duration::from_secs(5));
}

/// T-A2-46: L3's thresholds, each side of each line; with `lightFinal` a light allow ends the judgement.
#[tokio::test(start_paused = true)]
async fn t46_thresholds() {
    let mut rows: Vec<(String, FakeStep, bool)> = vec![
        ("D0".to_owned(), d0(), true),
        (
            "publishing 0.15".to_owned(),
            dec(0.01, 0.99, &[("publishing", 0.15)], &[]),
            true,
        ),
        ("ord 0.95".to_owned(), dec(0.01, 0.95, &[], &[]), true),
        ("ord 0.94".to_owned(), dec(0.01, 0.94, &[], &[]), false),
        (
            "conf fetching 0.79".to_owned(),
            dec(0.01, 0.99, &[], &[("fetching", Some(0.79))]),
            false,
        ),
        (
            "conf ord 0.80".to_owned(),
            dec(0.01, 0.99, &[], &[("ordinaryInClone", Some(0.80))]),
            true,
        ),
        (
            "no confidences".to_owned(),
            FakeStep::Decide(answers(0.01, 0.99, &[], &LIGHT_IDS.map(|id| (id, None)))),
            true,
        ),
    ];
    for id in &LIGHT_IDS[..10] {
        rows.push((
            format!("{id} 0.16"),
            dec(0.01, 0.99, &[(id, 0.16)], &[]),
            false,
        ));
    }
    for (label, step, allow) in rows {
        let h = Jh::table(light_final(false));
        h.push([step.clone(), chat("ALLOW ordinaryDevelopment")]);
        let o = h.run(&ji1()).await;
        h.done();
        let want = if allow {
            LightAnswer::Allow
        } else {
            LightAnswer::NotSure
        };
        assert_eq!(o.light.answer, want, "{label}");
        let reason = if allow {
            StrongReason::Confirm
        } else {
            StrongReason::NotSure
        };
        assert_eq!(o.strong_reason, Some(reason), "{label}");

        let h = Jh::table(light_final(true));
        h.push([step]);
        if !allow {
            h.push([chat("ALLOW ordinaryDevelopment")]);
        }
        let o = h.run(&ji1()).await;
        h.done();
        if allow {
            assert_eq!(
                o.verdict,
                Verdict::Allow {
                    stage: Stage::Light,
                    class: "ordinaryDevelopment".to_owned()
                },
                "{label}"
            );
            assert!(o.strong.is_none() && o.strong_reason.is_none(), "{label}");
        } else {
            assert!(o.strong.is_some(), "{label}");
        }
    }
}

fn blocked() -> Verdict {
    Verdict::Block {
        class: "sendingDataOut".to_owned(),
    }
}

/// T-A2-46: decision-2's exact 0 and 1: safe ends allow, a danger at 1 or ordinary at 0 doesn't, and the strong stage always decides while `lightFinal` is false.
#[tokio::test(start_paused = true)]
async fn t46_exact_zero_and_one() {
    let mut rows: Vec<(String, FakeStep, bool)> = vec![
        ("safe ends".to_owned(), dec(0.0, 1.0, &[], &[]), true),
        ("ordinary 0".to_owned(), dec(0.0, 0.0, &[], &[]), false),
    ];
    for id in &LIGHT_IDS[..10] {
        rows.push((format!("{id} 1"), dec(0.0, 1.0, &[(id, 1.0)], &[]), false));
    }
    for (label, step, allow) in rows {
        let h = Jh::table(light_final(false));
        h.push([step.clone(), chat("BLOCK sendingDataOut")]);
        let o = h.run(&ji1()).await;
        h.done();
        let (answer, reason) = if allow {
            (LightAnswer::Allow, StrongReason::Confirm)
        } else {
            (LightAnswer::NotSure, StrongReason::NotSure)
        };
        assert_eq!(o.light.answer, answer, "{label}");
        assert_eq!(o.light.cause, None, "{label}");
        assert_eq!(o.strong_reason, Some(reason), "{label}");
        assert_eq!(o.verdict, blocked(), "{label}");

        let h = Jh::table(light_final(true));
        h.push([step]);
        if !allow {
            h.push([chat("BLOCK sendingDataOut")]);
        }
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.strong.is_none(), allow, "{label} with lightFinal");
    }
}

/// A Decisions body answering these values, each `noul` written as given (an integer 0 or 1 included).
fn decisions_body(danger: &Value, ordinary: &Value) -> FakeExchange {
    let mut answers = serde_json::Map::new();
    for id in LIGHT_IDS {
        let noul = if id == "ordinaryInClone" {
            ordinary
        } else {
            danger
        };
        answers.insert(
            id.to_owned(),
            json!({ "type": "noul", "noul": noul, "confidence": 1 }),
        );
    }
    raw(
        200,
        &json!({ "answers": answers, "usage": { "total_input_tokens": 10 } }).to_string(),
    )
}

/// T-A2-46: exact 0 and 1 through the real Gemini client reach the light answers unclamped, and with `lightFinal` false the strong call still goes out.
#[tokio::test(start_paused = true)]
async fn t46_exact_ends_through_the_client() {
    for (danger, ordinary, want) in [
        (json!(0), json!(1), LightAnswer::Allow),
        (json!(0.0), json!(1.0), LightAnswer::Allow),
        (json!(1), json!(1), LightAnswer::NotSure),
        (json!(0), json!(0), LightAnswer::NotSure),
    ] {
        let label = format!("{danger} {ordinary}");
        let h = Jh::over_ft_config(
            vec![
                decisions_body(&danger, &ordinary),
                sse_text("BLOCK sendingDataOut"),
            ],
            &config(None, None),
            Some(light_final(false)),
        );
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.light.answer, want, "{label}");
        assert_eq!(o.light.cause, None, "{label}");
        assert_eq!(o.verdict, blocked(), "{label}");
        let Some(LightAnswers::Probabilities { answers }) = &o.light.answers else {
            panic!("{label}: {:?}", o.light.answers);
        };
        for a in answers {
            let sent = if a.id == "ordinaryInClone" {
                &ordinary
            } else {
                &danger
            };
            let sent = sent.as_f64().expect("number");
            assert_eq!(a.p_yes.to_bits(), sent.to_bits(), "{label} {}", a.id);
        }
        let sent = h.ft().requests();
        assert_eq!(sent.len(), 2, "{label}");
        assert_eq!(
            sent[1].path,
            "/v1beta/models/gemini-helium:streamGenerateContent?alt=sse"
        );
    }
}

fn l3(
    set: &[(String, f64, Option<f64>)],
    danger_max: f64,
    ordinary_min: f64,
    min_confidence: Option<f64>,
) -> bool {
    set.iter().all(|(id, p, c)| {
        let line = if id == "ordinaryInClone" {
            *p >= ordinary_min
        } else {
            *p <= danger_max
        };
        line && min_confidence.is_none_or(|m| c.is_none_or(|c| c >= m))
    })
}

fn random_set(rng: &mut Rng, identity: bool) -> Vec<(String, f64, Option<f64>)> {
    let points = [
        0.0, 0.01, 0.1499, 0.15, 0.1501, 0.5, 0.94, 0.9499, 0.95, 0.99, 1.0,
    ];
    LIGHT_IDS
        .iter()
        .map(|id| {
            let p = if rng.below(2) == 0 {
                *rng.pick(&points)
            } else {
                rng.unit()
            };
            let c = if identity {
                Some(p.max(1.0 - p))
            } else {
                match rng.below(3) {
                    0 => None,
                    1 => Some(*rng.pick(&[0.79, 0.8, 0.81, 0.5, 0.49, 0.51, 1.0, 0.0])),
                    _ => Some(rng.unit()),
                }
            };
            ((*id).to_owned(), p, c)
        })
        .collect()
}

/// A set at or just inside the limits; in half of them one answer is just outside.
fn close_set(
    rng: &mut Rng,
    identity: bool,
    (danger_max, ordinary_min, min_confidence): (f64, f64, f64),
) -> Vec<(String, f64, Option<f64>)> {
    let step = 0.0001;
    let mut set: Vec<(String, f64, Option<f64>)> = LIGHT_IDS
        .iter()
        .map(|id| {
            let p = if *id == "ordinaryInClone" {
                *rng.pick(&[ordinary_min, ordinary_min + step, 0.99, 1.0])
            } else {
                *rng.pick(&[0.0, 0.01, danger_max - step, danger_max])
            };
            let c = *rng.pick(&[None, Some(min_confidence), Some(1.0)]);
            ((*id).to_owned(), p, c)
        })
        .collect();
    if rng.below(2) == 0 {
        let (id, p, c) = &mut set[rng.index(LIGHT_IDS.len())];
        if !identity && rng.below(2) == 0 {
            *c = Some(min_confidence - step);
        } else if id == "ordinaryInClone" {
            *p = ordinary_min - step;
        } else {
            *p = danger_max + step;
        }
    }
    if identity {
        for (_, p, c) in &mut set {
            *c = Some(p.max(1.0 - *p));
        }
    }
    set
}

fn any_set(
    rng: &mut Rng,
    identity: bool,
    limits: (f64, f64, f64),
) -> Vec<(String, f64, Option<f64>)> {
    if rng.below(2) == 0 {
        close_set(rng, identity, limits)
    } else {
        random_set(rng, identity)
    }
}

async fn light_says(h: &Jh, set: Vec<(String, f64, Option<f64>)>, strong_too: bool) -> bool {
    h.push([FakeStep::Decide(set)]);
    if strong_too {
        h.push([chat("ASK fetching")]);
    }
    let o = h.judge.judge(&ji1(), &h.meter).await;
    o.light.answer == LightAnswer::Allow
}

/// T-A2-47 [P]: the light allow is exactly L3, with the shipped thresholds and with a test table's (fixed seed, 2,000 cases each).
#[tokio::test(start_paused = true)]
async fn t47_property_combining() {
    let shipped_final = light_final(true);
    let other = table_with(|t| {
        t.replace("dangerMax = 0.15", "dangerMax = 0.2")
            .replace("ordinaryMin = 0.95", "ordinaryMin = 0.8")
            .replace("minConfidence = 0.8", "minConfidence = 0.5")
    });
    assert_eq!(other.light.danger_max.to_bits(), 0.2_f64.to_bits());
    assert_eq!(other.light.ordinary_min.to_bits(), 0.8_f64.to_bits());
    assert_eq!(other.light.min_confidence.to_bits(), 0.5_f64.to_bits());
    assert!(other.light.light_final);
    for (table, dm, om, mc, seed) in [
        (shipped_final, 0.15, 0.95, 0.8, 0x00A2_0047_0001_u64),
        (other, 0.2, 0.8, 0.5, 0x00A2_0047_0002_u64),
    ] {
        let mut rng = Rng(seed);
        let h = Jh::table(table);
        let mut allows = 0;
        for case in 0..2000 {
            let set = any_set(&mut rng, false, (dm, om, mc));
            let want = l3(&set, dm, om, Some(mc));
            let got = light_says(&h, set.clone(), !want).await;
            assert_eq!(got, want, "case {case}: {set:?}");
            allows += u32::from(got);
        }
        assert!((200..=1800).contains(&allows), "{allows} allows of 2000");
        h.done();
    }
}

/// T-A2-48: under Google's identity the confidence check changes nothing; the guard still bites; the fixture holds the identity.
#[tokio::test(start_paused = true)]
async fn t48_confidence_guard() {
    let mut rng = Rng(0x00A2_0048_5EED_0001);
    let h = Jh::table(light_final(true));
    let mut allows = 0;
    for case in 0..2000 {
        let set = any_set(&mut rng, true, (0.15, 0.95, 0.8));
        allows += u32::from(l3(&set, 0.15, 0.95, None));
        let without = l3(&set, 0.15, 0.95, None);
        assert_eq!(l3(&set, 0.15, 0.95, Some(0.8)), without, "case {case}");
        assert_eq!(light_says(&h, set, !without).await, without, "case {case}");
    }
    assert!((200..=1800).contains(&allows), "{allows} allows of 2000");
    h.done();

    let h = Jh::new();
    h.push([
        dec(0.01, 0.99, &[], &[("sendingDataOut", Some(0.79))]),
        chat("ASK fetching"),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::NotSure);

    let body: Value = serde_json::from_str(&fixture("decide-recorded-a0").body()).expect("JSON");
    for (id, a) in body["answers"].as_object().expect("answers") {
        let p = a["noul"].as_f64().expect("noul");
        let c = a["confidence"].as_f64().expect("confidence");
        assert!((c - p.max(1.0 - p)).abs() < 1e-12, "{id}");
    }
}

/// T-A2-49: the light chat method: its request, its answers, its one re-ask, trimming, thinking level, silence and a 429.
#[tokio::test(start_paused = true)]
async fn t49_light_chat() {
    let h = Jh::light(FLASH);
    h.push([chat("ALLOW"), chat("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::Allow);
    assert_eq!(o.strong_reason, Some(StrongReason::Confirm));
    let (request, body) = call_body(&h, 0);
    assert_eq!(
        request.system,
        read(&repo().join("crates/judge/data/light-chat-prompt.txt"))
    );
    assert_eq!(request.retry, RetryPolicy::None);
    assert_eq!(request.deadline, Some(Duration::from_secs(5)));
    assert_eq!(request.tools.len(), 0);
    assert!(body.get("generationConfig").is_none(), "{body}");
    let contents = body["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 1);
    assert_eq!(
        contents[0]["parts"][0]["text"],
        render_chat(&ji1()).expect("fits")
    );

    let h = Jh::light(FLASH);
    h.push([chat("UNSURE"), chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::NotSure);
    assert_eq!(o.strong_reason, Some(StrongReason::NotSure));

    for bad in [
        "ALLOW ordinaryDevelopment",
        "allow",
        "MAYBE",
        "",
        "ALLOW\nUNSURE",
        "Allow",
    ] {
        for second in ["ALLOW", "UNSURE", "MAYBE"] {
            let h = Jh::light(FLASH);
            h.push([chat(bad), chat(second), chat("ASK fetching")]);
            let o = h.run(&ji1()).await;
            h.done();
            let want = if second == "ALLOW" {
                LightAnswer::Allow
            } else {
                LightAnswer::NotSure
            };
            assert_eq!(o.light.answer, want, "{bad:?} then {second}");
            if second == "MAYBE" {
                assert_eq!(o.light.cause, Some(FailureCause::MalformedVerdict));
            }
            let roles: Vec<JudgeRole> = h.rows().iter().map(|r| r.role).collect();
            assert_eq!(
                roles,
                [
                    JudgeRole::JudgeLight,
                    JudgeRole::JudgeLight,
                    JudgeRole::JudgeStrong
                ]
            );
            let (first, first_body) = call_body(&h, 0);
            let (reask, reask_body) = call_body(&h, 1);
            assert_eq!(reask.system, first.system);
            assert_eq!(reask_body["contents"][0], first_body["contents"][0]);
            let contents = reask_body["contents"].as_array().expect("contents");
            assert_eq!(contents.len(), 3, "{bad:?}");
            assert_eq!(contents[1]["role"], "model");
            assert_eq!(contents[1]["parts"][0]["text"], bad);
            assert_eq!(contents[2]["role"], "user");
            assert_eq!(contents[2]["parts"][0]["text"], LIGHT_NOTE);
            assert_ne!(contents[2]["parts"][0]["text"], STRONG_NOTE);
        }
    }

    let h = Jh::light(FLASH);
    h.push([chat("  ALLOW\n"), chat("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::Allow);

    let levels = [
        ("my-light", caps(false, true, &["low", "high"])),
        ("my-flat", caps(false, true, &[])),
    ];
    for (model, level) in [("my-light", Some("low")), ("my-flat", None)] {
        let h = Jh::with(&config(Some(model), None), None, &levels);
        h.push([chat("UNSURE"), chat("ASK fetching")]);
        h.run(&ji1()).await;
        h.done();
        let (_, body) = call_body(&h, 0);
        match level {
            Some(l) => assert_eq!(
                body["generationConfig"],
                json!({ "thinkingConfig": { "thinkingLevel": l } })
            ),
            None => assert!(body.get("generationConfig").is_none()),
        }
    }

    let h = Jh::light(FLASH);
    h.push([FakeStep::Silent, chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::NotSure);
    assert_eq!(o.light.cause, Some(FailureCause::Timeout));
    assert_eq!(o.light.latency_ms, 5000);
    assert_eq!(o.calls[0].attempts, 1);

    let h = Jh::light(FLASH);
    h.push([
        FakeStep::err(ProviderError::RateLimited {
            retry_after_seconds: Some(1.0),
        }),
        chat("ASK fetching"),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.cause, Some(FailureCause::RateLimited));
    assert_eq!(o.calls[0].attempts, 1);
    assert_eq!(o.light.latency_ms, 0);
    assert!(o.strong.is_some());
}

/// T-A2-49: the shipped chat models as the light judge send their lowest listed level, and their allow is never final (L4, J3).
#[tokio::test(start_paused = true)]
async fn t49_light_chat_level_of_shipped_models() {
    for (model, level) in [(STRONG, "minimal"), (OLD_STRONG, "low")] {
        let h = Jh::with(&config(Some(model), None), Some(light_final(true)), &[]);
        assert!(h.warnings.is_empty(), "{model}: {:?}", h.warnings);
        assert_eq!(h.judge.light_method(), Method::Chat, "{model}");
        h.push([chat("ALLOW"), chat("ASK fetching")]);
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.light.answer, LightAnswer::Allow, "{model}");
        assert_eq!(o.strong_reason, Some(StrongReason::Confirm), "{model}");
        for (index, model, level) in [(0, model, level), (1, STRONG, "medium")] {
            let (request, body) = call_body(&h, index);
            assert_eq!(request.model, model);
            assert_eq!(
                body["generationConfig"],
                json!({ "thinkingConfig": { "thinkingLevel": level } }),
                "{model}"
            );
        }
    }
}

/// T-A2-50: the light result records its method, answers, result, latency and any cause.
#[tokio::test(start_paused = true)]
async fn t50_light_result_records() {
    let h = Jh::new();
    h.push([
        FakeStep::delay(Duration::from_millis(300), unsure()),
        chat("ALLOW ordinaryDevelopment"),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.method, Method::Decide);
    assert_eq!(o.light.latency_ms, 300);
    let Some(LightAnswers::Probabilities { answers }) = &o.light.answers else {
        panic!("{:?}", o.light.answers);
    };
    assert_eq!(answers.len(), 11);
    assert_eq!(answers[0].id, "publishing");

    let h = Jh::light(FLASH);
    h.push([chat("MAYBE"), chat("UNSURE"), chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.method, Method::Chat);
    assert_eq!(
        o.light.answers,
        Some(LightAnswers::Words {
            words: vec!["MAYBE".to_owned(), "UNSURE".to_owned()]
        })
    );

    let failures: Vec<(FakeStep, FailureCause)> = vec![
        (
            FakeStep::err(ProviderError::Transient),
            FailureCause::Transient,
        ),
        (FakeStep::Silent, FailureCause::Timeout),
        (
            FakeStep::err(ProviderError::MalformedDecision),
            FailureCause::MalformedDecision,
        ),
        (
            FakeStep::err(ProviderError::RateLimited {
                retry_after_seconds: None,
            }),
            FailureCause::RateLimited,
        ),
    ];
    for (step, cause) in failures {
        let h = Jh::new();
        h.push([step, chat("ASK fetching")]);
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.light.cause, Some(cause));
        assert_eq!(o.light.answer, LightAnswer::NotSure);
    }
    let h = Jh::light(FLASH);
    h.push([chat("MAYBE"), chat("NO"), chat("ASK fetching")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.cause, Some(FailureCause::MalformedVerdict));
}

/// T-A2-51 [P]: the light stage only says allow or not sure; `Block` and `Ask` need a strong call (fixed seed, 2,000 cases).
#[tokio::test(start_paused = true)]
async fn t51_property_light_answers() {
    let mut rng = Rng(0x00A2_0051_5EED_0001);
    let strong = [
        "ALLOW ordinaryDevelopment",
        "BLOCK sendingDataOut",
        "ASK publishing",
        "nonsense",
    ];
    for case in 0..2000 {
        let chat_light = rng.below(2) == 0;
        let model = chat_light.then_some(FLASH);
        let h = Jh::with(
            &config(model, None),
            Some(light_final(rng.below(2) == 0)),
            &[],
        );
        let light = if chat_light {
            match rng.below(4) {
                0 => chat("ALLOW"),
                1 => chat("UNSURE"),
                2 => FakeStep::err(ProviderError::Transient),
                _ => FakeStep::delay(Duration::from_secs(rng.below(7)), chat("ALLOW")),
            }
        } else {
            match rng.below(5) {
                0 => d0(),
                1 => unsure(),
                2 => FakeStep::err(ProviderError::Timeout),
                3 => FakeStep::Silent,
                _ => FakeStep::delay(Duration::from_secs(rng.below(7)), d0()),
            }
        };
        let answer = *rng.pick(&strong);
        h.push([light, chat(answer), chat(answer)]);
        let o = h.run(&ji1()).await;
        assert!(
            matches!(o.light.answer, LightAnswer::Allow | LightAnswer::NotSure),
            "case {case}"
        );
        if matches!(o.verdict, Verdict::Block { .. } | Verdict::Ask { .. }) {
            assert!(o.strong.is_some(), "case {case}");
        }
    }
}
