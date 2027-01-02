//! T-USE-30 and 32: Continue and new messages, with room and without.

use svapna_agent::{RunOutcome, STOPPED_NOTE};
use svapna_protocol::ResumeCause;

use crate::limited::*;
use crate::play::Answer;

fn may_go_on(one: &Limited) -> Option<ResumeCause> {
    let history = one.rig().history(one.chat());
    history.tail().resume_cause(Some(one.model))
}

fn notes(one: &Limited) -> usize {
    let notes = one.rig().stored(one.chat(), "harnessNote");
    notes.iter().filter(|n| n["text"] == STOPPED_NOTE).count()
}

/// How often the newest request holds a text.
fn holds(one: &Limited, text: &str) -> usize {
    let request = if crate::play::is_claude(one.model) {
        one.rig().last_body()
    } else {
        one.play.last_request()
    };
    request.to_string().matches(text).count()
}

/// T-USE-30: with room the task goes on from its finished steps, with one note.
#[tokio::test]
async fn t30_continue_with_room() {
    for model in MODELS {
        for is_damaged in [false, true] {
            let mut one = Limited::new("use30", model);
            one.lim(1, None);
            one.play.answers(model, Answer::Reads(1));
            assert_eq!(one.goes(true).await.outcome, REACHED);
            if is_damaged {
                one.start_with("daily_limits = 5\n");
                assert_eq!(one.goes(false).await.outcome, UNREADABLE, "{model}");
                one.start_with("");
            }
            assert_eq!(may_go_on(&one), Some(ResumeCause::Stopped));
            one.lim(None, None);
            one.play.answers(model, Answer::Says);
            let ran = one.goes(false).await;
            assert_eq!(ran.outcome, RunOutcome::Finished, "{model}");
            let resumed = one.rig().stored(one.chat(), "resumed");
            assert_eq!(resumed.len(), 1 + usize::from(is_damaged));
            assert!(resumed.iter().all(|one| one["cause"] == "stopped"));
            assert_eq!(one.rig().stored(one.chat(), "userMessage").len(), 1);
            assert_eq!(notes(&one), 1, "{model}");
            assert_eq!(holds(&one, "The previous run stopped. Continue"), 1);
            one.rig().done();
        }
    }
    let words = "The previous run stopped. Continue the task from where it stopped.";
    assert!(STOPPED_NOTE.ends_with(words), "{STOPPED_NOTE}");
}

/// T-USE-30: without room each Continue stops again with the same words, and the note stands once.
#[tokio::test]
async fn t30_continue_without_room() {
    for model in MODELS {
        let mut one = Limited::new("use30w", model);
        one.lim(1, None);
        one.play.answers(model, Answer::Reads(1));
        assert_eq!(one.goes(true).await.outcome, REACHED);
        let sent = one.sent();
        for _ in 0..3 {
            let ran = one.goes(false).await;
            assert_eq!(ran.outcome, REACHED);
            stopped(
                &ran,
                0,
                model,
                Some(("calls", 1)),
                &words(model, "call", "1"),
            );
            assert_eq!(one.sent(), sent, "{model}");
        }
        one.lim(2, None);
        one.play.answers(model, Answer::Says);
        assert_eq!(one.goes(false).await.outcome, RunOutcome::Finished);
        assert_eq!(notes(&one), 1, "{model}");
        assert_eq!(holds(&one, "The previous run stopped. Continue"), 1);
        assert_eq!(one.used(model).0, 2);
        one.rig().done();
    }
}

/// T-USE-32: messages without room are kept, and after midnight the same task answers them all.
#[tokio::test]
async fn t32_new_messages() {
    for model in MODELS {
        let mut one = Limited::new("use32", model);
        one.lim(1, None);
        one.others(model, 1, 1);
        let mut tasks = Vec::new();
        for _ in 0..3 {
            let ran = one.goes(true).await;
            assert_eq!(ran.outcome, REACHED);
            stopped(
                &ran,
                0,
                model,
                Some(("calls", 1)),
                &words(model, "call", "1"),
            );
            tasks.push(ran.task);
        }
        assert_eq!(one.sent(), (0, 0, 0));
        one.clock.pass(14);
        one.play.answers(model, Answer::Says);
        let ran = one.goes(true).await;
        assert_eq!(ran.outcome, RunOutcome::Finished, "{model}");
        tasks.push(ran.task);
        tasks.dedup();
        assert_eq!(tasks.len(), 1, "{model}: the same task");
        // The fourth number went to the answer that was scripted before the message.
        for n in [1, 2, 3, 5] {
            assert_eq!(holds(&one, &format!("MSG-{n}.")), 1, "{model}, {n}");
        }
        one.rig().done();
    }
}
