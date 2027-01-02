//! When a summary is asked for, how often, and how it ends (T-B5-20, 24, 25 and 29).

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{SONNET, error, overloaded};
use crate::gm;
use crate::long::{FIRST, HEAD, Long, NEXT, asks, at, first_text, level, too_long};
use crate::rig::{HELIUM, With, lock};
use crate::turns::down;

const DONE: RunOutcome = RunOutcome::Finished;

/// The places of the summaries among Gemini's requests.
fn places(long: &Long) -> Vec<usize> {
    let all = long.to_gemini();
    let asked = all.iter().enumerate().filter(|(_, body)| asks(body));
    asked.map(|(at, _)| at).collect()
}

/// T-B5-20 a and f (SU1, SU2): a step past the whole budget is summarised after its last result, and the task goes on.
#[tokio::test]
async fn t20_past_the_budget_in_one_step() {
    let long = Long::new("b5t20a", HELIUM);
    long.reads(HELIUM, 7);
    long.read_many(HELIUM, 3);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("go").await.outcome, DONE);
    long.done();
    assert_eq!(places(&long), [8]);
    let told = lock(&long.rig.kept.measured).clone();
    let full: Vec<u64> = told.iter().map(|m| m.percent).collect();
    assert!(full.contains(&100), "{full:?}");
    let last = long.to_gemini().pop().expect("the last").to_string();
    for (word, is_kept) in [
        ("HELD-7.", false),
        ("HELD-8.", true),
        ("HELD-9.", true),
        ("HELD-10.", true),
    ] {
        assert_eq!(last.contains(word), is_kept, "{word}");
    }
}

/// T-B5-20 b and T-B5-27 (SU3, SU7): in one long task each summary takes in the one before, and the user's rule stays word for word.
#[tokio::test]
async fn t20_one_long_task() {
    let long = Long::new("b5t20b", HELIUM);
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, "SUMMARY-1");
    long.reads(HELIUM, NEXT);
    long.says(HELIUM, "SUMMARY-2");
    long.reads(HELIUM, 1);
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("RULE: never touch main.").await.outcome, DONE);
    long.done();
    let second = FIRST + 1 + NEXT;
    assert_eq!(places(&long), [FIRST, second]);
    let sent = long.to_gemini();
    let (asked, last) = (first_text(&sent[second]), first_text(&sent[second + 2]));
    assert!(asked.contains("SUMMARY-1"));
    assert!(last.contains("SUMMARY-2") && !last.contains("SUMMARY-1"));
    assert_eq!(sent[second + 2].to_string().matches(HEAD).count(), 1);
    assert!(last.contains("\n| RULE: never touch main."));
    let [made, again] = [0, 1].map(|at| long.stored("historySummarised")[at]["upToSeq"].as_u64());
    assert!(made < again);
}

/// T-B5-27 (Q1, CB6): later tasks leave the summary's message as it is.
#[tokio::test]
async fn t27_the_next_tasks() {
    let long = Long::new("b5t27", HELIUM);
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, "SUMMARY-1");
    for text in ["first task", "second task", "third task"] {
        long.says(HELIUM, "Done.");
        assert_eq!(long.say(text).await.outcome, DONE);
    }
    long.done();
    let sent = long.to_gemini();
    let after: Vec<String> = sent[FIRST + 1..].iter().map(first_text).collect();
    assert_eq!(after.len(), 3);
    assert!(after.iter().all(|text| *text == after[0]));
    let [second, third] =
        [&sent[FIRST + 2], &sent[FIRST + 3]].map(|b| b["contents"].as_array().expect("a list"));
    assert!(third.starts_with(second), "task 3 begins as task 2");
    assert!(
        second[2].to_string().contains("shortened by svapna"),
        "{}",
        second[2]
    );
}

