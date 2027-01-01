//! What a dream asks of a provider that isn't Gemini: only what it sells, always counted, and paid under its own name (T-C1-02, 04, 17, 18, 22, 28).

use std::sync::Arc;

use serde_json::json;
use svapna_dream::{Asked, Caller, Models, Over, Run, Stop};
use svapna_provider::fake_provider::{FakeChat, FakeProvider, FakeRequest, FakeStep};
use svapna_provider::{
    AttemptFailure, CallRequest, GeminiOptions, GeminiParts, GeminiProvider, ModelCapabilities,
    Part, Provider, ProviderError, Providers, Tier, TokioClock,
};

use crate::rig::{DREAM, N22, Q, Rig, SKEPTIC, ask, call, entry, good};
use crate::tf::A;

pub const CLAUDE: &str = "claude-sonnet-5-6";

pub fn models(dream: &str, skeptic: &str) -> Models {
    Models {
        dream: dream.to_owned(),
        skeptic: skeptic.to_owned(),
    }
}

pub fn caller<'a>(
    rig: &Rig,
    run: &'a Run,
    provider: Arc<dyn Provider>,
    models: Models,
) -> Caller<'a> {
    let mut parts = rig.parts();
    parts.provider = provider;
    Caller::new(parts, run, models, rig.cap)
}

/// A provider that sells no half-price tier and answers with at most 1,000 tokens.
fn small() -> FakeProvider {
    let fake = FakeProvider::new(Arc::new(TokioClock::new()));
    let able = ModelCapabilities {
        flex: false,
        max_output_tokens: Some(1_000),
        ..fake.capabilities(CLAUDE)
    };
    fake.set_capabilities(CLAUDE, able);
    fake
}

fn sent(fake: &FakeProvider) -> Vec<(CallRequest, String)> {
    let calls = fake.requests().into_iter().map(|request| match request {
        FakeRequest::Call { request, body } => (request, String::from_utf8(body).expect("UTF-8")),
        FakeRequest::Decide { .. } => panic!("a dream never asks for a decision"),
    });
    calls.collect()
}

fn text_bytes(request: &CallRequest) -> u64 {
    let parts = request.messages.iter().flat_map(|message| &message.parts);
    let bytes = parts.map(|part| match part {
        Part::Text { text, .. } => text.len(),
        _ => 0,
    });
    u64::try_from(bytes.sum::<usize>()).expect("small")
}

#[tokio::test(start_paused = true)]
async fn t04_what_a_provider_does_not_sell_is_not_asked_of_it() {
    let rig = Rig::new("c1t04");
    let run = rig.begin();
    let fake = small();
    fake.count_with(|_| Ok(2_000));
    let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, CLAUDE));
    for (key, limit, want) in [
        ("r1", 16_000, 1_000),
        ("r2", 1_001, 1_000),
        ("r3", 900, 900),
    ] {
        fake.push([FakeStep::chat("fine")]);
        let asked = ask(&mut caller, &Q::read(key, 100, limit)).await;
        assert!(good(&asked), "{key}: {asked:?}");
        let (request, body) = sent(&fake).pop().expect("a request");
        assert_eq!(request.options.tier, Tier::Standard, "{key}");
        assert_eq!(request.options.max_output_tokens, Some(want), "{key}");
        assert_eq!(request.options.first_byte, None, "{key}");
        assert!(!body.contains("serviceTier"), "{key}: {body}");
        let (_, line) = &rig.lines(&run)[2 * (fake.requests().len() - 1)];
        assert_eq!(
            line["reserved"],
            json!(2_000 + u64::from(want)),
            "{key}: what it can't answer isn't set aside"
        );
    }
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t04_a_refusal_is_not_tried_at_another_tier() {
    let rig = Rig::new("c1t04b");
    let run = rig.begin();
    let fake = small();
    let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, CLAUDE));
    let refused = AttemptFailure {
        attempt: 1,
        http_status: Some(400),
        error_kind: None,
        provider_status: Some("invalid_request_error".to_owned()),
        provider_message: Some("no".to_owned()),
        retry_after_ms: None,
    };
    let error = ProviderError::InvalidRequest {
        message: "no".to_owned(),
    };
    fake.push([FakeStep::Failed(error, vec![refused])]);
    let asked = ask(&mut caller, &call("r1").0).await;
    assert_eq!(asked, Asked::Failed);
    assert_eq!(fake.requests().len(), 1);
    fake.assert_done();
}

