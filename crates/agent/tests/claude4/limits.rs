//! A chat that is too long for a model (T-C4-11 and its row of T-C4-42).

use serde_json::json;
use svapna_agent::copy::CONTEXT_LIMIT;
use svapna_agent::{RunOutcome, STOPPED_NOTE};
use svapna_protocol::{ResumeCause, StopReason};

use crate::cl::{MESSAGES, SONNET, counted, says};
use crate::gm;
use crate::rig::{Chat, HELIUM, Rig};

const TOO_LONG: RunOutcome = RunOutcome::Stopped(StopReason::ContextLimit);

/// A message of this many bytes.
fn long(bytes: usize) -> String {
    "word ".repeat(bytes / 5)
}

/// How many requests for an answer each provider got.
fn sent(rig: &Rig) -> (usize, usize) {
    let seen = rig.cl.seen();
    let asked = seen.iter().filter(|seen| seen.path == MESSAGES);
    (asked.count(), rig.gm.raw().len())
}

fn may_go_on(rig: &Rig, chat: &Chat) -> Option<ResumeCause> {
    let history = rig.history(chat);
    history.tail().resume_cause(Some(&chat.first))
}

/// Under three quarters of the budget, so that no summary is asked for (b5 SU1).
#[tokio::test]
async fn t11_what_fits_one_fits_the_other() {
    let rig = Rig::new("c4t11", [says("Yes.")]);
    let chat = rig.chat_on(HELIUM);
    rig.gm.push([gm::say("Read.")]);
    let first = rig.say(&chat, &long(440_000)).await;
    assert_eq!(first.outcome, RunOutcome::Finished);
    rig.switch(&chat, SONNET);
    let ran = rig.say(&chat, "all of it?").await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert!(rig.last_body().to_string().len() > 440_000);
    rig.done();
}

/// Over svapna's own budget the text is too long for every model, and no request goes out: this budget is too small for a summary to help (b5 SU3).
#[tokio::test]
async fn t11_over_the_budget_on_both() {
    let mut rig = Rig::new("c4t11b", []);
    rig.budgets.history = 30_000;
    let chat = rig.chat_on(HELIUM);
    let ran = rig.say(&chat, &long(100_000)).await;
    assert_eq!(ran.outcome, TOO_LONG);
    assert_eq!(ran.stop().1, CONTEXT_LIMIT);
    assert_eq!(may_go_on(&rig, &chat), None);
    rig.switch(&chat, SONNET);
    assert_eq!(may_go_on(&rig, &chat), Some(ResumeCause::Stopped));
    let ran = rig.resume(&chat).await;
    assert_eq!(ran.outcome, TOO_LONG);
    assert_eq!(ran.stop().1, CONTEXT_LIMIT);
    assert_eq!(sent(&rig), (0, 0));
    assert!(rig.rows(&chat).is_empty(), "nothing to pay for");
}

/// Past a model's real size only that model stops, and the user goes on with the other.
#[tokio::test]
async fn t11_over_one_models_size() {
    let mut rig = Rig::new("c4t11c", []);
    rig.budgets.history = 2_000_000;
    let chat = rig.chat_on(HELIUM);
    rig.gm.push([gm::say("Read.")]);
    let first = rig.say(&chat, &long(2_100_000)).await;
    assert_eq!(first.outcome, RunOutcome::Finished);
    rig.switch(&chat, SONNET);
    rig.push([counted(1_100_000)]);
    let ran = rig.say(&chat, "all of it?").await;
    assert_eq!(ran.outcome, TOO_LONG);
    assert_eq!(ran.stop().1, CONTEXT_LIMIT);
    assert_eq!(sent(&rig), (0, 1), "only the count went to Claude");
    let before = rig.records(&chat);
    rig.switch(&chat, HELIUM);
    let after = rig.records(&chat);
    assert_eq!(after[..before.len()], before, "the chat isn't touched");
    rig.gm.push([gm::say("All of it.")]);
    let ran = rig.resume(&chat).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    rig.done();
    let request = rig.gm.requests().pop().expect("a request");
    let contents = request["contents"].as_array().expect("contents");
    let last = &contents[contents.len() - 1];
    assert_eq!(last["parts"], json!([{ "text": STOPPED_NOTE }]));
}
