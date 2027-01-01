//! What a run does with how an answer ended (T-C1-13, 24), and with a model nobody answers (T-C1-02).

use std::sync::Arc;

use serde_json::json;
use svapna_agent::RunOutcome;
use svapna_agent::records::stored_only_fields;
use svapna_protocol::{Secret, StopReason};
use svapna_provider::fake_provider::{FakeChat, FakeStep};
use svapna_provider::{
    FakeTransport, FinishKind, GeminiOptions, GeminiParts, GeminiProvider, KeyEntry, KeyStore as _,
    MemoryKeyStore, Providers, RandomJitter, TokioClock,
};

use crate::fixture::unique;
use crate::rig::{CLAUDE, GEMINI, Rig, asked, calls, fake};

#[tokio::test]
async fn t13_an_answered_task_closes_by_the_kind() {
    let rig = Rig::new("c1t13");
    for (word, kind, is_closed) in [
        ("STOP", FinishKind::Answered, true),
        ("end_turn", FinishKind::Answered, true),
        ("MAX_TOKENS", FinishKind::Answered, true),
        ("STOP", FinishKind::Other, false),
        ("end_turn", FinishKind::Other, false),
        ("STOP", FinishKind::CutOff, false),
        ("end_turn", FinishKind::CutOff, false),
        ("STOP", FinishKind::ToolCalls, false),
    ] {
        let fake = fake();
        let chat = FakeChat {
            finish: word.to_owned(),
            ..FakeChat::text("It is 4.")
        };
        fake.push([FakeStep::ChatEnded(chat, kind)]);
        let ran = rig.run(CLAUDE, &fake).await;
        let want = if is_closed {
            RunOutcome::Finished
        } else {
            RunOutcome::Waiting
        };
        assert_eq!(ran.outcome, want, "{word} {kind:?}");
        let closes = rig.stored(&ran.chat, "taskFinished").len();
        assert_eq!(closes, usize::from(is_closed), "{word} {kind:?}");

        let ended = rig.stored(&ran.chat, "messageEnded");
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0]["finishReason"], word);
        assert_eq!(ended[0]["finishKind"], kind.as_str());
        let sent = ran
            .sent
            .iter()
            .find(|event| event["type"] == "messageEnded");
        let sent = sent.expect("the window sees the end").as_object();
        let sent = sent.expect("an event");
        assert_eq!(sent.get("finishReason"), Some(&json!(word)));
        assert!(!sent.contains_key("finishKind"), "NN2: {sent:?}");
    }
}

#[tokio::test]
async fn t13_calls_run_whatever_the_word() {
    let rig = Rig::new("c1t13b");
    let fake = fake();
    let call = FakeChat {
        finish: "tool_use".to_owned(),
        ..calls("read_file", &json!({ "path": "a.txt" }))
    };
    fake.push([
        FakeStep::ChatEnded(call, FinishKind::ToolCalls),
        FakeStep::chat("alpha"),
    ]);
    let ran = rig.run(CLAUDE, &fake).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let results = rig.stored(&ran.chat, "toolResult");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["outcome"], "ok", "{}", results[0]);
    let kinds: Vec<_> = rig.stored(&ran.chat, "messageEnded");
    assert_eq!(kinds[0]["finishKind"], "toolCalls");
    assert_eq!(kinds[1]["finishKind"], "answered");
    fake.assert_done();
}

#[test]
fn t24_the_kind_is_a_stored_field_only() {
    assert_eq!(stored_only_fields("messageEnded"), ["finishKind"]);
    assert_eq!(stored_only_fields("messageStarted"), ["model"]);
    for other in ["taskState", "error", "resumed"] {
        assert!(stored_only_fields(other).is_empty(), "{other}");
    }
}

/// Gemini's client alone, over a network that counts what it gets.
fn gemini_only() -> (Providers, FakeTransport) {
    let net = FakeTransport::new();
    let keys = MemoryKeyStore::new();
    let entry = KeyEntry::new("svapna-test", "claude1");
    let key = Secret::new(format!("test-key-{}", unique()));
    keys.set(&entry, &key).expect("a key");
    let gemini = GeminiProvider::new(GeminiParts {
        transport: Arc::new(net.clone()),
        keys: Arc::new(keys),
        entry,
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(RandomJitter),
        options: GeminiOptions::default(),
    });
    (Providers::new(gemini), net)
}

#[tokio::test]
async fn t02_a_claude_name_stops_the_run_and_sends_nothing() {
    let rig = Rig::new("c1t02");
    let (providers, net) = gemini_only();
    let ran = rig
        .ready(rig.chat(), CLAUDE, Arc::new(providers))
        .go()
        .await;
    assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::ModelNotFound));
    assert!(net.requests().is_empty(), "{:?}", net.requests());
    let error = &rig.stored(&ran.chat, "error")[0];
    assert_eq!(error["kind"], "modelNotFound");
    assert_eq!(
        error["message"],
        "Claude doesn't know the model claude-sonnet-5-6. Check models.wake in your config."
    );
    assert!(rig.rows(&ran.chat).is_empty(), "nothing was paid for");
}

#[tokio::test]
async fn t02_the_same_run_on_geminis_name_is_sent() {
    let rig = Rig::new("c1t02b");
    let fake = fake();
    fake.push([FakeStep::chat("Hello.")]);
    let ran = rig.run(GEMINI, &fake).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(asked(&fake)[0].model, GEMINI);
}
