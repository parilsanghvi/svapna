//! Declined questions, a busy provider, and money or a key that is gone (T-C8-16, 25 to 27).

use std::time::Duration;

use serde_json::json;
use svapna_dream::{Asked, Over, Pause, Stop};
use svapna_provider::{CreditCause, KeyStore as _};

use crate::both::*;
use crate::cl::{self, OPUS, Reply, SONNET};
use crate::rig::good;
use crate::tf::A;

const DECLINED: Asked = Asked::Stop(Stop::Over(Over::Declined));
const RETRY: Asked = Asked::Stop(Stop::Retry);

fn spend_limit() -> Reply {
    let message = "You have reached your specified API usage limits. You will regain access on 2027-01-01 at 00:00 UTC.";
    cl::error(400, "invalid_request_error", message)
}

fn no_credit() -> Reply {
    let message = "Your credit balance is too low to access the Anthropic API.";
    cl::error(400, "invalid_request_error", message)
}

fn capped() -> Reply {
    let mut body = cl::error_event("rate_limit_error", "The limit is reached.");
    body["error"]["details"] = json!({ "error_code": "enforced_spend_limit_reached" });
    cl::plain(429, &body.to_string())
}

#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_question_is_paid_once() {
    let two = Two::new("c8t25", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, ended("half an ans", "refusal", [1_000, 0, 0, 300]));
    let one = q("d1");
    assert_eq!(ask(&mut caller, &one).await, Asked::Declined);
    assert_eq!((two.asked().len(), two.spent()), (1, 1_300));
    let stored = run.stored(one.trace(), &one.key).expect("the trace");
    assert_eq!(stored, None, "half an answer isn't kept");
    assert_eq!(caller.over(), None, "one no ends nothing");
    two.next(1_000, fine(1_000, 5));
    assert!(good(&ask(&mut caller, &q("d2")).await), "others go on");
    two.finish();
}

