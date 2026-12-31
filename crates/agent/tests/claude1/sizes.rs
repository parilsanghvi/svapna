//! What is shortened, what is too long and what is counted, for more than one provider (T-C1-16, 17, 28).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_agent::context::ANSWER_RESERVE_TOKENS;
use svapna_protocol::StopReason;
use svapna_provider::fake_provider::{FakeProvider, FakeStep};
use svapna_provider::sizes::history_tokens;
use svapna_provider::{AuthCause, ModelCapabilities, Provider as _, ProviderError};

use crate::past::{Chat, PFX, call_args, contents, json_len, response};
use crate::rig::{CLAUDE, GEMINI, Ran, Rig, asked, calls, fake};

/// Text of exactly this many bytes, in letters of 3 bytes as far as they go when `is_hindi`.
fn text(bytes: usize, is_hindi: bool) -> String {
    if is_hindi {
        format!("{}{}", "\u{928}".repeat(bytes / 3), "x".repeat(bytes % 3))
    } else {
        "x".repeat(bytes)
    }
}

/// What a result with this output takes in a request, its call being Gemini's `gid`.
fn result_text(gid: &str, bytes: usize, is_hindi: bool) -> String {
    let frame = json!({ "id": gid, "name": "read_file", "response": { "output": "" } });
    text(bytes - json_len(&frame), is_hindi)
}