#[tokio::test(start_paused = true)]
async fn t04_gemini_still_gets_the_half_price_tier() {
    let rig = Rig::new("c1t04c");
    let run = rig.begin();
    let provider = rig.parts().provider;
    for model in [DREAM, SKEPTIC, "gemini-9-unlisted"] {
        let able = provider.capabilities(model);
        assert!(able.flex && able.max_output_tokens.is_none(), "{model}");
    }
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1", "s1"]).await;
    assert_eq!(rig.tf.asked(), ["r1 flex", "s1 flex"]);
    assert_eq!(rig.tf.requests()[0].limit, 16_000);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t17_the_reserve_follows_the_providers_own_number() {
    let q = Q::read("r1", 100, 1_000);
    let bytes = u64::try_from(q.text.len()).expect("small");
    // Reading may use two thirds of a night (D6 B6).
    for (room, is_sent) in [(bytes + 1_000, true), (bytes + 999, false)] {
        let mut rig = Rig::new("c1t17");
        rig.cap = (room * 3).div_ceil(2);
        assert_eq!(rig.cap * 2 / 3, room);
        let run = rig.begin();
        let fake = small();
        fake.count_with(|request| Ok(text_bytes(request)));
        fake.push(is_sent.then(|| FakeStep::chat("fine")));
        let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, CLAUDE));
        let asked = ask(&mut caller, &q).await;
        if is_sent {
            assert!(good(&asked), "{asked:?}");
        } else {
            assert_eq!(asked, Asked::Stop(Stop::Share));
        }
        assert_eq!(fake.requests().len(), usize::from(is_sent));
        fake.assert_done();
    }
}

#[tokio::test(start_paused = true)]
async fn t28_a_dreams_question_is_always_counted() {
    let rig = Rig::new("c1t28");
    let run = rig.begin();
    let fake = small();
    fake.estimate_with(|_| 1);
    let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, CLAUDE));
    for (n, key) in ["r1", "g1", "a1", "s1"].into_iter().enumerate() {
        fake.push([FakeStep::chat("fine")]);
        assert!(good(&ask(&mut caller, &call(key).0).await), "{key}");
        assert_eq!(fake.counted().len(), n + 1, "{key}");
        let (request, _) = sent(&fake).pop().expect("a request");
        let counted = fake.counted().pop().expect("a count");
        assert_eq!(counted.messages, request.messages, "{key}");
    }
    assert_eq!(fake.requests().len(), 4);
}

/// Gemini's client alone, over the rig's transport: a Claude name has no client.
fn gemini_only(rig: &Rig) -> Arc<dyn Provider> {
    let gemini = GeminiProvider::new(GeminiParts {
        transport: Arc::new(rig.tf.clone()),
        keys: Arc::new(rig.keys.clone()),
        entry: entry(),
        clock: Arc::new(TokioClock::new()),
        jitter: rig.parts().jitter,
        options: GeminiOptions::default(),
    });
    Arc::new(Providers::new(gemini))
}

#[tokio::test(start_paused = true)]
async fn t02_a_claude_name_ends_the_dreams_questions_and_sends_nothing() {
    let rig = Rig::new("c1t02");
    let run = rig.begin();
    let mut caller = caller(&rig, &run, gemini_only(&rig), models(CLAUDE, CLAUDE));
    for key in ["r1", "a1", "s1"] {
        let asked = ask(&mut caller, &call(key).0).await;
        assert_eq!(asked, Asked::Stop(Stop::Over(Over::Model)), "{key}");
    }
    assert!(rig.tf.all().is_empty(), "{:?}", rig.tf.all());
    assert_eq!(rig.meter(), [] as [serde_json::Value; 0]);
    assert_eq!(rig.spent(N22), 0);
}

/// D6 C8: the skeptic's question goes to the dream model when its own has no answer.
#[tokio::test(start_paused = true)]
async fn t02_a_claude_name_for_the_arguing_side_reaches_no_gemini_request() {
    let rig = Rig::new("c1t02b");
    let run = rig.begin();
    let mut caller = caller(&rig, &run, gemini_only(&rig), models(DREAM, CLAUDE));
    rig.tf.answer([A::Ok(4_500, 3_500)]);
    assert!(good(&ask(&mut caller, &call("s1").0).await));
    assert!(rig.standing.skeptic_replaced(run.id()));
    for seen in rig.tf.all() {
        assert_eq!(seen.model, DREAM);
        assert!(!String::from_utf8_lossy(&seen.body).contains(CLAUDE));
    }
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t18_t22_a_dreams_row_names_its_models_provider() {
    let rig = Rig::new("c1t22");
    let run = rig.begin();
    let fake = FakeProvider::new(Arc::new(TokioClock::new()));
    let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, SKEPTIC));
    let mut chat = FakeChat::text("fine");
    chat.usage.input_tokens = Some(7_100);
    chat.usage.cached_input_tokens = Some(5_000);
    chat.usage.cache_write_tokens = Some(2_000);
    fake.push([FakeStep::Chat(chat), FakeStep::chat("fine")]);
    for key in ["r1", "s1"] {
        assert!(good(&ask(&mut caller, &call(key).0).await), "{key}");
    }
    let rows = rig.meter();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(
        (&rows[0]["provider"], &rows[0]["model"]),
        (&json!("claude"), &json!(CLAUDE))
    );
    assert_eq!(rows[0]["inputTokens"], 7_100);
    assert_eq!(rows[0]["cachedInputTokens"], 5_000);
    assert_eq!(rows[0]["cacheWriteTokens"], 2_000);
    assert_eq!(
        (&rows[1]["provider"], &rows[1]["model"]),
        (&json!("gemini"), &json!(SKEPTIC))
    );
    assert!(rows[1].get("cacheWriteTokens").is_none(), "{}", rows[1]);
}
