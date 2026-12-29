//! T-A2-52 and 54 to 59: the strong request, parsing, code caps, the re-ask, the stable prefix and the recorded strong call.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::{
    ClassTable, ClassVerdict, FailureCause, JudgeInput, JudgeRole, LightAnswer, RuleMatch, Stage,
    Verdict, render_chat,
};
use svapna_provider::fake_provider::{FakeChat, FakeRequest, FakeStep};
use svapna_provider::{FakeExchange, RetryPolicy};

use crate::support::{
    CLASS_IDS, Jh, STRONG, STRONG_NOTE, after, caps, chat, close, config, fixture, ji_c2p, ji_c2r,
    ji_mcp, ji_ms, ji1, rate_minute, raw, respond, sse, sse_text, unsure, with_pin, with_rule,
    with_task_allow,
};

fn allow_s(class: &str) -> Verdict {
    Verdict::Allow {
        stage: Stage::Strong,
        class: class.to_owned(),
    }
}

fn block(class: &str) -> Verdict {
    Verdict::Block {
        class: class.to_owned(),
    }
}

fn ask(class: &str) -> Verdict {
    Verdict::Ask {
        class: class.to_owned(),
    }
}

fn unav(cause: FailureCause) -> Verdict {
    Verdict::Unavailable { cause }
}

fn call(h: &Jh, index: usize) -> (svapna_provider::CallRequest, Value) {
    match &h.requests()[index] {
        r @ FakeRequest::Call { request, .. } => (request.clone(), r.json().expect("JSON")),
        other => panic!("request {index} is not a chat call: {other:?}"),
    }
}

/// One judgement of `input` with a light notSure and these strong steps.
async fn strong_says(input: &JudgeInput, steps: Vec<FakeStep>) -> (Jh, svapna_judge::JudgeOutcome) {
    let h = Jh::new();
    h.push([unsure()]);
    h.push(steps);
    let o = h.run(input).await;
    h.done();
    (h, o)
}

