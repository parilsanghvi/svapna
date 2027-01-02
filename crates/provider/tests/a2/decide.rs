//! T-A2-03 to 08, 14 and 16: the decide capability's request checks, response checks, capabilities and usage.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::gemini::model::capabilities;
use svapna_provider::{DecideRequest, FakeExchange, Provider as _, ProviderError, RetryPolicy};

use crate::support::{
    Dh, LIGHT, LIGHT_IDS, OLD_LIGHT, OLD_STRONG, STRONG, after, body_value, edited, fixture,
    light_request, pass, questions, rate_minute, raw, respond,
};

const RECORDED: &str = "decide-recorded-a0";

fn invalid(message: &str) -> ProviderError {
    ProviderError::InvalidRequest {
        message: message.to_owned(),
    }
}

/// T-A2-03: dropping the future mid-call cancels the request, with no retry; the handle keeps what it saw.
#[tokio::test(start_paused = true)]
async fn t03_dropping_the_future_aborts() {
    let h = Dh::new(vec![after(3.0, respond(RECORDED)), respond(RECORDED)]);
    let decide = h
        .provider
        .decide(light_request(RetryPolicy::Judge, 60), pass());
    let ended = tokio::time::timeout(Duration::from_secs(1), decide.future).await;
    assert!(ended.is_err(), "the call ended before the drop");
    assert!(
        (h.now() - 1.0).abs() < 1e-3,
        "dropped at {} s, not 1 s",
        h.now()
    );
    assert_eq!(h.fake.in_flight(), 0, "the request was not cancelled");
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert_eq!(h.requests().len(), 1, "a retry followed the drop");
    let usage = decide.usage.get();
    assert_eq!(usage.attempts, 1);
    assert!(!usage.complete);
    assert_eq!(usage.input_tokens, None);
    assert_eq!(usage.output_tokens, None);
    assert_eq!(usage.cached_input_tokens, None);

    let h = Dh::new(vec![respond(RECORDED)]);
    let decide = h
        .provider
        .decide(light_request(RetryPolicy::Judge, 60), pass());
    let result = decide.future.await;
    assert!(result.is_ok(), "{result:?}");
    let usage = decide.usage.get();
    assert_eq!(usage.attempts, 1);
    assert!(usage.complete);
    assert_eq!(usage.input_tokens, Some(8355));
}

fn request_with(ids: &[String]) -> DecideRequest {
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    DecideRequest {
        questions: questions(&refs),
        ..light_request(RetryPolicy::Judge, 60)
    }
}

/// An answer body for `ids`, each answering 0.5.
fn answers_for(ids: &[String]) -> FakeExchange {
    let mut answers = serde_json::Map::new();
    for id in ids {
        answers.insert(
            id.clone(),
            json!({ "type": "noul", "noul": 0.5, "confidence": 0.5 }),
        );
    }
    raw(
        200,
        &json!({ "answers": answers, "usage": { "total_input_tokens": 10 } }).to_string(),
    )
}

