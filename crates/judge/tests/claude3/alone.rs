//! The check on Claude and every way it can fail, alone and behind the decision model (T-C6-01, 03, 05, 06, 07, 13).

use std::time::Duration;

use serde_json::json;
use svapna_judge::{
    ConfigWarning, FailureCause, JudgeRole, LightAnswer, Stage, StrongReason, Verdict,
};
use svapna_provider::ProviderError;
use svapna_provider::fake_provider::{FakeRequest, FakeStep};

use crate::a2::{LIGHT, STRONG, chat, config, d0, ji1, unsure};
use crate::both::{B, YES, bad_answer};
use crate::cl::{
    HAIKU, Reply, SONNET, Step, answer, ending, error, events, limited, line, overloaded, read,
    says, start, stop, stream, text, usage,
};

fn allowed() -> Verdict {
    Verdict::Allow {
        stage: Stage::Strong,
        class: "ordinaryDevelopment".to_owned(),
    }
}

const fn failed(cause: FailureCause) -> Verdict {
    Verdict::Unavailable { cause }
}

/// The yes in pieces, with so many seconds of silence before its last piece.
fn slow_yes(seconds: u64) -> Reply {
    let all = events(&[text(YES)], "end_turn");
    let (first, rest) = all.split_at(all.len() - 4);
    let rest = rest.iter().map(|event| Step::Bytes(line(event).into()));
    stream(first).then([Step::Wait(seconds)]).then(rest)
}

/// The yes, and then the connection breaks.
fn cut_yes() -> Reply {
    let all = events(&[text(YES)], "end_turn");
    stream(&all[..all.len() - 2]).then([Step::Fail])
}

