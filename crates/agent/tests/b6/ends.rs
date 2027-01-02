//! T-USE-01, 03, 12 and 13: what each end of a call leaves in the count.

use std::io;
use std::path::Path;

use serde_json::json;
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;
use svapna_provider::provider_of;
use svapna_store::seams::{Fault, FileStep, on_file_steps};

use crate::cl::{self, SONNET, Step};
use crate::gm;
use crate::limited::*;
use crate::play::Answer;
use crate::rig::stop_at;
use crate::turns::broken;

/// After these calls a limit of as many stops the next one, and one more lets it through.
async fn counts(one: &mut Limited, row: &str, calls: u64) {
    let model = one.model;
    assert_eq!(one.used(model).0, calls, "{model}, {row}");
    if calls > 0 {
        one.lim(calls, None);
        assert_eq!(one.goes(true).await.outcome, REACHED, "{model}, {row}");
    }
    one.lim(calls + 1, None);
    one.play.answers(model, Answer::Says);
    assert_eq!(
        one.goes(true).await.outcome,
        RunOutcome::Finished,
        "{model}, {row}"
    );
    assert_eq!(one.used(model).0, calls + 1, "{model}, {row}");
}

/// T-USE-01, rows a to d.
#[tokio::test]
async fn t01_what_is_one_call() {
    for model in MODELS {
        let rows: [(&str, &[Answer], &[u64]); 3] = [
            ("a", &[Answer::Says], &[1]),
            ("b", &[Answer::Busy, Answer::Busy, Answer::Says], &[3]),
            ("d", &[Answer::Wrong, Answer::Says], &[1, 1]),
        ];
        for (row, answers, attempts) in rows {
            let mut one = Limited::new("use01", model);
            for answer in answers {
                one.play.answers(model, *answer);
            }
            one.goes(true).await;
            one.rig().done();
            assert_eq!(one.rig().attempts(one.chat()), attempts, "{model}, {row}");
            let rows = one.rig().rows(one.chat());
            assert_eq!(rows.len(), attempts.len());
            assert!(rows.iter().all(|row| row["v"] == 1), "{rows:?}");
            counts(&mut one, row, attempts.len() as u64).await;
        }
    }
    let mut one = Limited::new("use01c", SONNET);
    one.rig().push((0..5).map(|_| cl::Reply::NoConnection));
    one.goes(true).await;
    let rows = one.rig().rows(one.chat());
    assert_eq!((rows.len(), &rows[0]["attempts"]), (1, &json!(5)));
    assert!(rows[0]["inputTokens"].is_null(), "{rows:?}");
    counts(&mut one, "c", 1).await;
}

/// T-USE-01 i and 13 a: without a key nothing is sent, and the place is free again.
#[tokio::test]
async fn t13_no_key() {
    for model in MODELS {
        let mut one = Limited::new("use13a", model);
        one.lim(1, None);
        one.rig().remove_key(provider_of(model));
        let ran = one.goes(true).await;
        assert!(matches!(ran.outcome, RunOutcome::Stopped(_)), "{model}");
        assert_eq!(one.used(model), (0, 0, 0), "{model}");
        assert_eq!(one.rig().rows(one.chat()).len(), 0);
    }
}

/// T-USE-13 b: the count says that the request is too long, so nothing is sent.
#[tokio::test]
async fn t13_too_long() {
    for model in MODELS {
        let mut one = Limited::new("use13b", model);
        one.play.rig.budgets.history = 9_000_000;
        one.lim(1, None);
        let text = "word ".repeat(900_000);
        if model == SONNET {
            one.rig().push([cl::counted(5_000_000)]);
        } else {
            one.rig().gm.push([gm::counted(5_000_000)]);
        }
        let ran = one.rig().say(one.chat(), &text).await;
        let too_long = RunOutcome::Stopped(StopReason::ContextLimit);
        assert_eq!(ran.outcome, too_long, "{model}");
        assert_eq!(one.used(model), (0, 0, 0), "{model}");
        one.rig().done();
    }
}

/// T-USE-13 e and f: stopped in the answer and in a retry wait, it counts once and has its row.
#[tokio::test]
async fn t13_the_user_stops() {
    for model in MODELS {
        for (row, answer, kind) in [
            ("e", Answer::Hangs, "textDelta"),
            ("f", Answer::Away, "retrying"),
        ] {
            for limit in [1, 2] {
                let mut one = Limited::new("use13e", model);
                one.lim(limit, None);
                one.play.answers(model, answer);
                let ran = one.play.run(true, stop_at(kind)).await;
                let by_user = RunOutcome::Stopped(StopReason::UserStopped);
                assert_eq!(ran.outcome, by_user, "{model}, {row}");
                let (calls, _, not_recorded) = one.used(model);
                assert_eq!((calls, not_recorded), (1, 0), "{model}, {row}");
                assert_eq!(one.rig().rows(one.chat()).len(), 1);
                let take = || one.rig().store.take_place(provider_of(model).into());
                let first = take();
                assert_eq!(first.is_ok(), limit == 2, "{model}, {row}");
                assert!(take().is_err(), "{model}, {row}");
            }
        }
    }
}