/// T-B5-20 d and e (SU1): what the user queued is not in the summary's request; it goes in after it, or stays queued if the run ends there.
#[tokio::test]
async fn t20_queued_messages() {
    for ends in [false, true] {
        let long = Long::new("b5t20d", HELIUM);
        long.reads(HELIUM, FIRST);
        if ends {
            long.rig.gm.push([gm::day_limit()]);
        } else {
            long.says(HELIUM, "SUMMARY-1");
            long.says(HELIUM, "Done.");
        }
        let kept = std::sync::Arc::clone(&long.rig.kept);
        let with = at("toolResult", FIRST, move |_| {
            kept.queue("QUEUED-1");
            kept.queue("QUEUED-2");
        });
        let ran = long.run(Some("go"), with).await;
        long.done();
        let sent = long.to_gemini();
        assert!(asks(&sent[FIRST]) && !sent[FIRST].to_string().contains("QUEUED"));
        let stored = long.stored("userMessage").len();
        if ends {
            assert!(matches!(ran.outcome, RunOutcome::Stopped(_)));
            assert_eq!(stored, 1);
            continue;
        }
        assert_eq!((ran.outcome, stored), (DONE, 3));
        let last = sent[FIRST + 1].to_string();
        for word in ["QUEUED-1", "QUEUED-2"] {
            assert_eq!(last.matches(word).count(), 1, "{word}");
        }
    }
}

/// T-B5-20 g (R2): the second question after a broken call comes first.
#[tokio::test]
async fn t20_after_a_broken_call() {
    let long = Long::new("b5t20g", HELIUM);
    long.reads(HELIUM, 6);
    let wrong = gm::call("read_file", json!({ "wrong": "x".repeat(18_000) }));
    long.rig
        .gm
        .push([crate::gemini::calls("GMSIG-99", &[wrong])]);
    long.reads(HELIUM, 1);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("go").await.outcome, DONE);
    long.done();
    assert_eq!(long.stored("layer1Reask").len(), 1);
    assert_eq!(places(&long), [8]);
}

/// T-B5-20 h: nothing but a request makes a summary.
#[tokio::test]
async fn t20_never_by_itself() {
    let mut long = Long::new("b5t20h", HELIUM);
    long.reads(HELIUM, FIRST);
    long.rig.gm.push([gm::day_limit()]);
    long.say("go").await;
    let before = long.to_gemini().len();
    long.rig.restart(&long.chat);
    long.rig.switch(&long.chat, SONNET);
    long.rig.switch(&long.chat, HELIUM);
    assert_eq!(long.to_gemini().len(), before);
    assert!(long.rig.bodies().is_empty() && long.made().is_empty());
}

/// T-B5-24 a and b (SU8): two tries, then on until the chat is full; the user's next message gives two more.
#[tokio::test]
async fn t24_two_tries() {
    let long = Long::new("b5t24", HELIUM);
    long.reads(HELIUM, FIRST);
    for _ in 0..2 {
        long.says(HELIUM, " ");
        long.reads(HELIUM, 1);
    }
    let ran = long.say("go").await;
    assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::ContextLimit));
    assert_eq!(json!(ran.stop().1), too_long());
    assert_eq!(places(&long), [FIRST, FIRST + 2]);
    let last = lock(&long.rig.kept.measured).last().copied();
    assert!(!last.expect("a measure").can_summarise);

    long.says(HELIUM, " ");
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(
        long.say("go on").await.outcome,
        DONE,
        "both tries before the stop"
    );
    long.done();
    assert_eq!((long.asked(), long.made().len()), (4, 1));
}

/// T-B5-24 g (SU8): a stop of the task gives no new tries.
#[tokio::test]
async fn t24_a_stop_gives_no_new_tries() {
    let long = Long::new("b5t24g", HELIUM);
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, " ");
    long.rig.gm.push([gm::day_limit()]);
    let ran = long.say("go").await;
    assert!(matches!(ran.outcome, RunOutcome::Stopped(_)));
    long.says(HELIUM, " ");
    long.reads(HELIUM, 1);
    long.says(HELIUM, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.done();
    assert_eq!((long.asked(), long.made().len()), (2, 0));
}

