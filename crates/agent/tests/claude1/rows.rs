//! What a run writes about its calls: the log, the meter and the diagnostics (T-C1-18, 21, 22).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_agent::auto::StoreMeter;
use svapna_judge::{JudgeRole, Meter as _, MeterRow};
use svapna_protocol::StopReason;
use svapna_provider::fake_provider::{FakeChat, FakeStep};
use svapna_provider::{AttemptErrorKind, AttemptFailure, ProviderError, provider_of};

use crate::rig::{CLAUDE, GEMINI, Rig, asked, calls, fake};

#[tokio::test]
async fn t18_tokens_written_to_the_cache() {
    let rig = Rig::new("c1t18");
    for (model, written) in [(CLAUDE, Some(2_000)), (CLAUDE, None), (GEMINI, None)] {
        let fake = fake();
        let mut chat = FakeChat::text("Hello.");
        chat.usage.input_tokens = Some(7_100);
        chat.usage.cached_input_tokens = Some(5_000);
        chat.usage.cache_write_tokens = written;
        fake.push([FakeStep::Chat(chat)]);
        let ran = rig.run(model, &fake).await;
        let (call, row) = (&rig.calls(&ran.chat)[0]["usage"], &rig.rows(&ran.chat)[0]);
        for record in [call, row] {
            assert_eq!(record["inputTokens"], 7_100);
            assert_eq!(record["cachedInputTokens"], 5_000);
            let field = record.get("cacheWriteTokens");
            assert_eq!(field, written.map(|n| json!(n)).as_ref(), "{model}");
        }
    }
}

#[tokio::test]
async fn t22_every_row_of_a_run_names_its_models_provider() {
    let rig = Rig::new("c1t22");
    for (model, provider) in [(CLAUDE, "claude"), (GEMINI, "gemini")] {
        let fake = fake();
        let wrong = calls("read_file", &json!({ "nonsense": 1 }));
        fake.push([FakeStep::Chat(wrong), FakeStep::chat("Hello.")]);
        let ran = rig.run(model, &fake).await;
        assert_eq!(ran.outcome, RunOutcome::Finished);
        assert_eq!(rig.stored(&ran.chat, "layer1Reask").len(), 1);
        let rows = rig.rows(&ran.chat);
        assert_eq!(rows.len(), 2, "the call and its re-ask");
        for row in &rows {
            assert_eq!(
                (&row["provider"], &row["model"]),
                (&json!(provider), &json!(model))
            );
            assert_eq!(row["owner"], json!(ran.task));
        }
    }
}

#[tokio::test]
async fn t18_t22_a_stopped_answer_has_a_row_with_nothing_known() {
    let rig = Rig::new("c1t22b");
    let fake = fake();
    fake.push([FakeStep::Silent]);
    let ready = rig.ready(rig.chat(), CLAUDE, Arc::new(fake.clone()));
    let cancel = Arc::clone(&ready.cancel);
    let stop = async {
        while asked(&fake).is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        cancel.cancel();
    };
    let (ran, ()) = tokio::join!(ready.go(), stop);
    assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::UserStopped));
    let rows = rig.rows(&ran.chat);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["provider"], "claude");
    assert_eq!(rows[0]["tokensComplete"], false);
    for field in ["inputTokens", "outputTokens", "cachedInputTokens"] {
        assert_eq!(rows[0][field], Value::Null, "{field} is unknown, never 0");
    }
    assert!(rows[0].get("cacheWriteTokens").is_none());
}

/// The rows of Auto's judges and of the end check reach the store through this.
#[test]
fn t22_a_judges_row_names_its_models_provider() {
    let rig = Rig::new("c1t22c");
    let chat = rig.chat();
    let meter = StoreMeter {
        store: Arc::clone(&rig.store),
    };
    let roles = [JudgeRole::JudgeLight, JudgeRole::JudgeStrong];
    for (role, model) in roles.into_iter().zip([CLAUDE, GEMINI]) {
        let (place, _) = rig.store.take_place(provider_of(model).into()).unwrap();
        let row = MeterRow {
            role,
            model: model.to_owned(),
            attempts: 1,
            input_tokens: Some(9),
            output_tokens: Some(1),
            cached_input_tokens: None,
            cache_write_tokens: (model == CLAUDE).then_some(4),
            tokens_complete: true,
            owner: "task-1".to_owned(),
            chat_id: Some(chat.as_str().to_owned()),
        };
        meter.record(row, place);
    }
    let rows = rig.rows(&chat);
    assert_eq!(
        (&rows[0]["provider"], &rows[1]["provider"]),
        (&json!("claude"), &json!("gemini"))
    );
    assert_eq!(rows[0]["cacheWriteTokens"], 4);
    assert!(rows[1].get("cacheWriteTokens").is_none(), "{}", rows[1]);
}

#[tokio::test]
async fn t21_the_diagnostics_name_the_provider() {
    let rig = Rig::new("c1t21");
    for (model, provider) in [(CLAUDE, "claude"), (GEMINI, "gemini")] {
        let http = |attempt, status, word: &str, message: &str| AttemptFailure {
            attempt,
            http_status: Some(status),
            error_kind: None,
            provider_status: Some(word.to_owned()),
            provider_message: Some(message.to_owned()),
            retry_after_ms: None,
        };
        let lost = AttemptFailure {
            attempt: 2,
            http_status: None,
            error_kind: Some(AttemptErrorKind::Connect),
            provider_status: None,
            provider_message: None,
            retry_after_ms: None,
        };
        let failures = vec![
            http(1, 503, "UNAVAILABLE", "come back later"),
            lost,
            http(3, 400, "INVALID_ARGUMENT", "bad field"),
        ];
        let error = ProviderError::InvalidRequest {
            message: "bad field".to_owned(),
        };
        let fake = fake();
        fake.push([FakeStep::Failed(error, failures)]);
        let ran = rig.run(model, &fake).await;
        let lines = Rig::lines(&ran.chat);
        let failed = lines.iter().filter(|line| line.contains("attempt failed"));
        let failed: Vec<&String> = failed.collect();
        assert_eq!(failed.len(), 3, "{lines:?}");
        for line in &failed {
            assert!(
                line.contains(&format!(" provider=\"{provider}\"")),
                "{line}"
            );
            assert!(!line.contains("gemini_status") && !line.contains("gemini_message"));
        }
        for (line, word, message) in [
            (failed[0], "UNAVAILABLE", "come back later"),
            (failed[2], "INVALID_ARGUMENT", "bad field"),
        ] {
            assert!(
                line.contains(&format!("provider_status=\"{word}\"")),
                "{line}"
            );
            assert!(
                line.contains(&format!("provider_message=\"{message}\"")),
                "{line}"
            );
        }
        assert!(!failed[1].contains("provider_status="), "{}", failed[1]);
        let logged = &rig.calls(&ran.chat)[0]["failures"];
        assert_eq!(logged[0]["providerStatus"], "UNAVAILABLE");
        assert_eq!(logged[2]["providerMessage"], "bad field");
        assert!(logged[0].get("geminiStatus").is_none(), "{logged}");
    }
}
