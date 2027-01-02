//! T-USE-25, 27, 28, 14 and 15: the stop itself, and what is kept.

use svapna_agent::RunOutcome;
use svapna_protocol::ResumeCause;

use crate::cl::{self, SONNET};
use crate::limited::*;
use crate::play::{Answer, Cue, at};
use crate::rig::{With, lines};

/// T-USE-25: three requests, and then the stop with everything kept.
#[tokio::test]
async fn t25_the_plain_stop() {
    for model in MODELS {
        let mut one = Limited::new("use25", model);
        one.lim(3, None);
        for _ in 0..3 {
            one.play.answers(model, Answer::Reads(1));
        }
        let ran = one.goes(true).await;
        one.rig().done();
        assert_eq!(ran.outcome, REACHED, "{model}");
        stopped(
            &ran,
            3,
            model,
            Some(("calls", 3)),
            &words(model, "call", "3"),
        );
        assert_eq!(one.rig().rows(one.chat()).len(), 3);
        assert_eq!(one.used(model), (3, 3 * EACH, 0));
        assert_eq!(ran.of("toolResult").len(), 3, "every read has its result");

        let stored = one.rig().stored(one.chat(), "error");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0]["limit"]["amount"], 3);
        let history = one.rig().history(one.chat());
        let cause = history.tail().resume_cause(Some(model));
        assert_eq!(cause, Some(ResumeCause::Stopped));
    }
}

/// T-USE-25: one diagnostics line, which names no text.
#[tokio::test]
async fn t25_the_diagnostics_line() {
    for (model, provider, limit) in [(MODELS[0], "gemini", 4_071), (MODELS[1], "claude", 4_072)] {
        let mut one = Limited::new("use25l", model);
        one.lim(limit, None);
        one.others(model, limit, limit);
        one.goes(true).await;
        let all = lines(&format!("limit={limit}"));
        assert_eq!(all.len(), 1, "{all:?}");
        for part in [
            format!("provider=\"{provider}\""),
            "role=\"wake\"".to_owned(),
            "unit=Calls".to_owned(),
            format!("used={limit}"),
        ] {
            assert!(all[0].contains(&part), "{part}: {}", all[0]);
        }
        assert!(!all[0].contains("MSG-"), "{}", all[0]);
    }
}

/// T-USE-10, the last row: the other provider's limit stops its own chats only.
#[tokio::test]
async fn t10_the_other_providers_limit() {
    for model in MODELS {
        let there = other(model);
        let mut one = Limited::new("use10o", model);
        one.limit(there, Some(1), Some(1));
        one.others(there, 1, 1);
        one.play.answers(model, Answer::Reads(1));
        one.play.answers(model, Answer::Says);
        assert_eq!(one.goes(true).await.outcome, RunOutcome::Finished);
        one.play.switch(there);
        let ran = one.goes(true).await;
        assert_eq!(ran.outcome, REACHED);
        stopped(
            &ran,
            0,
            there,
            Some(("calls", 1)),
            &words(there, "call", "1"),
        );
        one.rig().done();
    }
}

/// T-USE-27: stopped after a tool's result, and at a re-ask; Continue goes on from there and no step is done twice.
#[tokio::test]
async fn t27_nothing_finished_is_lost() {
    for model in MODELS {
        for (row, first) in [("a result", Answer::Reads(2)), ("a re-ask", Answer::Wrong)] {
            let mut one = Limited::new("use27", model);
            one.lim(1, None);
            one.play.answers(model, first);
            let ran = one.goes(true).await;
            assert_eq!(ran.outcome, REACHED, "{model}, {row}");
            let before = one.records();
            one.lim(3, None);
            one.play.answers(model, Answer::Reads(1));
            one.play.answers(model, Answer::Says);
            let ran = one.goes(false).await;
            one.rig().done();
            assert_eq!(ran.outcome, RunOutcome::Finished, "{model}, {row}");
            assert_eq!(ran.of("toolResult").len(), 1, "only the new call ran");
            let after = one.records();
            assert_eq!(after[..before.len()], before, "{model}, {row}");
        }
    }
}

/// T-USE-27: the third task of a chat stops, and the two before it stay as they were.
#[tokio::test]
async fn t27_the_third_task() {
    for model in MODELS {
        let mut one = Limited::new("use27t", model);
        one.lim(3, None);
        for answer in [Answer::Says, Answer::Says] {
            one.play.answers(model, answer);
            assert_eq!(one.goes(true).await.outcome, RunOutcome::Finished);
        }
        let before = one.records();
        one.play.answers(model, Answer::Reads(1));
        assert_eq!(one.goes(true).await.outcome, REACHED);
        assert_eq!(one.records()[..before.len()], before, "{model}");
        one.rig().done();
    }
}