/// T-USE-13 j: a row that can't be written counts with its tokens, until midnight.
#[tokio::test]
async fn t13_a_row_that_cannot_be_written() {
    for model in MODELS {
        let mut one = Limited::new("use13j", model);
        one.lim(2, None);
        let hook = |path: &Path, step: FileStep<'_>| {
            let is_meter = path.components().any(|part| part.as_os_str() == "meter");
            (is_meter && matches!(step, FileStep::Write(_))).then(|| Fault {
                written: 0,
                error: io::Error::other("no room on the disk"),
            })
        };
        let hooked = on_file_steps(&home(one.rig()), Box::new(hook));
        one.play.answers(model, Answer::Reads(1));
        one.play.answers(model, Answer::Reads(1));
        assert_eq!(one.goes(true).await.outcome, REACHED, "{model}");
        assert_eq!(one.used(model), (2, 2 * EACH, 2), "{model}");
        drop(hooked);
        assert_eq!(one.rig().rows(one.chat()).len(), 0);
        one.clock.pass(24);
        assert_eq!(one.used(model), (0, 0, 0));
        one.play.answers(model, Answer::Says);
        assert_eq!(one.goes(false).await.outcome, RunOutcome::Finished);
        one.rig().done();
    }
}

/// T-USE-12: the call that crosses a limit of tokens ends whole, and its tool runs; the next isn't sent.
#[tokio::test]
async fn t12_tokens_may_go_over() {
    for model in MODELS {
        let mut one = Limited::new("use12", model);
        one.lim(None, 100_000);
        one.others(model, 1, 99_999);
        one.play.answers(model, Answer::Reads(1));
        let ran = one.goes(true).await;
        one.rig().done();
        assert_eq!(ran.outcome, REACHED, "{model}");
        let text = words(model, "token", "100,000");
        stopped(&ran, 1, model, Some(("tokens", 100_000)), &text);
        assert_eq!(ran.of("toolResult").len(), 1);
        assert_eq!(one.used(model), (2, 99_999 + EACH, 0));
    }
}

/// T-USE-03: two calls that end before their counts, one of them with its input known.
#[tokio::test]
async fn t03_calls_without_counts() {
    for model in MODELS {
        for (limit, is_stopped) in [
            ([Some(2), None], true),
            ([None, Some(7)], true),
            ([None, Some(8)], false),
        ] {
            let mut one = Limited::new("use03", model);
            if model == SONNET {
                let usage = json!({ "input_tokens": 7 });
                let begun = [cl::start(SONNET, &usage)];
                one.rig().push([
                    cl::Reply::NoConnection,
                    cl::Reply::NoConnection,
                    cl::Reply::NoConnection,
                    cl::Reply::NoConnection,
                    cl::Reply::NoConnection,
                    cl::stream(&begun).then([Step::Fail]),
                ]);
            } else {
                one.rig().gm.push([gm::broken_off("SAID-900.")]);
            }
            one.goes(true).await;
            if model == SONNET {
                one.goes(true).await;
            } else {
                one.others(model, 1, 7);
            }
            assert_eq!(one.used(model), (2, 7, 0), "{model}");
            let rows = one.rig().rows(one.chat());
            assert!(rows.iter().all(|row| row["outputTokens"] != 0), "{rows:?}");
            one.lim(limit[0], limit[1]);
            if !is_stopped {
                one.play.answers(model, Answer::Says);
            }
            let outcome = one.goes(true).await.outcome;
            assert_eq!(outcome == REACHED, is_stopped, "{model}, {limit:?}");
            one.rig().done();
        }
    }
}

/// T-USE-02: what was read from the cache counts as input.
#[tokio::test]
async fn t02_what_is_a_token() {
    let mut one = Limited::new("use02", SONNET);
    let usage = cl::usage(300, 200, 9_500, 500);
    let all = [
        vec![cl::start(SONNET, &usage)],
        cl::block(0, &cl::text("SAID-900.")),
        vec![
            cl::ending("end_turn", &serde_json::Value::Null, &usage),
            cl::stop(),
        ],
    ];
    one.rig().push([cl::stream(&all.concat())]);
    one.goes(true).await;
    assert_eq!(one.used(SONNET), (1, 10_500, 0));
    one.lim(None, 10_500);
    assert_eq!(one.goes(true).await.outcome, REACHED);
    one.lim(None, 10_501);
    one.play.answers(SONNET, Answer::Says);
    assert_eq!(one.goes(true).await.outcome, RunOutcome::Finished);
}

/// T-USE-13 e at a broken tool call: the re-ask needs a place of its own.
#[tokio::test]
async fn t14_a_call_that_is_cut_off() {
    let mut one = Limited::new("use14b", SONNET);
    one.lim(1, None);
    one.rig().push([broken("toolu_900")]);
    let ran = one.goes(true).await;
    assert_eq!(ran.outcome, REACHED);
    assert_eq!(ran.of("layer1Reask").len(), 1, "what was wrong is kept");
    one.rig().done();
}