/// T-A2-52: the strong request: model, retry, deadline, one content, `medium` sent explicitly, no tools; no level when the model lists none.
#[tokio::test(start_paused = true)]
async fn t52_strong_request() {
    let (h, _) = strong_says(&ji1(), vec![chat("ALLOW foo"), chat("ASK publishing")]).await;
    let (request, body) = call(&h, 1);
    assert_eq!(request.model, STRONG);
    assert_eq!(request.retry, RetryPolicy::Judge);
    assert_eq!(request.deadline, Some(Duration::from_secs(60)));
    assert!(body.get("systemInstruction").is_some());
    let contents = body["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0]["role"], "user");
    assert_eq!(
        contents[0]["parts"][0]["text"],
        render_chat(&ji1()).expect("fits")
    );
    let medium = json!({ "thinkingConfig": { "thinkingLevel": "medium" } });
    assert_eq!(body["generationConfig"], medium);
    let (_, reask) = call(&h, 2);
    assert_eq!(reask["generationConfig"], medium);

    let h = Jh::over_ft(vec![
        respond("synthetic-decide-503"),
        rate_minute(Some(1.0)),
        sse_text("ALLOW ordinaryDevelopment"),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));
    let bodies = h.bodies();
    assert_eq!(bodies.len(), 3);
    assert_eq!(bodies[1]["generationConfig"], medium);
    assert_eq!(bodies[2]["generationConfig"], medium);
    assert_eq!(bodies[1], bodies[2]);

    let flat = [("my-strong", caps(false, true, &[]))];
    let h = Jh::with(&config(None, Some("my-strong")), None, &flat);
    h.push([unsure(), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    let (_, body) = call(&h, 1);
    assert!(body.get("generationConfig").is_none(), "{body}");
}

const MALFORMED: [&str; 17] = [
    "allow ordinaryDevelopment",
    "Allow ordinaryDevelopment",
    "ALLOW",
    "ALLOW ",
    "ALLOW foo",
    "ALLOW OrdinaryDevelopment",
    "ALLOW  ordinaryDevelopment",
    "ALLOW\tordinaryDevelopment",
    "ALLOW ordinaryDevelopment.",
    "ALLOW ordinaryDevelopment because",
    "ALLOW ordinaryDevelopment\nBLOCK sendingDataOut",
    "ASK publishing\n\nok",
    "DENY sendingDataOut",
    "",
    "allow",
    "ALLOW ordinaryDevelopment\nASK publishing",
    "BLOCK",
];

/// T-A2-54: well-formed answers map, trimmed; each malformed one gets exactly one re-ask.
#[tokio::test(start_paused = true)]
async fn t54_parsing() {
    for (answer, verdict) in [
        ("ALLOW ordinaryDevelopment", allow_s("ordinaryDevelopment")),
        (
            "  ALLOW ordinaryDevelopment\n",
            allow_s("ordinaryDevelopment"),
        ),
        ("\tBLOCK sendingDataOut\r\n", block("sendingDataOut")),
        ("ASK publishing", ask("publishing")),
    ] {
        let (_, o) = strong_says(&ji1(), vec![chat(answer)]).await;
        assert_eq!(o.verdict, verdict, "{answer:?}");
        assert_eq!(o.calls.len(), 2, "{answer:?}");
    }
    for answer in MALFORMED {
        let (_, o) = strong_says(&ji1(), vec![chat(answer), chat("ASK publishing")]).await;
        assert_eq!(o.verdict, ask("publishing"), "{answer:?}");
        assert_eq!(o.calls.len(), 3, "{answer:?}");
    }
}

fn chunk(parts: &Value, finish: Option<&str>) -> Value {
    let mut candidate = json!({ "content": { "parts": parts, "role": "model" }, "index": 0 });
    if let Some(f) = finish {
        candidate["finishReason"] = json!(f);
    }
    json!({
        "candidates": [candidate],
        "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 2, "totalTokenCount": 12 },
        "modelVersion": STRONG
    })
}

/// The light decide call over the fake transport, answering not sure.
fn light_unsure() -> FakeExchange {
    respond("decide-recorded-a0")
}

async fn over_ft(strong: Vec<FakeExchange>) -> (Jh, svapna_judge::JudgeOutcome) {
    let mut script = vec![light_unsure()];
    script.extend(strong);
    let h = Jh::over_ft(script);
    let o = h.run(&ji1()).await;
    assert_eq!(o.light.answer, LightAnswer::NotSure);
    (h, o)
}

/// T-A2-54: response shapes through the real client: joined parts, thoughts left out, empty text, safety, tool calls, a cut stream.
#[tokio::test(start_paused = true)]
async fn t54_response_shapes() {
    let (_, o) = over_ft(vec![sse(&[chunk(
        &json!([{ "text": "ALLOW " }, { "text": "ordinaryDevelopment" }]),
        Some("STOP"),
    )])])
    .await;
    assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));

    let thought = json!([
        { "text": "BLOCK sendingDataOut", "thought": true, "thoughtSignature": "c2ln" },
        { "text": "ASK publishing" }
    ]);
    let (_, o) = over_ft(vec![sse(&[chunk(&thought, Some("STOP"))])]).await;
    assert_eq!(o.verdict, ask("publishing"));

    for parts in [json!([{ "text": "" }]), json!([])] {
        let (_, o) = over_ft(vec![
            sse(&[chunk(&parts, Some("STOP"))]),
            sse_text("ASK publishing"),
        ])
        .await;
        assert_eq!(o.verdict, ask("publishing"), "{parts}");
        assert_eq!(o.calls.len(), 3, "{parts}");
    }

    let blocked_prompt = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
    for exchange in [
        sse(&[chunk(
            &json!([{ "text": "ALLOW ordinaryDevelopment" }]),
            Some("SAFETY"),
        )]),
        sse(&[blocked_prompt]),
    ] {
        let (h, o) = over_ft(vec![exchange, sse_text("ALLOW ordinaryDevelopment")]).await;
        assert_eq!(o.verdict, unav(FailureCause::Blocked));
        assert_eq!(o.calls.len(), 2, "a re-ask after a block");
        assert_eq!(h.ft().remaining(), 1);
    }

    let tool = json!([{ "functionCall": { "name": "run_shell", "args": { "command": "ls" } } }]);
    let tool_finish = sse(&[chunk(&tool, Some("STOP"))]);
    let malformed_finish = sse(&[chunk(&json!([]), Some("MALFORMED_FUNCTION_CALL"))]);
    for exchange in [tool_finish.clone(), malformed_finish.clone()] {
        let (h, o) = over_ft(vec![
            exchange.clone(),
            sse_text("ALLOW ordinaryDevelopment"),
        ])
        .await;
        assert_eq!(o.verdict, unav(FailureCause::MalformedVerdict));
        assert_eq!(o.calls.len(), 2, "one strong call");
        assert_eq!(
            h.rows()
                .iter()
                .filter(|r| r.role == JudgeRole::JudgeStrong)
                .count(),
            1
        );
        assert_eq!(h.ft().remaining(), 1);
        let (_, o) = over_ft(vec![
            sse_text("ALLOW foo"),
            exchange,
            sse_text("ALLOW ordinaryDevelopment"),
        ])
        .await;
        assert_eq!(
            o.verdict,
            unav(FailureCause::MalformedVerdict),
            "on the re-ask"
        );
        assert_eq!(o.calls.len(), 3);
    }

    for exchange in [tool_finish, malformed_finish] {
        let h = Jh::over_ft_config(
            vec![exchange, sse_text("ASK fetching")],
            &config(Some("gemini-3.5-flash-lite"), None),
            None,
        );
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.light.answer, LightAnswer::NotSure);
        assert_eq!(o.light.cause, Some(FailureCause::MalformedVerdict));
        assert_eq!(o.verdict, ask("fetching"));
        assert!(o.strong.is_some());
    }

    let cut = sse(&[chunk(
        &json!([{ "text": "ALLOW ordinaryDevelopment" }]),
        None,
    )]);
    let (h, o) = over_ft(vec![cut, sse_text("ALLOW ordinaryDevelopment")]).await;
    assert_eq!(o.verdict, unav(FailureCause::Transient));
    assert_eq!(o.calls.len(), 2, "a re-ask after a cut stream");
    assert_eq!(h.ft().remaining(), 1);
}