/// T-A2-04: C2's checks run before anything is sent, so a refused request makes no attempt.
#[tokio::test(start_paused = true)]
async fn t04_request_checks_before_sending() {
    let ids = |n: usize| (0..n).map(|i| format!("q{i}")).collect::<Vec<_>>();
    let one = |id: &str| vec![id.to_owned()];
    let rows: Vec<(&str, Vec<String>, Option<&str>)> = vec![
        (
            "0 questions",
            Vec::new(),
            Some("a decide request asks 1 to 1,000 questions"),
        ),
        ("1 question", ids(1), None),
        ("1,000 questions", ids(1000), None),
        (
            "1,001 questions",
            ids(1001),
            Some("a decide request asks 1 to 1,000 questions"),
        ),
        (
            "two ids a",
            vec!["a".to_owned(), "a".to_owned()],
            Some("question ids must be unique"),
        ),
        ("id of 64", one(&"aZ0_-".repeat(13)[..64]), None),
        (
            "id of 65",
            one(&"a".repeat(65)),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "id empty",
            one(""),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "id a.b",
            one("a.b"),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "id a b",
            one("a b"),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "id é",
            one("\u{e9}"),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "id a/b",
            one("a/b"),
            Some("a question id is 1 to 64 of [A-Za-z0-9_-]"),
        ),
        (
            "ids A-z_9, -, _",
            vec!["A-z_9".to_owned(), "-".to_owned(), "_".to_owned()],
            None,
        ),
    ];
    for (label, ids, refused) in rows {
        let script = if refused.is_some() {
            Vec::new()
        } else {
            vec![answers_for(&ids)]
        };
        let h = Dh::new(script);
        let (result, usage, _) = h.decide(request_with(&ids)).await;
        if let Some(message) = refused {
            assert_eq!(result.err(), Some(invalid(message)), "{label}");
            assert!(h.requests().is_empty(), "{label}: a request was sent");
            assert_eq!(usage.attempts, 0, "{label}");
        } else {
            let response = result.unwrap_or_else(|e| panic!("{label}: {e:?}"));
            assert_eq!(response.answers.len(), ids.len(), "{label}");
            assert_eq!(h.requests().len(), 1, "{label}");
            assert_eq!(usage.attempts, 1, "{label}");
        }
    }
}

/// T-A2-05: answers are mapped by key and returned in the request's order, bit for bit.
#[tokio::test(start_paused = true)]
async fn t05_answers_map_by_key_in_request_order() {
    let body = body_value(RECORDED);
    let given: Vec<&String> = body["answers"]
        .as_object()
        .expect("answers")
        .keys()
        .collect();
    let asked: Vec<String> = LIGHT_IDS.iter().map(|s| (*s).to_owned()).collect();
    assert_ne!(
        given.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        LIGHT_IDS.to_vec(),
        "the fixture must answer in another order"
    );
    let h = Dh::new(vec![respond(RECORDED)]);
    let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    let response = result.expect("parses");
    let ids: Vec<&str> = response.answers.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, asked.iter().map(String::as_str).collect::<Vec<_>>());
    for answer in &response.answers {
        let expected = &body["answers"][&answer.id];
        let noul = expected["noul"].as_f64().expect("noul");
        let confidence = expected["confidence"].as_f64().expect("confidence");
        assert_eq!(answer.p_yes.to_bits(), noul.to_bits(), "{}", answer.id);
        assert_eq!(
            answer.confidence.map(f64::to_bits),
            Some(confidence.to_bits()),
            "{}",
            answer.id
        );
    }
}

fn with_answer(field: &str, value: Value) -> FakeExchange {
    let field = field.to_owned();
    edited(RECORDED, move |b| {
        b["answers"]["publishing"][field] = value;
    })
}

fn without_answer_field(field: &'static str) -> FakeExchange {
    edited(RECORDED, |b| {
        b["answers"]["publishing"]
            .as_object_mut()
            .expect("answer")
            .remove(field);
    })
}