/// T-B5-24 h (SU8): a call that the provider ended with the task is no try.
#[tokio::test]
async fn t24_a_call_that_was_cut_off_is_no_try() {
    let long = Long::new("b5t24h", HELIUM);
    long.reads(HELIUM, FIRST);
    long.rig.gm.push([gm::day_limit()]);
    let ran = long.say("go").await;
    assert!(matches!(ran.outcome, RunOutcome::Stopped(_)));
    long.says(HELIUM, " ");
    long.reads(HELIUM, 1);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE);
    long.done();
    assert_eq!((long.asked(), long.made().len()), (3, 1));
}

/// T-B5-24 c and f (SU8): a restart gives no new tries, and one that a crash cut off counts.
#[tokio::test]
async fn t24_over_a_restart() {
    for kind in ["summaryFailed", "summaryStarted"] {
        let mut long = Long::new("b5t24c", HELIUM);
        long.reads(HELIUM, FIRST);
        if kind == "summaryFailed" {
            long.says(HELIUM, " ");
        }
        long.rig.killed(&long.chat, Some("go"), kind).await;
        long.says(HELIUM, " ");
        long.reads(HELIUM, 1);
        long.says(HELIUM, "Done.");
        assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE, "{kind}");
        long.done();
        assert_eq!(long.stored("summaryStarted").len(), 2, "{kind}");
        assert!(long.made().is_empty(), "{kind}");
    }
}

/// T-B5-25 a (SU8): what ends any request ends the task here too, in the same words.
#[tokio::test]
async fn t25_ends_as_any_request() {
    let key = || error(401, "authentication_error", "invalid x-api-key");
    for row in ["spent", "key", "down"] {
        let mut stops = Vec::new();
        for files in [FIRST, 0] {
            let model = if row == "spent" { HELIUM } else { SONNET };
            let long = Long::new("b5t25", model);
            long.reads(model, files);
            match row {
                "spent" => long.rig.gm.push([gm::day_limit()]),
                "key" => long.rig.push([key()]),
                _ => long.rig.push([down()]),
            }
            let ran = long.say("go").await;
            assert!(matches!(ran.outcome, RunOutcome::Stopped(_)), "{row}");
            stops.push(ran.stop());
            assert_eq!(long.made(), Vec::<String>::new());
            assert_eq!(long.asked(), usize::from(files > 0), "{row}");
            long.rig.used();
        }
        assert_eq!(stops[0], stops[1], "{row}");
    }
}

/// T-B5-25 b and e (TL3): busy once, the same request again, whatever level is picked meanwhile.
#[tokio::test]
async fn t25_busy_once() {
    let long = Long::new("b5t25b", HELIUM);
    long.reads(HELIUM, FIRST);
    long.rig.gm.push([gm::unavailable()]);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("retrying", 1, move |_| menu.level(Some("low")));
    assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
    long.done();
    let sent = long.to_gemini();
    assert_eq!(sent[FIRST], sent[FIRST + 1]);
    assert_eq!(level(&sent[FIRST]), "high");
    assert_eq!(level(&sent[FIRST + 2]), "low");
    assert_eq!(long.made(), [HELIUM]);
    assert_eq!(long.stored("summaryStarted").len(), 1);
}

/// T-B5-25 c (SU8): Stop ends the summary and the task, and leaves no summary.
#[tokio::test]
async fn t25_stop() {
    for kind in ["summaryStarted", "retrying"] {
        let long = Long::new("b5t25c", HELIUM);
        long.reads(HELIUM, FIRST);
        if kind == "retrying" {
            long.rig.gm.push([gm::unavailable()]);
        }
        long.says(HELIUM, "SUMMARY-1");
        let with = at(kind, 1, svapna_agent::CancelToken::cancel);
        let ran = long.run(Some("go"), with).await;
        assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::UserStopped));
        assert_eq!(ran.of("error").len(), 1, "{kind}");
        assert!(long.made().is_empty(), "{kind}");
        assert!(long.to_gemini().len() <= FIRST + 2, "{kind}");
    }
}