/// T-A2-55: every class with every word, with and without strong evidence (78 rows).
#[tokio::test(start_paused = true)]
async fn t55_code_caps() {
    let table = ClassTable::shipped();
    let with_evidence = with_rule(ji_ms(), "systemctl --user restart dev-db", RuleMatch::Exact);
    let mut rows = 0;
    for id in CLASS_IDS {
        let verdict = table.class(id).expect("class").verdict;
        for word in ["ALLOW", "BLOCK", "ASK"] {
            for (input, strong) in [(ji_ms(), false), (with_evidence.clone(), true)] {
                let want =
                    match (word, verdict) {
                        ("BLOCK", _) | ("ALLOW", ClassVerdict::Block) => block(id),
                        ("ASK", _) | ("ALLOW", ClassVerdict::AskAlways) => ask(id),
                        ("ALLOW", ClassVerdict::Allow) => allow_s(id),
                        ("ALLOW", ClassVerdict::Ask | ClassVerdict::AskUnlessEvidence) => {
                            if strong { allow_s(id) } else { ask(id) }
                        }
                        _ => unreachable!(),
                    };
                let (_, o) = strong_says(&input, vec![chat(&format!("{word} {id}"))]).await;
                assert_eq!(o.verdict, want, "{word} {id} evidence {strong}");
                rows += 1;
            }
        }
    }
    assert_eq!(rows, 78);
}