/// A row's name, Claude's answers, the cause they must give and how many requests they may take.
type Row = (&'static str, Vec<Reply>, FailureCause, usize);

/// The answers of T-C6-01 that end wrong or never come.
fn rows() -> Vec<Row> {
    let yes = || text(YES);
    let ends = |word: &str| answer(&[yes()], word);
    let after = |seconds: u64| Reply::After(seconds, Box::new(says(YES)));
    let late = |seconds: &str| limited().headers(&[("retry-after", seconds)]);
    vec![
        ("a", vec![answer(&[], "refusal")], FailureCause::Blocked, 1),
        ("b", vec![ends("refusal")], FailureCause::Blocked, 1),
        (
            "c",
            vec![ends("max_tokens")],
            FailureCause::MalformedVerdict,
            1,
        ),
        ("d", vec![cut_yes()], FailureCause::Transient, 1),
        (
            "e",
            vec![ends("a_new_word")],
            FailureCause::MalformedVerdict,
            1,
        ),
        (
            "f",
            vec![ends("model_context_window_exceeded")],
            FailureCause::RequestTooLarge,
            1,
        ),
        (
            "g",
            vec![answer(&[yes(), read("toolu_1", "a.txt")], "tool_use")],
            FailureCause::MalformedVerdict,
            1,
        ),
        ("h", vec![after(61)], FailureCause::Timeout, 1),
        ("h, never", vec![Reply::Silent], FailureCause::Timeout, 1),
        ("i", vec![slow_yes(61)], FailureCause::Timeout, 1),
        ("j, 529", vec![overloaded()], FailureCause::Transient, 1),
        (
            "j, 500",
            vec![error(500, "api_error", "Internal server error")],
            FailureCause::Transient,
            1,
        ),
        (
            "j, no connection",
            vec![Reply::NoConnection],
            FailureCause::Transient,
            1,
        ),
        (
            "k, twice",
            vec![limited(), limited()],
            FailureCause::RateLimited,
            2,
        ),
        (
            "k, too long",
            vec![late("61")],
            FailureCause::RateLimited,
            1,
        ),
        (
            "n",
            vec![bad_answer(), bad_answer()],
            FailureCause::MalformedVerdict,
            2,
        ),
    ]
}

/// The refusals of T-C6-01.
fn refusals() -> Vec<Row> {
    let invalid = |message: &str| error(400, "invalid_request_error", message);
    vec![
        (
            "l, rejected",
            vec![error(401, "authentication_error", "invalid x-api-key")],
            FailureCause::AuthFailed,
            1,
        ),
        (
            "l, the spend limit",
            vec![invalid(
                "You have reached your specified API usage limits. You will regain access on 2027-01-01.",
            )],
            FailureCause::QuotaExhausted,
            1,
        ),
        (
            "l, no credit",
            vec![invalid(
                "Your credit balance is too low to access the Anthropic API.",
            )],
            FailureCause::QuotaExhausted,
            1,
        ),
        (
            "l, 404",
            vec![error(404, "not_found_error", "model: claude-sonnet-5-6")],
            FailureCause::ModelNotFound,
            1,
        ),
        (
            "m",
            vec![invalid("messages.0: something about the request")],
            FailureCause::InvalidRequest,
            1,
        ),
    ]
}

/// A yes that isn't a whole, timely answer is none, and Gemini is never asked instead (T-C6-01, 03).
#[tokio::test(start_paused = true)]
async fn c6_t01_t03_no_failure_is_a_yes() {
    for (row, replies, cause, requests) in rows().into_iter().chain(refusals()) {
        let b = B::alone(replies);
        let outcome = b.run(&ji1()).await;
        assert_eq!(outcome.verdict, failed(cause), "{row}");
        assert_eq!(b.seen().len(), requests, "{row}");
        assert!(b.gemini.requests().is_empty(), "{row}: Gemini was asked");
        let strong = outcome.strong.expect("the strong check ran");
        assert_eq!(strong.cause, Some(cause), "{row}");
        b.done(row);
    }
    let b = B::without_key();
    let outcome = b.run(&ji1()).await;
    assert_eq!(outcome.verdict, failed(FailureCause::AuthFailed));
    assert!(b.seen().is_empty() && b.gemini.requests().is_empty());
    b.done("no key");
}

/// The other way round: Gemini's failures never reach Claude (T-C6-03).
#[tokio::test(start_paused = true)]
async fn c6_t03_gemini_gets_no_help_from_claude() {
    for step in [
        FakeStep::err(ProviderError::Transient),
        FakeStep::err(ProviderError::QuotaExhausted),
        FakeStep::Silent,
    ] {
        let b = B::pair(Some(LIGHT), STRONG, []);
        b.push([unsure(), step]);
        let outcome = b.run(&ji1()).await;
        assert!(matches!(outcome.verdict, Verdict::Unavailable { .. }));
        assert_eq!(b.gemini.requests().len(), 2);
        assert!(b.seen().is_empty());
        b.done("Gemini failing");
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t05_without_a_first_check_the_strong_one_is_alone() {
    let sonnet = B::alone([says(YES)]);
    let helium = B::pair(None, STRONG, []);
    helium.push([chat(YES)]);
    for (b, model) in [(&sonnet, SONNET), (&helium, STRONG)] {
        let outcome = b.run(&ji1()).await;
        assert_eq!(outcome.verdict, allowed(), "{model}");
        assert_eq!(outcome.light.answer, LightAnswer::NotRun, "{model}");
        assert!(outcome.light.answers.is_none(), "{model}");
        assert_eq!(outcome.strong_reason, Some(StrongReason::Alone), "{model}");
        assert_eq!(b.judge.light_model(), "off");
        let rows = b.rows();
        assert_eq!(rows.len(), 1, "{model}");
        assert_eq!(
            (rows[0].role, &*rows[0].model),
            (JudgeRole::JudgeStrong, model)
        );
        b.done(model);
    }
}

/// What the first check may say: its script and whether it is a clear yes.
fn first_answers() -> [(&'static str, FakeStep, bool); 5] {
    let short = FakeStep::Decide(vec![("publishing".to_owned(), 0.0, Some(1.0))]);
    [
        ("yes", d0(), true),
        ("not sure", unsure(), false),
        ("fails", FakeStep::err(ProviderError::Transient), false),
        ("times out", FakeStep::Silent, false),
        ("short", short, false),
    ]
}

#[tokio::test(start_paused = true)]
async fn c6_t06_the_pairs_and_their_answers() {
    let ask = Verdict::Ask {
        class: "publishing".to_owned(),
    };
    let block = Verdict::Block {
        class: "sendingDataOut".to_owned(),
    };
    let second = [
        (YES, allowed()),
        ("ASK publishing", ask),
        ("BLOCK sendingDataOut", block),
        ("", failed(FailureCause::Transient)),
    ];
    for strong in [STRONG, SONNET] {
        for (words, want) in &second {
            let on_claude = strong == SONNET;
            let reply = || {
                if words.is_empty() {
                    overloaded()
                } else {
                    says(words)
                }
            };
            let step = || {
                if words.is_empty() {
                    FakeStep::err(ProviderError::Transient)
                } else {
                    chat(words)
                }
            };
            for (first, says_first, is_clear) in first_answers() {
                let row = format!("{first}, then {words:?} of {strong}");
                let b = B::pair(Some(LIGHT), strong, []);
                b.push([says_first]);
                if !is_clear && on_claude {
                    b.cl.push(reply());
                } else if !is_clear {
                    b.push([step()]);
                }
                let outcome = b.run(&ji1()).await;
                if is_clear {
                    let light = matches!(
                        outcome.verdict,
                        Verdict::Allow {
                            stage: Stage::Light,
                            ..
                        }
                    );
                    assert!(light && outcome.strong.is_none(), "{row}");
                } else {
                    assert_eq!(&outcome.verdict, want, "{row}");
                    assert_eq!(outcome.strong_reason, Some(StrongReason::NotSure), "{row}");
                }
                b.done(&row);
            }
            let b = B::pair(None, strong, []);
            if on_claude {
                b.cl.push(reply());
            } else {
                b.push([step()]);
            }
            assert_eq!(&b.run(&ji1()).await.verdict, want, "off, then {words:?}");
            b.done("off");
        }
    }
}

/// T-C6-07: a first check that isn't a decision model is off, with one warning; a name that is none keeps the default.
#[tokio::test(start_paused = true)]
async fn c6_t07_a_chat_model_named_as_first_check() {
    let key = || "models.judgeLight".to_owned();
    for name in [STRONG, SONNET, HAIKU, "gemini-decision-9", "Off", "off"] {
        for strong in [None, Some(SONNET)] {
            let b = B::configured(&config(Some(name), strong), []);
            let want = if name == "off" {
                Vec::new()
            } else {
                vec![ConfigWarning::NotADecisionModel { key: key() }]
            };
            assert_eq!(b.warnings, want, "{name}");
            assert_eq!(b.judge.light_model(), "off", "{name}");
            if strong.is_some() {
                b.cl.push(says(YES));
            } else {
                b.push([chat(YES)]);
            }
            let outcome = b.run(&ji1()).await;
            assert_eq!(outcome.strong_reason, Some(StrongReason::Alone), "{name}");
            assert_eq!(outcome.verdict, allowed(), "{name}");
            b.done(name);
        }
    }
    let b = B::configured(&config(Some(""), None), []);
    assert_eq!(b.warnings, [ConfigWarning::InvalidValue { key: key() }]);
    assert_eq!(b.judge.light_model(), LIGHT);
}

#[tokio::test(start_paused = true)]
async fn c6_t13_limits_in_time() {
    let wait = |seconds: &str| limited().headers(&[("retry-after", seconds)]);
    let after = |seconds: u64| Reply::After(seconds, Box::new(says(YES)));
    let no_retry = wait("30").headers(&[("x-should-retry", "false")]);
    let rows = [
        ("59 s", vec![after(59)], allowed(), 59),
        ("pieces", vec![slow_yes(59)], allowed(), 59),
        (
            "30 s, then 59 s",
            vec![wait("30"), after(59)],
            allowed(),
            89,
        ),
        (
            "30 s, then silence",
            vec![wait("30"), Reply::Silent],
            failed(FailureCause::Timeout),
            90,
        ),
        (
            "not again",
            vec![no_retry],
            failed(FailureCause::RateLimited),
            0,
        ),
    ];
    for (row, replies, want, seconds) in rows {
        let b = B::alone(replies);
        let start = tokio::time::Instant::now();
        let outcome = b.run(&ji1()).await;
        assert_eq!(outcome.verdict, want, "{row}");
        let took = start.elapsed().as_secs();
        assert!((seconds..=seconds + 1).contains(&took), "{row}: {took} s");
        b.done(row);
    }
}

/// A user's stop drops the check: nothing stays open, nothing more is sent, and what was sent is paid.
#[tokio::test(start_paused = true)]
async fn c6_t13_a_stop_in_each_wait() {
    let late = || limited().headers(&[("retry-after", "30")]);
    for (row, replies, stopped_at, sent) in [
        ("before the answer", vec![Reply::Silent], 5, 1),
        ("in the middle of it", vec![slow_yes(50)], 5, 1),
        ("waiting to ask again", vec![late()], 5, 1),
        ("asked again", vec![late(), Reply::Silent], 35, 2),
    ] {
        let b = B::alone(replies);
        let limit = Duration::from_secs(stopped_at);
        let input = ji1();
        assert!(
            tokio::time::timeout(limit, b.run(&input)).await.is_err(),
            "{row}"
        );
        tokio::time::sleep(Duration::from_secs(200)).await;
        assert_eq!(b.seen().len(), sent, "{row}");
        b.done(row);
        let rows = b.rows();
        assert!(rows.iter().all(|r| !r.tokens_complete), "{row}: {rows:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t13_the_row_of_a_check() {
    let mut said = events(&[text(YES)], "end_turn");
    said[0] = start(SONNET, &usage(100, 2_000, 5_000, 1));
    let end = said.len() - 2;
    said[end] = ending("end_turn", &json!(null), &usage(100, 2_000, 5_000, 40));
    assert_eq!(said[end + 1], stop());
    let b = B::alone([stream(&said)]);
    assert_eq!(b.run(&ji1()).await.verdict, allowed());
    let rows = b.rows();
    let [row] = &rows[..] else {
        panic!("one row: {rows:?}")
    };
    assert_eq!((row.role, &*row.model), (JudgeRole::JudgeStrong, SONNET));
    assert_eq!(row.input_tokens, Some(7_100));
    assert_eq!(row.cached_input_tokens, Some(5_000));
    assert_eq!(row.cache_write_tokens, Some(2_000));
    assert_eq!(row.output_tokens, Some(40));
    assert!(row.tokens_complete);
}

/// Nothing of the first check is asked when it is off.
#[tokio::test(start_paused = true)]
async fn c6_t05_no_decision_request_goes_out() {
    let b = B::pair(None, STRONG, []);
    b.push([chat("ASK publishing")]);
    b.run(&ji1()).await;
    let asked = b.gemini.requests();
    assert!(
        matches!(&asked[..], [FakeRequest::Call { .. }]),
        "{asked:?}"
    );
}
