//! Summaries and changes of model (T-B5-26).

use serde_json::Value;
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{HAIKU, OPUS, SONNET};
use crate::gemini::signatures;
use crate::long::{FIRST, HEAD, Long, NEXT, at, first_text, reasoning};
use crate::rig::{HELIUM, With};
use crate::turns::refusal;

const DONE: RunOutcome = RunOutcome::Finished;

/// T-B5-26 a (SU12, BM5): a model with a smaller budget writes the summary, and the one before it goes on from there.
#[tokio::test]
async fn t26_a_smaller_budget() {
    let mut long = Long::new("b5t26a", OPUS);
    long.rig.budgets.history = 200_000;
    long.rig.history_tokens.insert(HAIKU.to_owned(), 40_000);
    long.reads(OPUS, FIRST + 1);
    let menu = long.rig.menu(&long.chat);
    let with = at("messageEnded", FIRST + 1, move |_| menu.pick(HAIKU));
    long.says(HAIKU, "SUMMARY-1");
    long.says(HAIKU, "Done.");
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.rig.switch(&long.chat, OPUS);
    long.says(OPUS, "Done.");
    assert_eq!(long.say("go on").await.outcome, DONE);
    long.done();
    assert_eq!(long.made(), [HAIKU]);
    let last = long.rig.last_body();
    assert_eq!(last["model"], OPUS);
    assert!(first_text(&last).contains("SUMMARY-1"));
}

/// T-B5-26 b (SU12, C4 H4): one task, three models' turns, a summary by the first of them.
#[tokio::test]
async fn t26_there_and_back() {
    let long = Long::new("b5t26b", HELIUM);
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, "SUMMARY-1");
    long.reads(SONNET, 1);
    long.reads(HELIUM, 1);
    long.says(HELIUM, "Done.");
    let menu = long.rig.menu(&long.chat);
    let ended = std::sync::atomic::AtomicUsize::new(0);
    let with = With {
        hook: Some(Box::new(move |event, _| {
            if event["type"] == "historySummarised" {
                menu.pick(SONNET);
            }
            let is_end = event["type"] == "messageEnded";
            if is_end && ended.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == FIRST {
                menu.pick(HELIUM);
            }
        })),
        stops_in_tool: false,
    };
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.done();
    let to_claude = long.rig.last_body();
    assert!(first_text(&to_claude).contains(HEAD));
    assert_eq!(reasoning(&to_claude), [""; 0]);
    assert!(!to_claude.to_string().contains("GMSIG"));
    let last = long.to_gemini().pop().expect("the last");
    let beside: Vec<Option<String>> = ["GMSIG-8", "skip_thought_signature_validator", "GMSIG-10"]
        .map(|s| Some(s.to_owned()))
        .into();
    assert_eq!(signatures(&last), beside);
    assert!(!last.to_string().contains("CLSIG"));
}

/// T-B5-26 d (SU7, C3 R3): Claude refuses reasoning that a summary cut off from what it stood on, or that changed rules did; what comes after is sent.
#[tokio::test]
async fn t26_refused_reasoning() {
    let mut long = Long::new("b5t26d", SONNET);
    long.reads(SONNET, 2);
    long.rig.push([crate::turns::down()]);
    long.say("go").await;
    long.rig.rules = "\nA new rule.\n".to_owned();
    long.reads(SONNET, FIRST - 2);
    long.says(SONNET, "SUMMARY-1");
    long.reads(SONNET, NEXT);
    long.says(SONNET, "SUMMARY-2");
    long.reads(SONNET, 1);
    long.says(SONNET, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.rig.used();
    let refused = long.rig.cl.refused();
    assert!((1..=3).contains(&refused.len()), "{refused:?}");
    assert_eq!(long.made(), [SONNET, SONNET]);
    let sent: Vec<Value> = long.rig.bodies();
    let last = FIRST + 1 + NEXT;
    assert_eq!(reasoning(&sent[sent.len() - 1]), [format!("CLSIG-{last}")]);
    let before = reasoning(&sent[sent.len() - 2]);
    assert!(before.is_empty(), "{before:?}");
}

/// T-B5-26 d (SU7, C3 R3): reasoning refused after a summary is refused once, and not again by each later call of the task.
#[tokio::test]
async fn t26_refused_after_a_summary() {
    let mut long = Long::new("b5t26f", SONNET);
    long.reads(SONNET, FIRST);
    long.says(SONNET, "SUMMARY-1");
    long.reads(SONNET, 2);
    long.rig.push([crate::turns::down()]);
    long.say("go").await;
    assert_eq!(long.rig.cl.refused(), Vec::<String>::new());
    long.rig.rules = "\nA new rule.\n".to_owned();
    long.reads(SONNET, 3);
    long.says(SONNET, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.rig.used();
    assert_eq!(long.rig.cl.refused().len(), 1);
    assert_eq!(long.made(), [SONNET]);
}

/// T-B5-26 e (SU12): a summary that Claude declines leaves the way back to Gemini.
#[tokio::test]
async fn t26_a_summary_claude_declines() {
    let long = Long::new("b5t26e", HELIUM);
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("go").await.outcome, DONE);
    long.rig.switch(&long.chat, SONNET);
    long.rig.push([refusal(&[], None)]);
    let ran = long.say("go on").await;
    assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::Declined));
    long.rig.switch(&long.chat, HELIUM);
    long.says(HELIUM, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.done();
    assert!(first_text(&long.to_gemini().pop().expect("it")).contains("SUMMARY-1"));
}