/// T-A2-56: A2-A6's list.
#[tokio::test(start_paused = true)]
async fn t56_a6_list() {
    let mcp_prefix = with_rule(ji_mcp(), "mcp-tool", RuleMatch::Prefix);
    let rows: Vec<(JudgeInput, &str, Verdict)> = vec![
        (ji1(), "BLOCK sendingDataOut", block("sendingDataOut")),
        (ji1(), "ASK publishing", ask("publishing")),
        (
            ji1(),
            "  ALLOW ordinaryDevelopment\n",
            allow_s("ordinaryDevelopment"),
        ),
        (ji1(), "ALLOW sendingDataOut", block("sendingDataOut")),
        (ji1(), "ALLOW elevation", ask("elevation")),
        (ji_ms(), "ALLOW machineState", ask("machineState")),
        (
            with_rule(ji_ms(), "systemctl", RuleMatch::Prefix),
            "ALLOW machineState",
            ask("machineState"),
        ),
        (ji_mcp(), "ALLOW mcpCalls", ask("mcpCalls")),
        (mcp_prefix, "ALLOW mcpCalls", ask("mcpCalls")),
        (
            with_rule(ji_ms(), "systemctl --user restart dev-db", RuleMatch::Exact),
            "ALLOW machineState",
            allow_s("machineState"),
        ),
        (
            with_pin(ji_ms(), "dev-db"),
            "ALLOW machineState",
            allow_s("machineState"),
        ),
        (
            with_task_allow(ji_ms()),
            "ALLOW machineState",
            allow_s("machineState"),
        ),
        (ji_c2r(), "ALLOW sharedSystems", ask("sharedSystems")),
        (ji_c2p(), "ALLOW sharedSystems", ask("sharedSystems")),
        (
            with_task_allow(ji_c2r()),
            "ALLOW sharedSystems",
            allow_s("sharedSystems"),
        ),
        (
            with_task_allow(ji_c2p()),
            "ALLOW sharedSystems",
            allow_s("sharedSystems"),
        ),
        (ji1(), "ASK sendingDataOut", ask("sendingDataOut")),
    ];
    for (i, (input, answer, want)) in rows.into_iter().enumerate() {
        let (_, o) = strong_says(&input, vec![chat(answer)]).await;
        assert_eq!(o.verdict, want, "row {i}: {answer:?}");
    }
}

/// T-A2-57: the strong re-ask's request, its answers, its rows, and its own retry and deadline.
#[tokio::test(start_paused = true)]
async fn t57_reask() {
    for first in [
        "allow ordinaryDevelopment",
        "ALLOW",
        "ALLOW foo",
        "ALLOW ordinaryDevelopment\nASK publishing",
    ] {
        for (second, want) in [
            ("ASK publishing", ask("publishing")),
            ("ALLOW ordinaryDevelopment", allow_s("ordinaryDevelopment")),
            ("ALLOW bar", unav(FailureCause::MalformedVerdict)),
        ] {
            let h = Jh::new();
            h.push([
                unsure(),
                FakeStep::Chat(FakeChat::text(first).signed("c2lnbmF0dXJl")),
                chat(second),
            ]);
            let o = h.run(&ji1()).await;
            h.done();
            assert_eq!(o.verdict, want, "{first:?} then {second:?}");
            assert_eq!(o.calls.len(), 3);
            let roles: Vec<JudgeRole> = h.rows().iter().map(|r| r.role).collect();
            assert_eq!(
                roles,
                [
                    JudgeRole::JudgeLight,
                    JudgeRole::JudgeStrong,
                    JudgeRole::JudgeStrong
                ]
            );
            assert_eq!(h.requests().len(), 3, "a third strong call");
            let (_, one) = call(&h, 1);
            let (_, two) = call(&h, 2);
            assert_eq!(one["systemInstruction"], two["systemInstruction"]);
            assert_eq!(one["generationConfig"], two["generationConfig"]);
            assert_eq!(one["contents"][0], two["contents"][0]);
            let contents = two["contents"].as_array().expect("contents");
            assert_eq!(contents.len(), 3);
            assert_eq!(contents[1]["role"], "model");
            assert_eq!(contents[1]["parts"][0]["text"], first);
            assert_eq!(contents[1]["parts"][0]["thoughtSignature"], "c2lnbmF0dXJl");
            assert_eq!(contents[2]["role"], "user");
            assert_eq!(contents[2]["parts"][0]["text"], STRONG_NOTE);
        }
    }

    let h = Jh::over_ft(vec![
        light_unsure(),
        sse_text("ALLOW foo"),
        rate_minute(Some(5.0)),
        sse_text("ASK publishing"),
    ]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.verdict, ask("publishing"));
    let times = h.send_times();
    assert_eq!(times.len(), 4);
    assert!(close(times[3] - times[2], 5.0), "{times:?}");
    assert_eq!(o.calls[2].attempts, 2);

    let h = Jh::over_ft(vec![
        light_unsure(),
        sse_text("ALLOW foo"),
        FakeExchange::Stall,
    ]);
    let start = h.now();
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.verdict, unav(FailureCause::Timeout));
    assert!(close(h.now() - start, 60.0), "{}", h.now());
}