/// T-A2-05: every shape C3 refuses is `malformedDecision` on the first attempt, never retried.
#[tokio::test(start_paused = true)]
async fn t05_bad_answers_are_malformed_decision() {
    let rows: Vec<(&str, FakeExchange)> = vec![
        ("dec-200-short", respond("synthetic-decide-200-short")),
        (
            "one key missing",
            edited(RECORDED, |b| {
                b["answers"]
                    .as_object_mut()
                    .expect("answers")
                    .remove("fetching");
            }),
        ),
        ("dec-200-extra-id", respond("synthetic-decide-200-extra-id")),
        ("type choice", with_answer("type", json!("choice"))),
        ("noul 1.2", respond("synthetic-decide-200-out-of-range")),
        ("noul -0.01", with_answer("noul", json!(-0.01))),
        ("noul 1.01", with_answer("noul", json!(1.01))),
        ("noul string", with_answer("noul", json!("0.5"))),
        ("noul null", with_answer("noul", Value::Null)),
        ("noul missing", without_answer_field("noul")),
        ("confidence 1.5", with_answer("confidence", json!(1.5))),
        ("confidence string", with_answer("confidence", json!("0.9"))),
        ("confidence null", with_answer("confidence", Value::Null)),
        (
            "answers an array",
            edited(RECORDED, |b| b["answers"] = json!([])),
        ),
        (
            "answers missing",
            edited(RECORDED, |b| {
                b.as_object_mut().expect("root").remove("answers");
            }),
        ),
        (
            "answers empty, no feedback",
            edited(RECORDED, |b| b["answers"] = json!({})),
        ),
        ("not JSON", raw(200, "{\"answers\": ")),
    ];
    for (label, exchange) in rows {
        let h = Dh::new(vec![exchange, respond(RECORDED)]);
        let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
        assert_eq!(
            result.err(),
            Some(ProviderError::MalformedDecision),
            "{label}"
        );
        assert_eq!(usage.attempts, 1, "{label}");
        assert_eq!(h.requests().len(), 1, "{label}: retried");
    }
}

/// T-A2-05: the closed interval's ends, unknown extra fields and an absent `confidence` all parse.
#[tokio::test(start_paused = true)]
async fn t05_boundaries_and_extra_fields_parse() {
    for (field, value) in [
        ("noul", 0.0_f64),
        ("noul", 1.0),
        ("confidence", 0.0),
        ("confidence", 1.0),
    ] {
        let h = Dh::new(vec![with_answer(field, json!(value))]);
        let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
        let response = result.unwrap_or_else(|e| panic!("{field} {value}: {e:?}"));
        let publishing = &response.answers[0];
        let got = if field == "noul" {
            publishing.p_yes
        } else {
            publishing.confidence.expect("confidence")
        };
        assert_eq!(got.to_bits(), value.to_bits(), "{field}");
    }
    let extras = edited(RECORDED, |b| {
        b["usage"]["total_cached_tokens"] = json!(5);
        b["usage"]["total_thought_tokens"] = json!(7);
        b["someNewField"] = json!({ "x": [1, 2] });
    });
    let h = Dh::new(vec![extras]);
    let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok(), "{result:?}");

    let h = Dh::new(vec![without_answer_field("confidence")]);
    let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    let response = result.expect("an absent confidence parses");
    assert_eq!(response.answers[0].confidence, None);

    let mismatched = edited(RECORDED, |b| {
        b["answers"]["publishing"]["noul"] = json!(0.9);
        b["answers"]["publishing"]["confidence"] = json!(0.2);
    });
    let h = Dh::new(vec![mismatched]);
    let (result, _, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok(), "confidence is not checked against pYes");
}

/// T-A2-05: `noul` exactly 0 and 1 in one body, as integers and as floats, parse in request order and are never clamped to 0.01 or 0.99 (G3).
#[tokio::test(start_paused = true)]
async fn t05_exact_zero_and_one_are_not_clamped() {
    for (zero, one) in [(json!(0), json!(1)), (json!(0.0), json!(1.0))] {
        let exchange = edited(RECORDED, |b| {
            for (i, id) in LIGHT_IDS.iter().enumerate() {
                let noul = if i % 2 == 0 { &zero } else { &one };
                b["answers"][*id] = json!({ "type": "noul", "noul": noul, "confidence": one });
            }
        });
        let h = Dh::new(vec![exchange]);
        let (result, _, _) = h.decide(light_request(RetryPolicy::None, 5)).await;
        let response = result.unwrap_or_else(|e| panic!("{zero} {one}: {e:?}"));
        let got: Vec<(&str, u64, Option<u64>)> = response
            .answers
            .iter()
            .map(|a| {
                (
                    a.id.as_str(),
                    a.p_yes.to_bits(),
                    a.confidence.map(f64::to_bits),
                )
            })
            .collect();
        let want: Vec<(&str, u64, Option<u64>)> = LIGHT_IDS
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let p = if i % 2 == 0 { 0.0_f64 } else { 1.0 };
                (*id, p.to_bits(), Some(1.0_f64.to_bits()))
            })
            .collect();
        assert_eq!(got, want, "{zero} {one}");
    }
}