/// T-USE-28: messages that waited aren't stored and aren't lost.
#[tokio::test]
async fn t28_queued_messages() {
    for model in MODELS {
        let mut one = Limited::new("use28", model);
        one.lim(1, None);
        one.play.answers(model, Answer::Reads(1));
        let kept = one.rig().kept.clone();
        let with = at("toolCall", 1, move |_| {
            kept.queue("MSG-901.");
            kept.queue("MSG-902.");
        });
        let ran = one.play.run(true, with).await;
        assert_eq!(ran.outcome, REACHED);
        let messages = |one: &Limited| {
            let stored = one.rig().stored(one.chat(), "userMessage");
            stored.iter().map(ToString::to_string).collect::<String>()
        };
        assert!(!messages(&one).contains("MSG-90"), "{}", messages(&one));
        one.lim(None, None);
        one.play.answers(model, Answer::Reads(1));
        one.play.answers(model, Answer::Says);
        assert_eq!(one.goes(false).await.outcome, RunOutcome::Finished);
        let text = messages(&one);
        let places = ["MSG-901", "MSG-902"].map(|mark| text.find(mark).expect(mark));
        assert!(places[0] < places[1], "{model}: in their order");
        one.rig().done();
    }
}

/// T-USE-14: the attempts of a call go on though the limit was lowered, and the next call is stopped.
#[tokio::test]
async fn t14_the_attempts_go_on() {
    for model in MODELS {
        let mut one = Limited::new("use14", model);
        one.lim(9, None);
        for answer in [Answer::Busy, Answer::Busy, Answer::Reads(1)] {
            one.play.answers(model, answer);
        }
        let store = one.rig().store.clone();
        let with = at("retrying", 1, move |_| limit(&store, model, Some(1), None));
        let ran = one.play.run(true, with).await;
        one.rig().done();
        assert_eq!(ran.outcome, REACHED, "{model}");
        assert_eq!(one.rig().attempts(one.chat()), [3]);
        assert_eq!(one.used(model), (1, EACH, 0));
        assert_eq!(ran.of("toolResult").len(), 1, "the answer is used");
    }
}

/// T-USE-14: the repeat without the reasoning that Claude refused is a call of its own.
#[tokio::test]
async fn t14_claude_refuses_its_reasoning() {
    let bad = "messages.1.content.0: Invalid `signature` in `thinking` block.";
    for (limit, outcome) in [(2, REACHED), (3, RunOutcome::Finished)] {
        let one = Limited::new("use14c", SONNET);
        one.lim(limit, None);
        one.play.answers(SONNET, Answer::Reads(1));
        one.rig()
            .push([cl::error(400, "invalid_request_error", bad)]);
        if limit == 3 {
            one.play.answers(SONNET, Answer::Says);
        }
        let chat = crate::rig::Chat {
            id: one.chat().id.clone(),
            first: SONNET.to_owned(),
        };
        let ran = one.rig().run(&chat, Some("MSG-1."), With::default()).await;
        assert_eq!(ran.outcome, outcome, "a limit of {limit}");
        assert_eq!(one.used(SONNET).0, limit);
        assert_eq!(one.rig().rows(&chat).len() as u64, limit);
        assert_eq!(one.sent().1 as u64, limit);
        one.rig().used();
    }
}

/// T-USE-14 and 13 f3: the chat moves in a retry wait to a provider without room.
#[tokio::test]
async fn t14_moved_to_a_provider_without_room() {
    for model in MODELS {
        let there = other(model);
        let mut one = Limited::new("use14m", model);
        one.lim(1, None);
        one.limit(there, Some(1), None);
        one.others(there, 1, 7);
        one.play.answers(model, Answer::Away);
        let with = one.play.on_cue([(Cue::Waits, Some(there))].into(), false);
        let ran = one.play.run(true, with).await;
        assert_eq!(ran.outcome, REACHED, "{model}");
        let text = words(there, "call", "1");
        assert_eq!(ran.stop(), ("dailyLimit".to_owned(), text));
        assert_eq!((one.used(model).0, one.used(model).2), (1, 0));
        assert_eq!(one.used(there), (1, 7, 0), "nothing was sent there");
        one.rig().done();
        assert!(
            one.rig()
                .store
                .take_place(svapna_provider::provider_of(model).into())
                .is_err(),
            "{model}: the call that was left counts"
        );
    }
}

/// T-USE-15: a request that svapna would count first isn't counted either.
#[tokio::test]
async fn t15_no_count_without_room() {
    for model in MODELS {
        let mut one = Limited::new("use15", model);
        one.play.rig.budgets.history = 2_000_000;
        one.lim(5, None);
        one.others(model, 5, 5);
        let text = "word ".repeat(700_000);
        let ran = one.rig().say(one.chat(), &text).await;
        assert_eq!(ran.outcome, REACHED, "{model}");
        assert_eq!(one.sent(), (0, 0, 0), "{model}");
        one.rig().done();
        assert!(one.rig().calls(one.chat()).is_empty(), "no call is logged");
    }
}