/// What a row does between its questions.
#[derive(Debug, Clone, Copy)]
enum Does {
    Declined,
    Answers,
    /// The steps begin again in the same daemon.
    Restart,
    To(&'static str),
    /// A 429 before the next answer.
    Limited,
}

#[tokio::test(start_paused = true)]
async fn c8_t26_three_declines_in_a_row() {
    use Does::{Answers, Declined, Limited, Restart, To};
    let rows: [(&str, &str, &[Does], bool); 7] = [
        ("three", SONNET, &[Declined; 3], true),
        ("two", SONNET, &[Declined; 2], false),
        (
            "an answer between",
            SONNET,
            &[Declined, Declined, Answers, Declined, Declined],
            false,
        ),
        (
            "a restart",
            SONNET,
            &[Declined, Declined, Restart, Declined],
            true,
        ),
        (
            "a switch",
            OPUS,
            &[Declined, Declined, To(SONNET), Declined],
            true,
        ),
        (
            "a rate limit",
            SONNET,
            &[Declined, Declined, Limited, Declined],
            true,
        ),
        (
            "an answer after a restart",
            SONNET,
            &[Declined, Declined, Restart, Answers, Declined, Declined],
            false,
        ),
    ];
    for (row, model, all, is_over) in rows {
        let mut two = Two::new("c8t26", model, model);
        let mut run = two.rig.begin();
        let mut caller = two.caller(&run);
        for (n, does) in all.iter().enumerate() {
            let one = q(&format!("d{n}"));
            match does {
                Declined => {
                    two.next(100, declined(100, 5));
                    assert_eq!(ask(&mut caller, &one).await, Asked::Declined, "{row}, {n}");
                }
                Answers => {
                    two.next(100, fine(100, 5));
                    assert!(good(&ask(&mut caller, &one).await), "{row}, {n}");
                }
                Restart => {
                    drop(caller);
                    drop(run);
                    two.rig.reopen();
                    run = two.rig.begin();
                    assert!(run.resumed(), "{row}");
                    caller = two.caller(&run);
                }
                To(model) => two.switch.to(model, model),
                Limited => {
                    two.next(100, cl::limited().headers(&[("retry-after", "5")]));
                }
            }
        }
        let before = two.cl.seen().len();
        let last = q("last");
        if is_over {
            assert_eq!(
                caller.over(),
                Some(Over::Declined),
                "{row}: the note's reason"
            );
            assert_eq!(ask(&mut caller, &last).await, DECLINED, "{row}");
            assert_eq!(two.cl.seen().len(), before, "{row}: not even a count");
        } else {
            two.next(100, fine(100, 5));
            assert!(good(&ask(&mut caller, &last).await), "{row}");
        }
        two.finish();
    }
}

/// The end holds over a restart of the steps and over a switch to the other provider, and is gone the next night.
#[tokio::test(start_paused = true)]
async fn c8_t26_until_the_next_night() {
    let mut two = Two::new("c8t26n", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    for key in ["d1", "d2", "d3"] {
        two.next(100, declined(100, 5));
        assert_eq!(ask(&mut caller, &q(key)).await, Asked::Declined);
    }
    drop(caller);
    drop(run);
    two.rig.reopen();
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    assert_eq!(
        ask(&mut caller, &q("d4")).await,
        DECLINED,
        "after a restart"
    );
    assert_eq!(caller.over(), Some(Over::Declined));
    two.switch.to(HELIUM, HELIUM);
    assert_eq!(ask(&mut caller, &q("d4")).await, DECLINED, "on Gemini");
    assert!(two.rig.tf.all().is_empty());

    tokio::time::advance(Duration::from_hours(24)).await;
    two.rig.tf.answer([A::Ok(1_000, 50)]);
    assert!(good(&ask(&mut caller, &q("d4")).await), "the next night");
    two.switch.to(SONNET, SONNET);
    for key in ["d5", "d6"] {
        two.next(100, declined(100, 5));
        assert_eq!(ask(&mut caller, &q(key)).await, Asked::Declined);
    }
    assert_eq!(caller.over(), None, "it is counted anew");
    two.finish();
}

/// The money or the key is gone: the model steps end at once, with the reason for the note, and Gemini isn't asked instead.
#[tokio::test(start_paused = true)]
async fn c8_t16_t27_what_ends_the_model_steps() {
    let auth = || cl::error(401, "authentication_error", "invalid x-api-key");
    for (row, reply, over) in [
        (
            "limit",
            spend_limit(),
            Over::Credit(CreditCause::SpendLimit),
        ),
        ("cap", capped(), Over::Credit(CreditCause::SpendLimit)),
        ("credit", no_credit(), Over::Credit(CreditCause::Balance)),
        (
            "402",
            cl::error(402, "billing_error", "Pay."),
            Over::Credit(CreditCause::Balance),
        ),
        ("401", auth(), Over::Auth),
        (
            "404",
            cl::error(404, "not_found_error", "model"),
            Over::Model,
        ),
    ] {
        let mut two = Two::new("c8t27", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.next(1_000, fine(1_000, 50));
        assert!(good(&ask(&mut caller, &q("d1")).await));
        two.next(1_000, reply);
        for key in ["d2", "d3"] {
            let asked = ask(&mut caller, &q(key)).await;
            assert_eq!(asked, Asked::Stop(Stop::Over(over)), "{row}: {key}");
        }
        assert_eq!(caller.over(), Some(over), "{row}: the note's reason");
        assert_eq!(two.asked().len(), 2, "{row}: sent once");
        assert_eq!(two.spent(), 1_050, "{row}: a refusal costs nothing");
        drop(caller);
        drop(run);
        two.rig.restart();
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        assert!(
            good(&ask(&mut caller, &q("d1")).await),
            "{row}: it is stored"
        );
        two.next(1_000, fine(1_000, 50));
        assert!(good(&ask(&mut caller, &q("d2")).await), "{row}: it goes on");
        assert!(two.rig.tf.all().is_empty(), "{row}: Gemini was asked");
        two.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t16_claudes_key_was_removed() {
    let two = Two::new("c8t16", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.rig.keys.delete(&claudes()).expect("delete");
    let asked = ask(&mut caller, &q("d1")).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Auth)));
    assert!(two.cl.seen().is_empty() && two.rig.tf.all().is_empty());
    drop(caller);
    let key = KEY.to_owned().into();
    two.rig.keys.set(&claudes(), &key).expect("a key");
    let mut caller = two.caller(&run);
    two.next(100, fine(100, 5));
    assert!(good(&ask(&mut caller, &q("d1")).await), "the key is back");
    two.finish();
}

#[tokio::test(start_paused = true)]
async fn c8_t27_a_busy_claude() {
    let after = |reply: Reply, wait: &str| reply.headers(&[("retry-after", wait)]);
    let rows: [(&str, Vec<Reply>, bool, &[u64]); 6] = [
        ("429, 20 s", vec![after(cl::limited(), "20")], true, &[20]),
        (
            "529, 20 s",
            vec![after(cl::overloaded(), "20")],
            true,
            &[20],
        ),
        ("529 twice", vec![cl::overloaded(); 2], true, &[2, 4]),
        ("529 three times", vec![cl::overloaded(); 3], false, &[2, 4]),
        ("429, 400 s", vec![after(cl::limited(), "400")], false, &[]),
        (
            "529, 400 s",
            vec![after(cl::overloaded(), "400")],
            false,
            &[],
        ),
    ];
    for (row, errors, works, gaps) in rows {
        let two = Two::new("c8t27b", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        for error in errors {
            two.next(1_000, error);
        }
        if works {
            two.next(1_000, fine(1_000, 50));
        }
        let asked = ask(&mut caller, &q("d1")).await;
        if works {
            assert!(good(&asked), "{row}: {asked:?}");
        } else {
            assert_eq!(asked, RETRY, "{row}");
            assert_eq!(caller.over(), None, "{row}: the night isn't over");
        }
        assert_eq!(two.gaps(), gaps, "{row}");
        assert_eq!(two.counts(), two.asked().len(), "{row}: one try, one count");
        assert_eq!(two.spent(), if works { 1_050 } else { 0 }, "{row}");
        two.finish();
    }
}

/// After a wait the model, the yes and the user's presence are looked at anew.
#[tokio::test(start_paused = true)]
async fn c8_t27_what_changes_in_the_wait() {
    let wait = || cl::limited().headers(&[("retry-after", "60")]);
    let two = Two::new("c8t27m", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, wait());
    two.switch.after(30, HELIUM, HELIUM);
    two.rig.tf.answer([A::Ok(1_000, 50)]);
    assert!(good(&ask(&mut caller, &q("d1")).await), "a pick");
    assert_eq!((two.asked().len(), two.rig.tf.requests().len()), (1, 1));
    two.finish();

    for why in [Pause::Provider, Pause::Input, Pause::Off] {
        let two = Two::new("c8t27p", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.next(1_000, wait());
        let since = tokio::time::Instant::now();
        two.rig.checks.say(move |_| {
            if since.elapsed() < Duration::from_secs(30) {
                Ok(())
            } else {
                Err(why)
            }
        });
        let asked = ask(&mut caller, &q("d1")).await;
        assert_eq!(asked, Asked::Stop(Stop::Paused(why)));
        assert_eq!(two.cl.seen().len(), 2, "{why:?}: nothing after the wait");
        two.finish();
    }
}