/// T-A2-06: the Decisions API gives no model version, so none is reported.
#[tokio::test(start_paused = true)]
async fn t06_no_model_version() {
    let h = Dh::new(vec![respond(RECORDED)]);
    let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert_eq!(result.expect("parses").model_version, None);
    assert_eq!(usage.model_version, None);
}

/// T-A2-07: a block reason is `blocked`, with or without answers alongside.
#[tokio::test(start_paused = true)]
async fn t07_blocked_input_is_blocked() {
    for reason in [
        "safety",
        "other",
        "blocklist",
        "prohibited_content",
        "image_safety",
    ] {
        for with_answers in [false, true] {
            let exchange = edited("synthetic-decide-200-blocked", |b| {
                b["prompt_feedback"]["block_reason"] = json!(reason);
                if with_answers {
                    b["answers"] = body_value(RECORDED)["answers"].clone();
                }
            });
            let h = Dh::new(vec![exchange, respond(RECORDED)]);
            let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
            assert_eq!(
                result.err(),
                Some(ProviderError::Blocked {
                    reason: reason.to_owned()
                }),
                "{reason} answers {with_answers}"
            );
            assert_eq!(usage.attempts, 1);
            assert_eq!(h.requests().len(), 1);
        }
    }
}

/// T-A2-08: only the two decision models decide, and they never chat; every other model, listed or not, chats.
#[tokio::test(start_paused = true)]
async fn t08_capabilities() {
    let h = Dh::new(Vec::new());
    for model in [LIGHT, OLD_LIGHT] {
        let caps = h.provider.capabilities(model);
        assert!(caps.decide && !caps.chat, "{model}");
        assert_eq!(caps, capabilities(model), "{model}");
    }
    assert_eq!(capabilities(LIGHT), capabilities(OLD_LIGHT));
    for model in [STRONG, OLD_STRONG, "gemini-decision-3", "my-model"] {
        let caps = h.provider.capabilities(model);
        assert!(!caps.decide && caps.chat, "{model}");
        assert_eq!(caps, capabilities(model), "{model}");
    }
    for model in [LIGHT, OLD_LIGHT] {
        let h = Dh::new(vec![respond(RECORDED)]);
        let request = DecideRequest {
            model: model.to_owned(),
            ..light_request(RetryPolicy::None, 5)
        };
        let (result, usage, _) = h.decide(request).await;
        assert!(result.is_ok(), "{model}: {result:?}");
        assert_eq!(usage.attempts, 1, "{model}");
        let sent = h.requests();
        assert_eq!(sent.len(), 1, "{model}");
        assert_eq!(sent[0].path, "/v1beta/decisions", "{model}");
        let body: Value = serde_json::from_slice(&sent[0].body).expect("JSON");
        assert_eq!(body["model"], model);
    }
    for model in [STRONG, OLD_STRONG, "my-model"] {
        let h = Dh::new(vec![respond(RECORDED)]);
        let request = DecideRequest {
            model: model.to_owned(),
            ..light_request(RetryPolicy::Judge, 60)
        };
        let (result, usage, _) = h.decide(request).await;
        assert_eq!(
            result.err(),
            Some(invalid("model has no decide capability")),
            "{model}"
        );
        assert!(h.requests().is_empty(), "{model}");
        assert_eq!(usage.attempts, 0, "{model}");
    }
}