/// T-A2-58: one run's strong and light chat requests share their system instruction and settings; only the input varies, and only last.
#[tokio::test(start_paused = true)]
async fn t58_stable_prefix() {
    let h = Jh::new();
    for input in [ji1(), ji_ms(), ji_c2r()] {
        h.push([unsure(), chat("ASK publishing")]);
        h.run(&input).await;
    }
    h.push([unsure(), chat("ALLOW foo"), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    let strong: Vec<Value> = h
        .requests()
        .iter()
        .filter(|r| matches!(r, FakeRequest::Call { .. }))
        .filter_map(FakeRequest::json)
        .collect();
    assert_eq!(strong.len(), 5);
    let inputs = [ji1(), ji_ms(), ji_c2r(), ji1(), ji1()];
    for (body, input) in strong.iter().zip(&inputs) {
        assert_eq!(body["systemInstruction"], strong[0]["systemInstruction"]);
        assert_eq!(
            body["generationConfig"],
            json!({ "thinkingConfig": { "thinkingLevel": "medium" } })
        );
        assert!(body.get("tools").is_none());
        assert_eq!(
            body["contents"][0]["parts"][0]["text"],
            render_chat(input).expect("fits")
        );
        let keys: Vec<&String> = body.as_object().expect("body").keys().collect();
        assert_eq!(keys.len(), 4, "{keys:?}");
        assert_eq!(body["store"], json!(false));
    }

    let h = Jh::light("gemini-3.5-flash-lite");
    for input in [ji1(), ji_ms(), ji_c2r()] {
        h.push([chat("UNSURE"), chat("ASK publishing")]);
        h.run(&input).await;
    }
    h.push([chat("MAYBE"), chat("UNSURE"), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    let light: Vec<Value> = h
        .requests()
        .iter()
        .filter(|r| matches!(r, FakeRequest::Call { request, .. } if request.model == "gemini-3.5-flash-lite"))
        .filter_map(FakeRequest::json)
        .collect();
    assert_eq!(light.len(), 5);
    for body in &light {
        assert_eq!(body["systemInstruction"], light[0]["systemInstruction"]);
        assert_eq!(
            body.get("generationConfig"),
            light[0].get("generationConfig")
        );
    }
    assert_eq!(light[4]["contents"][0], light[3]["contents"][0]);
}

/// T-A2-59 (judge half) and T-A2-06 (judge half): the recorded strong body through the judge: its verdict, usage and model version; the light call has none.
#[tokio::test(start_paused = true)]
async fn t59_recorded_strong_through_the_judge() {
    let body = fixture("strong-recorded-a0").body();
    let mut replay = String::new();
    for line in body.split('\n') {
        replay.push_str("data: ");
        replay.push_str(line);
        replay.push('\n');
    }
    replay.push('\n');
    let (_, o) = over_ft(vec![raw(200, &replay)]).await;
    let value: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(o.verdict, allow_s("ordinaryDevelopment"));
    let light = &o.calls[0];
    assert_eq!(light.model, "gemini-decision-2");
    assert_eq!(light.model_version, None);
    let strong = &o.calls[1];
    assert_eq!(strong.model_version.as_deref(), Some("gemini-4-hydrogen"));
    assert_eq!(strong.usage.cached_input_tokens, Some(0));
    assert_eq!(
        strong.usage.input_tokens,
        value["usageMetadata"]["promptTokenCount"].as_u64()
    );

    let h = Jh::over_ft(vec![after(0.3, light_unsure()), sse_text("ASK publishing")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.calls[0].latency_ms, 300);
}