/// T-B5-25 d (C4 S3): a change of model ends the wait, and the new model decides by its own budget.
#[tokio::test]
async fn t25_another_model_in_the_wait() {
    for (budget, made) in [(40_000, vec![HELIUM]), (200_000, Vec::new())] {
        let mut long = Long::new("b5t25d", SONNET);
        long.rig.history_tokens.insert(HELIUM.to_owned(), budget);
        long.reads(SONNET, FIRST);
        long.rig
            .push([overloaded().headers(&[("retry-after", "40")])]);
        if !made.is_empty() {
            long.says(HELIUM, "SUMMARY-1");
        }
        long.says(HELIUM, "Done.");
        let menu = long.rig.menu(&long.chat);
        let with = at("retrying", 1, move |_| menu.pick(HELIUM));
        let start = Instant::now();
        assert_eq!(long.run(Some("go"), with).await.outcome, DONE);
        assert!(start.elapsed() < Duration::from_secs(60), "it waited");
        long.done();
        assert_eq!(long.made(), made);
    }
}

/// T-B5-29 (SU9): a summary's call is metered under its own name, in the chat's task.
#[tokio::test]
async fn t29_the_meter() {
    let long = Long::new("b5t29", HELIUM);
    long.rig.menu(&long.chat).level(Some("low"));
    long.reads(HELIUM, FIRST);
    long.says(HELIUM, " ");
    long.reads(HELIUM, 1);
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    let ran = long.run(Some("go"), With::default()).await;
    assert_eq!(ran.outcome, DONE);
    long.done();
    let rows = long.rig.rows(&long.chat);
    let paid: Vec<&Value> = rows.iter().filter(|row| row["role"] == "summary").collect();
    assert_eq!((rows.len(), paid.len()), (FIRST + 4, 2));
    for row in paid {
        assert_eq!(
            (&row["owner"], &row["model"]),
            (&json!(ran.task), &json!(HELIUM))
        );
    }
    let calls = long.rig.calls(&long.chat);
    let logged: Vec<&Value> = calls
        .iter()
        .filter(|call| call["role"] == "summary")
        .collect();
    assert_eq!(logged.len(), 2);
    assert!(logged.iter().all(|call| call["thinkingLevel"] == "low"));
    let usage = svapna_agent::task::task_usage(&long.rig.store, &long.chat.id, &ran.task);
    let calls = usage.expect("the usage").agent.calls;
    assert_eq!(calls, u64::try_from(rows.len()).expect("small"));
}

/// T-B5-32 e (FL3): at a task's end the chat is measured as the next task will send it.
#[tokio::test]
async fn t32_after_the_task() {
    let long = Long::new("b5t32", HELIUM);
    long.reads(HELIUM, 6);
    let finish = gm::call("finish_task", json!({ "summary": "All of it." }));
    long.rig.gm.push([gm::one(finish)]);
    assert_eq!(long.say("go").await.outcome, DONE);
    long.done();
    let told = lock(&long.rig.kept.measured).clone();
    let [.., before, last] = told.as_slice() else {
        panic!("{told:?}");
    };
    assert!((60..75).contains(&before.percent), "{before:?}");
    assert!(before.can_summarise);
    assert!(last.percent < 20, "{last:?}");
}

/// T-B5-32 b (FL3, SU8): after a decline no summary can help, and the label says so after the task's end too.
#[tokio::test]
async fn t32_after_a_decline() {
    let long = Long::new("b5t32b", HELIUM);
    let measured = || {
        lock(&long.rig.kept.measured)
            .last()
            .copied()
            .expect("a measure")
    };
    long.says(HELIUM, "Done.");
    assert_eq!(long.say(&"word ".repeat(15_900)).await.outcome, DONE);
    assert!((60..75).contains(&measured().percent), "{:?}", measured());
    assert!(measured().can_summarise);

    long.reads(HELIUM, 1);
    long.rig.gm.push([gm::turn(&[], "SAFETY")]);
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("go on").await.outcome, DONE);
    long.done();
    assert_eq!(long.stored("summaryFailed")[0]["declined"], true);
    assert!(measured().percent >= 60, "{:?}", measured());
    assert!(!measured().can_summarise);
}