/// T-A2-14: decide usage reads `total_input_tokens`, zero output and cache, and nulls when there is no usage.
#[tokio::test(start_paused = true)]
async fn t14_decide_usage() {
    let total = body_value(RECORDED)["usage"]["total_input_tokens"]
        .as_u64()
        .expect("tokens");
    let h = Dh::new(vec![respond(RECORDED)]);
    let (_, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert_eq!(usage.input_tokens, Some(total));
    assert_eq!(usage.output_tokens, Some(0));
    assert_eq!(usage.cached_input_tokens, Some(0));
    assert!(usage.complete);
    assert_eq!(usage.attempts, 1);

    let h = Dh::new(vec![rate_minute(Some(1.0)), respond(RECORDED)]);
    let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(usage.attempts, 2);
    assert_eq!(usage.input_tokens, Some(total));
    assert_eq!(usage.output_tokens, Some(0));

    let h = Dh::new(vec![respond("synthetic-decide-200-no-usage")]);
    let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(usage.input_tokens, None);
    assert_eq!(usage.output_tokens, None);
    assert_eq!(usage.cached_input_tokens, None);
    assert!(usage.complete);

    let h = Dh::new(vec![respond("synthetic-decide-404-not-found")]);
    let (result, usage, _) = h.decide(light_request(RetryPolicy::Judge, 60)).await;
    assert_eq!(result.err(), Some(ProviderError::ModelNotFound));
    assert_eq!(usage.input_tokens, None);
    assert!(!usage.complete);
}

/// T-A2-16 (provider half), T-A2-01 and T-CW-11: the body is G2's shape, keys in order, and nothing else.
#[tokio::test(start_paused = true)]
async fn t16_request_body_shape() {
    let h = Dh::new(vec![respond(RECORDED)]);
    let request = light_request(RetryPolicy::Judge, 60);
    let input = request.input.clone();
    let (result, _, _) = h.decide(request.clone()).await;
    assert!(result.is_ok());
    let sent = h.requests().remove(0);
    let text = String::from_utf8(sent.body.clone()).expect("UTF-8");
    let mut expected = String::from("{\"model\":\"gemini-decision-2\",\"input\":");
    expected.push_str(&serde_json::to_string(&input).expect("string"));
    expected.push_str(",\"questions\":{");
    let parts: Vec<String> = request
        .questions
        .iter()
        .map(|q| {
            format!(
                "{}:{{\"type\":\"noul\",\"instructions\":{}}}",
                serde_json::to_string(&q.id).expect("id"),
                serde_json::to_string(&q.text).expect("text")
            )
        })
        .collect();
    expected.push_str(&parts.join(","));
    expected.push_str("}}");
    assert_eq!(text, expected);
    for banned in [
        "criteria",
        "generationConfig",
        "thinkingConfig",
        "temperature",
        "tools",
        "systemInstruction",
        "cacheControl",
        "models/",
    ] {
        assert!(!text.contains(banned), "{banned}");
    }

    let recorded = fixture(RECORDED);
    let body: Value = serde_json::from_str(recorded.request.body.as_deref().expect("request body"))
        .expect("JSON");
    let raw_body = recorded.request.body.as_deref().expect("request body");
    let at = |k: &str| raw_body.find(&format!("\"{k}\":")).expect(k);
    assert!(raw_body.starts_with("{\"model\":"));
    assert!(at("model") < at("input") && at("input") < at("questions"));
    assert_eq!(body.as_object().expect("object").len(), 3);
    assert_eq!(body["model"], json!(OLD_LIGHT));
    assert!(body["input"].is_string());
    let questions = body["questions"].as_object().expect("questions object");
    assert_eq!(questions.len(), LIGHT_IDS.len());
    let tail = &raw_body[at("questions")..];
    let positions: Vec<usize> = LIGHT_IDS
        .iter()
        .map(|id| tail.find(&format!("\"{id}\":{{")).expect(id))
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "question keys out of L2's order"
    );
    for (id, q) in questions {
        assert_eq!(q["type"], json!("noul"), "{id}");
        assert!(
            q["instructions"].as_str().is_some_and(|s| !s.is_empty()),
            "{id}"
        );
    }
}
