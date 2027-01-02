//! The thinking level and the budget of each request (T-B5-02, 03 and 12).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{OPUS, SONNET, overloaded};
use crate::gm;
use crate::long::{Long, at, level, too_long, without};
use crate::rig::{HELIUM, With};

const DONE: RunOutcome = RunOutcome::Finished;
const FULL: RunOutcome = RunOutcome::Stopped(StopReason::ContextLimit);

/// The levels in the log of a chat's model calls.
fn logged(long: &Long) -> Vec<Value> {
    let calls = long.rig.calls(&long.chat);
    calls.iter().map(|c| c["thinkingLevel"].clone()).collect()
}

fn levels(bodies: &[Value]) -> Vec<Value> {
    bodies.iter().map(level).collect()
}

/// T-B5-02 (TL1, TL3, TL7, TH13): each request names the rule's level for its own model; nothing else of it changes, and svapna stores no level.
#[tokio::test]
async fn t02_what_each_request_carries() {
    let long = Long::new("b5t02", HELIUM);
    long.reads(HELIUM, 1);
    long.rig.gm.push([gm::malformed()]);
    long.reads(HELIUM, 1);
    long.reads(OPUS, 1);
    long.rig.gm.push([gm::day_limit()]);
    let menu = long.rig.menu(&long.chat);
    let ended = AtomicUsize::new(0);
    let with = With {
        hook: Some(Box::new(move |event, _| {
            if event["type"] != "messageEnded" {
                return;
            }
            match ended.fetch_add(1, Ordering::SeqCst) {
                0 => menu.level(Some("low")),
                2 => {
                    menu.pick(OPUS);
                    menu.level(Some("max"));
                }
                3 => menu.pick(HELIUM),
                _ => {}
            }
        })),
        stops_in_tool: false,
    };
    let ran = long.run(Some("go"), with).await;
    assert!(matches!(ran.outcome, RunOutcome::Stopped(_)));
    for _ in 0..2 {
        long.says(HELIUM, "Done.");
    }
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    assert_eq!(long.say("and another").await.outcome, DONE);
    long.rig.done();

    let (gemini, claude) = (long.to_gemini(), long.rig.bodies());
    let want = ["high", "low", "low", "xhigh", "xhigh", "xhigh"];
    assert_eq!(levels(&gemini), want);
    assert_eq!(levels(&claude), ["max"]);
    let all = ["high", "low", "low", "max", "xhigh", "xhigh", "xhigh"];
    assert_eq!(logged(&long), all);
    for body in gemini.iter().chain(&claude) {
        let text = body.to_string();
        for word in ["thinkingBudget", "includeThoughts", "thinkingLevelChanged"] {
            assert!(!text.contains(word), "{word}: {text}");
        }
    }
    let moving = ["contents", "generationConfig"];
    for pair in gemini.windows(2) {
        assert_eq!(without(&pair[0], &moving), without(&pair[1], &moving));
    }
    for pair in gemini[..5].windows(2) {
        let [a, b] = [&pair[0], &pair[1]].map(|body| body["contents"].as_array().expect("a list"));
        assert!(b.starts_with(a), "the earlier messages changed");
    }
    assert_eq!(long.stored("thinkingLevelChanged").len(), 2);

    let unlisted = Long::new("b5t02u", "gemini-9-unlisted");
    unlisted.says(HELIUM, "Done.");
    assert_eq!(unlisted.say("go").await.outcome, DONE);
    assert!(unlisted.to_gemini()[0].get("generationConfig").is_none());
    assert_eq!(logged(&unlisted), [Value::Null]);
}

/// T-B5-03 a (TL3): a wait goes on and its next attempt is the same request; the one after it has the new level.
#[tokio::test]
async fn t03_a_wait_keeps_its_level() {
    let long = Long::new("b5t03", SONNET);
    long.rig
        .push([overloaded().headers(&[("retry-after", "1")])]);
    long.reads(SONNET, 1);
    long.says(SONNET, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("retrying", 1, move |_| menu.level(Some("high")));
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.rig.done();
    let seen = long.rig.cl.seen();
    assert_eq!(seen[0].text(), seen[1].text());
    assert!(seen[1].at >= seen[0].at + Duration::from_secs(1));
    assert_eq!(levels(&long.rig.bodies()), ["medium", "medium", "high"]);
    assert_eq!(logged(&long), ["medium", "high"]);
}

/// T-B5-03 b (TL3, C4 S3): a change of model ends the wait as today, and the new request has the new level.
#[tokio::test]
async fn t03_a_change_of_model_ends_the_wait() {
    let long = Long::new("b5t03b", SONNET);
    long.rig
        .push([overloaded().headers(&[("retry-after", "40")])]);
    long.says(HELIUM, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("retrying", 1, move |_| {
        menu.level(Some("minimal"));
        menu.pick(HELIUM);
    });
    let start = Instant::now();
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    assert!(start.elapsed() < Duration::from_secs(30), "it waited");
    long.rig.done();
    assert_eq!(levels(&long.to_gemini()), ["minimal"]);
}

/// T-B5-03 c (TL3): the answer under way is finished once, on its own level.
#[tokio::test]
async fn t03_the_running_answer_ends_as_it_began() {
    let long = Long::new("b5t03c", HELIUM);
    long.reads(HELIUM, 1);
    long.says(HELIUM, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("messageStarted", 1, move |_| menu.level(Some("low")));
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.rig.done();
    assert_eq!(levels(&long.to_gemini()), ["high", "low"]);
    assert_eq!(logged(&long), ["high", "low"]);
    assert_eq!(long.stored("messageEnded").len(), 2);
}

/// T-B5-12 (BM2, BM5): the budget is the one of the model each request goes to, and a model's own line comes before the general one.
#[tokio::test]
async fn t12_the_budget_follows_the_model() {
    let budgets = |label: &str, model: &str| {
        let mut long = Long::new(label, model);
        long.rig.budgets.history = 2_000;
        let own = [(HELIUM, 40_000), (SONNET, 16_000)];
        long.rig.history_tokens = own.map(|(m, n)| (m.to_owned(), n)).into();
        long
    };
    let long = budgets("b5t12", HELIUM);
    long.reads(HELIUM, 5);
    let menu = long.rig.menu(&long.chat);
    let with = at("messageEnded", 5, move |_| menu.pick(SONNET));
    let ran = long.run(Some("go"), with).await;
    assert_eq!(ran.outcome, FULL);
    assert_eq!(json!(ran.stop().1), too_long());
    assert!(long.rig.bodies().is_empty(), "nothing went to Claude");
    long.rig.switch(&long.chat, HELIUM);
    long.says(HELIUM, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.rig.done();

    let long = budgets("b5t12b", SONNET);
    long.reads(SONNET, 1);
    long.reads(HELIUM, 4);
    long.says(HELIUM, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("messageEnded", 1, move |_| menu.pick(HELIUM));
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.rig.done();
    assert_eq!(long.stored("summaryStarted").len(), 0);
}