/// Three closed tasks whose long values are 500 and 501 estimated tokens each; and by Gemini id, which of a call's values is long and whether it is over.
fn three_tasks(is_hindi: bool) -> (Chat, BTreeMap<String, (&'static str, bool)>) {
    let mut chat = Chat::default();
    let mut expected = BTreeMap::new();
    for (task, tool, field) in [
        ("t1", "write_file", "content"),
        ("t2", "run_shell", "command"),
        ("t3", "read_file", "output"),
    ] {
        chat.user(task, "go");
        for (bytes, is_over) in [(1_500, false), (1_501, true)] {
            let args = match field {
                "content" => json!({ "path": "a.txt", "content": text(bytes, is_hindi) }),
                "command" => json!({ "command": text(bytes, is_hindi) }),
                _ => json!({ "path": "a.txt" }),
            };
            let id = chat.turn(None, &[(tool, args)]).remove(0);
            let gid = id.replace("call_", "G");
            let output = if field == "output" {
                result_text(&gid, bytes, is_hindi)
            } else {
                "ok".to_owned()
            };
            chat.ok(&id, tool, &output, "did it");
            expected.insert(gid, (field, is_over));
        }
        chat.finish(task, "\"a.txt\"");
    }
    (chat, expected)
}

#[tokio::test]
async fn t16_a_switch_never_changes_what_is_shortened() {
    let rig = Rig::new("c1t16");
    for is_hindi in [false, true] {
        let (past, expected) = three_tasks(is_hindi);
        let mut histories = Vec::new();
        for (model, estimate) in [(GEMINI, None), (CLAUDE, None), (CLAUDE, Some(2))] {
            let chat = rig.chat();
            for record in &past.records {
                let mut body = record.as_object().cloned().expect("a record");
                body.remove("seq");
                body.remove("v");
                rig.store.append_message(&chat, &body).expect("stored");
            }
            let fake = fake();
            if let Some(times) = estimate {
                fake.estimate_with(move |request| history_tokens(request) * times);
            }
            fake.push([FakeStep::chat("Hello.")]);
            let ready = rig.ready(chat, model, std::sync::Arc::new(fake.clone()));
            assert_eq!(ready.go().await.outcome, RunOutcome::Finished);
            histories.push(asked(&fake).remove(0).messages);
        }
        assert_eq!(histories[0], histories[1], "Claude reads what Gemini reads");
        assert_eq!(
            histories[0], histories[2],
            "an own estimate changes nothing"
        );
        let sent = contents(histories.remove(0));
        for (gid, (field, is_over)) in &expected {
            let value = match *field {
                "output" => response(&sent, gid)["response"]["output"].clone(),
                field => call_args(&sent, gid)[field].clone(),
            };
            let value = value.as_str().expect("text").to_owned();
            assert_eq!(value.starts_with(PFX), *is_over, "{gid} {field} {is_hindi}");
        }
    }
}

const TOO_LONG: RunOutcome = RunOutcome::Stopped(StopReason::ContextLimit);

/// P1.4 C5's budget is bytes divided by 3, whatever the provider makes of the same request.
#[tokio::test]
async fn t17_the_history_budget_is_the_same_for_every_provider() {
    let mut rig = Rig::new("c1t17");
    let first = fake();
    first.push([FakeStep::chat("Hello.")]);
    rig.run(GEMINI, &first).await;
    let tokens = history_tokens(&asked(&first)[0]);
    assert!(tokens > 1);
    for (budget, want) in [(tokens, RunOutcome::Finished), (tokens - 1, TOO_LONG)] {
        rig.budgets.history = budget;
        for (model, estimate) in [(GEMINI, 1), (CLAUDE, 1), (CLAUDE, 10_000_000)] {
            let fake = fake();
            fake.estimate_with(move |_| estimate);
            let is_sent = want == RunOutcome::Finished;
            fake.push(is_sent.then(|| FakeStep::chat("Hello.")));
            let ran = rig.run(model, &fake).await;
            assert_eq!(ran.outcome, want, "{budget} {model} {estimate}");
            assert_eq!(asked(&fake).len(), usize::from(is_sent));
            assert!(fake.counted().is_empty(), "its context size isn't known");
        }
    }
}

const SIZE: u64 = 1_000_000;
const ROOM: u64 = SIZE - ANSWER_RESERVE_TOKENS;

/// A provider whose model holds `SIZE` tokens and which takes every request for this many.
fn sized(estimate: u64) -> FakeProvider {
    let fake = fake();
    let able = ModelCapabilities {
        context_tokens: Some(SIZE),
        ..fake.capabilities(CLAUDE)
    };
    fake.set_capabilities(CLAUDE, able);
    fake.estimate_with(move |_| estimate);
    fake
}

/// One answer's worth of a run, or none when the request is too long to be sent.
async fn one(rig: &Rig, fake: &FakeProvider, is_sent: bool) -> Ran {
    fake.push(is_sent.then(|| FakeStep::chat("Hello.")));
    let ran = rig.run(CLAUDE, fake).await;
    let want = if is_sent {
        RunOutcome::Finished
    } else {
        TOO_LONG
    };
    assert_eq!(ran.outcome, want);
    assert_eq!(asked(fake).len(), usize::from(is_sent));
    ran
}

#[tokio::test]
async fn t28_a_request_that_surely_fits_is_never_counted() {
    let rig = Rig::new("c1t28");
    for estimate in [SIZE / 10, SIZE / 100 * 84, SIZE / 100 * 85] {
        for counted in [1, u64::MAX] {
            let fake = sized(estimate);
            fake.count_with(move |_| Ok(counted));
            one(&rig, &fake, true).await;
            assert!(fake.counted().is_empty(), "{estimate} {counted}");
        }
    }
}

#[tokio::test]
async fn t28_near_the_limit_the_providers_count_decides() {
    let rig = Rig::new("c1t28b");
    for estimate in [SIZE / 100 * 85 + 1, SIZE, u64::MAX] {
        for (counted, is_sent) in [(1, true), (ROOM, true), (ROOM + 1, false)] {
            let fake = sized(estimate);
            fake.count_with(move |_| Ok(counted));
            let ran = one(&rig, &fake, is_sent).await;
            let asked_about = fake.counted();
            assert_eq!(asked_about.len(), 1, "{estimate} {counted}: one count");
            if is_sent {
                assert_eq!(asked_about[0].messages, asked(&fake)[0].messages);
                assert_eq!(asked_about[0].system, asked(&fake)[0].system);
                assert_eq!(asked_about[0].tools, asked(&fake)[0].tools);
            } else {
                assert_eq!(rig.stored(&ran.chat, "error")[0]["kind"], "contextLimit");
            }
        }
    }
}

#[tokio::test]
async fn t28_when_the_count_fails_the_estimate_decides() {
    let rig = Rig::new("c1t28c");
    let over = SIZE / 100 * 85 + 1;
    for (estimate, is_sent) in [(over, true), (ROOM, true), (ROOM + 1, false)] {
        for error in [ProviderError::Transient, ProviderError::Timeout] {
            let fake = sized(estimate);
            fake.count_with(move |_| Err(error.clone()));
            one(&rig, &fake, is_sent).await;
            assert_eq!(fake.counted().len(), 1, "{estimate}");
        }
    }
    let refused = ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    let fake = sized(ROOM + 1);
    let error = refused.clone();
    fake.count_with(move |_| Err(error.clone()));
    fake.push([FakeStep::err(refused)]);
    let ran = rig.run(CLAUDE, &fake).await;
    let want = RunOutcome::Stopped(StopReason::AuthFailed);
    assert_eq!(ran.outcome, want, "the request itself says what is wrong");
}

#[tokio::test]
async fn t28_thirty_steps_are_thirty_requests() {
    let rig = Rig::new("c1t28d");
    let step = |n: usize| -> FakeStep {
        rig.root.write(&format!("work/{n}.txt"), "x\n");
        let args: Value = json!({ "path": format!("{n}.txt") });
        FakeStep::Chat(calls("read_file", &args))
    };
    let fake = sized(SIZE / 100 * 84);
    fake.push((1..30).map(step));
    fake.push([FakeStep::chat("Done.")]);
    let ran = rig.run(CLAUDE, &fake).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!((asked(&fake).len(), fake.counted().len()), (30, 0));
    assert_eq!(rig.rows(&ran.chat).len(), 30);
}
