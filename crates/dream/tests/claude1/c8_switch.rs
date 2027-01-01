//! A switch between the providers in the middle of a night, with and without the yes, and the arguing side on another provider (T-C8-11 to 15, 28).

use std::collections::BTreeSet;
use std::time::Duration;

use svapna_dream::across::{Compared, Trait, compare};
use svapna_dream::{Asked, EndReason, Over, Pause, Stop};
use svapna_provider::KeyStore as _;

use crate::both::*;
use crate::cl::{self, MESSAGES, OPUS, Reply, SONNET, Step};
use crate::formats::known;
use crate::rig::{N22, Q, entry, good};
use crate::tf::{A, DAY};

const NO_YES: Asked = Asked::Stop(Stop::Paused(Pause::Provider));

/// Each question goes to the model of its moment, a stored answer is never asked for again, and both share one sum.
#[tokio::test(start_paused = true)]
async fn c8_t11_a_switch_between_any_two_questions() {
    for first in [SONNET, HELIUM] {
        let two = Two::new("c8t11", first, first);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        let mut on_claude = first == SONNET;
        for n in 0..6 {
            if on_claude {
                two.next(1_000, fine(1_000, 100));
            } else {
                two.rig.tf.answer([A::Ok(1_000, 100)]);
            }
            for _ in 0..2 {
                let asked = ask(&mut caller, &q(&format!("d{n}"))).await;
                assert!(good(&asked), "{first}, {n}: {asked:?}");
                on_claude = !on_claude;
                let to = if on_claude { SONNET } else { HELIUM };
                two.switch.to(to, to);
            }
            on_claude = !on_claude;
            let to = if on_claude { SONNET } else { HELIUM };
            two.switch.to(to, to);
            assert_eq!(two.spent(), (n + 1) * 1_100, "one sum for both");
        }
        let asked = (two.asked().len(), two.rig.tf.requests().len());
        assert_eq!(asked, (3, 3), "{first}: each question once");
        two.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t11_a_running_question_ends_where_it_began() {
    let two = Two::new("c8t11r", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, Reply::After(20, Box::new(fine(1_000, 100))));
    two.switch.after(10, HELIUM, HELIUM);
    assert!(good(&ask(&mut caller, &q("d1")).await));
    two.rig.tf.answer([A::After(
        Duration::from_secs(20),
        Box::new(A::Ok(1_000, 100)),
    )]);
    two.switch.after(10, SONNET, SONNET);
    assert!(good(&ask(&mut caller, &q("d2")).await));
    assert_eq!((two.asked().len(), two.rig.tf.requests().len()), (1, 1));
    assert_eq!(two.spent(), 2_200);
    two.finish();
}

/// A pick during the free count: the question itself goes to the new model, counted there.
#[tokio::test(start_paused = true)]
async fn c8_t11_a_switch_while_the_count_runs() {
    let two = Two::new("c8t11c", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.cl.push(Reply::After(20, Box::new(cl::counted(1_000))));
    two.switch.after(10, HELIUM, HELIUM);
    two.rig.tf.answer([A::Ok(1_000, 100)]);
    assert!(good(&ask(&mut caller, &q("d1")).await));
    assert_eq!((two.counts(), two.asked().len()), (1, 0));
    assert_eq!(two.rig.tf.requests().len(), 1);
    two.finish();
}

/// Without the yes not even a count leaves, for either provider, whichever way the switch goes.
#[tokio::test(start_paused = true)]
async fn c8_t12_no_yes_and_nothing_leaves() {
    for (from, to) in [(HELIUM, SONNET), (SONNET, HELIUM), (HELIUM, OPUS)] {
        let two = Two::new("c8t12", from, from);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.rig.checks.not_agreed(to);
        if from == SONNET {
            two.next(1_000, fine(1_000, 100));
        } else {
            two.rig.tf.answer([A::Ok(1_000, 100)]);
        }
        assert!(good(&ask(&mut caller, &q("d1")).await), "{from}");
        let before = (two.cl.seen().len(), two.rig.tf.all().len());
        two.switch.to(to, to);
        for one in [q("d2"), Q::read("r1", 10, 100), Q::skeptic("s1", 10, 100)] {
            assert_eq!(ask(&mut caller, &one).await, NO_YES, "{to}: {}", one.key);
        }
        assert!(
            good(&ask(&mut caller, &q("d1")).await),
            "{to}: it is stored"
        );
        let after = (two.cl.seen().len(), two.rig.tf.all().len());
        assert_eq!(after, before, "{from} to {to}");
        two.rig.checks.clear();
        if to == HELIUM {
            two.rig.tf.answer([A::Ok(1_000, 100)]);
        } else {
            two.next(1_000, fine(1_000, 100));
        }
        assert!(
            good(&ask(&mut caller, &q("d2")).await),
            "{to}: after the yes"
        );
        two.finish();
    }
}

/// The yes goes away while the count runs: the question isn't sent.
#[tokio::test(start_paused = true)]
async fn c8_t12_the_yes_is_looked_at_again_after_the_count() {
    let two = Two::new("c8t12c", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.cl.push(Reply::After(20, Box::new(cl::counted(1_000))));
    let since = tokio::time::Instant::now();
    two.rig.checks.say(move |_| {
        let is_early = since.elapsed() < Duration::from_secs(10);
        is_early.then_some(()).ok_or(Pause::Provider)
    });
    assert_eq!(ask(&mut caller, &q("d1")).await, NO_YES);
    assert_eq!((two.counts(), two.asked().len(), two.spent()), (1, 0, 0));
    two.finish();
}

/// One bad answer on each provider is two: no third try tonight, and none after a restart.
#[tokio::test(start_paused = true)]
async fn c8_t13_a_bad_answer_on_each_side_of_a_switch() {
    let mut two = Two::new("c8t13", HELIUM, HELIUM);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    // TF reads a question's size and name out of its words.
    let all = [1, 2].map(|n| Trait {
        text: "Wants tokens=1000 key=c1 answers.".to_owned(),
        ..known(n)
    });
    let none = BTreeSet::new();
    two.rig.tf.answer([A::After(
        Duration::from_secs(20),
        Box::new(A::Useless(1_000, 100)),
    )]);
    two.switch.after(10, SONNET, SONNET);
    two.next(1_000, fine(1_000, 100));
    let end = compare(&mut caller, &all, &none).await;
    assert_eq!(end.expect("a comparison"), Compared::Failed);
    assert_eq!((two.asked().len(), two.rig.tf.requests().len()), (1, 1));
    drop(caller);
    drop(run);
    two.rig.restart();
    let run = two.rig.begin();
    assert!(run.resumed());
    let mut caller = two.caller(&run);
    let end = compare(&mut caller, &all, &none).await;
    assert_eq!(end.expect("a comparison"), Compared::Failed);
    assert_eq!((two.asked().len(), two.rig.tf.requests().len()), (1, 1));
    two.finish();
}

/// The room is looked at for each question: one that counts more on the new model and no longer fits isn't sent.
#[tokio::test(start_paused = true)]
async fn c8_t14_a_question_that_no_longer_fits() {
    let mut two = Two::new("c8t14", HELIUM, HELIUM);
    two.rig.cap = 22_000;
    two.switch.cap(22_000);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    let [advocate, validator] =
        [("a1", 3_000), ("v1", 6_000)].map(|(key, input)| Q::debate(key, input, 8_000));
    two.rig.tf.answer([A::Ok(3_000, 4_000)]);
    assert!(good(&ask(&mut caller, &advocate).await));
    let is_room = caller.fits(svapna_dream::Phase::Debate, &[14_000]);
    assert!(is_room.expect("fits"), "it would fit as Gemini counts");
    two.switch.to(SONNET, SONNET);
    two.cl.push(cl::counted(8_000));
    let asked = ask(&mut caller, &validator).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Budget)));
    assert_eq!((two.asked().len(), two.spent()), (0, 7_000));
    assert!(good(&ask(&mut caller, &advocate).await), "it is stored");
    two.finish();
}

/// svapna ends while a question is out: only that one is asked again, by the model of now, and its first try counts in full.
#[tokio::test(start_paused = true)]
async fn c8_t15_killed_in_the_middle() {
    let half = cl::stream(&cl::events(&[cl::text("fine")], "end_turn")[..3]);
    let rows = [
        ("in the count", vec![Reply::Silent], 0),
        ("sent", vec![cl::counted(1_000), Reply::Silent], 3_000),
        (
            "in the answer",
            vec![cl::counted(1_000), half.then([Step::Stall])],
            3_000,
        ),
    ];
    for (row, replies, cost) in rows {
        for to in [SONNET, HELIUM] {
            let mut two = Two::new("c8t15", SONNET, SONNET);
            let run = two.rig.begin();
            let mut caller = two.caller(&run);
            two.next(1_000, fine(1_000, 100));
            assert!(good(&ask(&mut caller, &q("d1")).await));
            replies.iter().cloned().for_each(|reply| two.cl.push(reply));
            let one = q("d2");
            let asking = ask(&mut caller, &one);
            let cut = tokio::time::timeout(Duration::from_secs(5), asking).await;
            assert!(cut.is_err(), "{row}: {cut:?}");
            drop(caller);
            drop(run);
            two.rig.restart();
            assert_eq!(
                two.spent(),
                1_100 + cost,
                "{row}: what was set aside counts"
            );
            two.switch.to(to, to);
            let run = two.rig.begin();
            assert!(run.resumed(), "{row}");
            let mut caller = two.caller(&run);
            let before = two.cl.seen().len();
            assert!(good(&ask(&mut caller, &q("d1")).await), "{row}");
            assert_eq!(two.cl.seen().len(), before, "{row}: d1 is stored");
            if to == SONNET {
                two.next(1_000, fine(1_000, 100));
            } else {
                two.rig.tf.answer([A::Ok(1_000, 100)]);
            }
            assert!(good(&ask(&mut caller, &one).await), "{row}, {to}");
            assert!(good(&ask(&mut caller, &one).await), "{row}, {to}: stored");
            assert_eq!(two.spent(), 2_200 + cost, "{row}, {to}");
            two.finish();
        }
    }
}

fn skeptic(n: u64) -> Q {
    Q::skeptic(&format!("s{n}"), 1_000, 2_000)
}

/// The arguing side's provider isn't in the yes: the dream model argues, and that provider gets nothing.
#[tokio::test(start_paused = true)]
async fn c8_t28_the_arguing_side_without_a_yes() {
    for (dream, other) in [(SONNET, HELIUM), (HELIUM, SONNET)] {
        let two = Two::new("c8t28", dream, other);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.rig.checks.not_agreed(other);
        for one in [skeptic(1), q("d1"), skeptic(2)] {
            if dream == SONNET {
                two.next(1_000, fine(1_000, 100));
            } else {
                two.rig.tf.answer([A::Ok(1_000, 100)]);
            }
            let asked = ask(&mut caller, &one).await;
            assert!(good(&asked), "{dream}, {}: {asked:?}", one.key);
        }
        assert!(
            two.rig.standing.skeptic_replaced(run.id()),
            "the note says so"
        );
        if dream == SONNET {
            assert!(two.rig.tf.all().is_empty(), "not even a count");
        } else {
            assert!(two.cl.seen().is_empty(), "not even a count");
        }
        two.finish();
    }
}

/// A dream model without a yes waits, whatever the arguing side may do.
#[tokio::test(start_paused = true)]
async fn c8_t28_the_dream_model_is_never_replaced() {
    for (dream, other) in [(SONNET, HELIUM), (HELIUM, SONNET)] {
        let two = Two::new("c8t28d", dream, other);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.rig.checks.not_agreed(dream);
        assert_eq!(ask(&mut caller, &q("d1")).await, NO_YES);
        assert!(two.cl.seen().is_empty() && two.rig.tf.all().is_empty());
        assert!(!two.rig.standing.skeptic_replaced(run.id()));
        two.finish();
    }
}

/// Two models of one provider share its yes, and nothing but a missing yes puts the dream model in the skeptic's place.
#[tokio::test(start_paused = true)]
async fn c8_t28_when_the_arguing_side_waits() {
    for (dream, other, why) in [
        (SONNET, OPUS, Pause::Provider),
        (SONNET, HELIUM, Pause::Input),
        (HELIUM, SONNET, Pause::Battery),
    ] {
        let two = Two::new("c8t28w", dream, other);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.rig.checks.pause(why);
        let asked = ask(&mut caller, &skeptic(1)).await;
        assert_eq!(asked, Asked::Stop(Stop::Paused(why)), "{other}");
        assert!(!two.rig.standing.skeptic_replaced(run.id()));
        assert!(two.cl.seen().is_empty() && two.rig.tf.all().is_empty());
        two.finish();
    }
}

/// The arguing side's own provider can't answer: the dream model argues for the rest of the run, and the next run tries it again.
#[tokio::test(start_paused = true)]
async fn c8_t28_the_arguing_side_cannot_be_reached() {
    let two = Two::new("c8t28q", SONNET, HELIUM);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.rig.tf.answer([A::Ok(1_000, 100), DAY]);
    assert!(good(&ask(&mut caller, &skeptic(1)).await), "on Gemini");
    for n in [2, 3] {
        two.next(1_000, fine(1_000, 100));
        assert!(good(&ask(&mut caller, &skeptic(n)).await), "{n} on Claude");
    }
    assert_eq!((two.rig.tf.requests().len(), two.asked().len()), (2, 2));
    assert!(two.rig.standing.skeptic_replaced(run.id()));
    assert_eq!(caller.over(), None, "the dream goes on");
    drop(caller);
    run.drop_run(EndReason::Cancelled).expect("drop");
    drop(run);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.rig.tf.answer([A::Ok(1_000, 100)]);
    assert!(good(&ask(&mut caller, &skeptic(4)).await), "the next run");
    assert_eq!(two.rig.tf.requests().len(), 3);
    two.finish();

    let two = Two::new("c8t28k", SONNET, HELIUM);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.rig.keys.delete(&entry()).expect("delete");
    two.next(1_000, fine(1_000, 100));
    assert!(good(&ask(&mut caller, &skeptic(1)).await), "no Gemini key");
    assert!(two.rig.tf.all().is_empty());
    two.finish();

    let two = Two::new("c8t28c", HELIUM, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    let gone = cl::error(402, "billing_error", "Your credit balance is too low.");
    two.next(1_000, gone);
    two.rig.tf.answer([A::Ok(1_000, 100)]);
    assert!(
        good(&ask(&mut caller, &skeptic(1)).await),
        "no credit on Claude"
    );
    assert_eq!(caller.over(), None);
    two.finish();
}

/// Each role's words go only to its own provider when both are in the yes.
#[tokio::test(start_paused = true)]
async fn c8_t05_two_models_each_on_its_own_provider() {
    for (dream, other) in [(SONNET, HELIUM), (HELIUM, SONNET)] {
        let two = Two::new("c8t05", dream, other);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        for one in [q("d1"), skeptic(1), q("d2")] {
            if (dream == SONNET) == one.key.starts_with('d') {
                two.next(1_000, fine(1_000, 100));
            } else {
                two.rig.tf.answer([A::Ok(1_000, 100)]);
            }
            assert!(good(&ask(&mut caller, &one).await), "{dream}, {}", one.key);
        }
        for seen in two.cl.seen() {
            let is_own = seen.text().contains("key=d") == (dream == SONNET);
            assert!(is_own, "{dream}: {}", seen.text());
        }
        for seen in two.rig.tf.all() {
            let text = String::from_utf8_lossy(&seen.body).into_owned();
            assert_eq!(text.contains("key=d"), dream == HELIUM, "{text}");
        }
        let rows = two.rig.meter();
        let roles: Vec<(&str, &str)> = rows
            .iter()
            .map(|row| {
                let word = |name: &str| row[name].as_str().expect("a word");
                (word("role"), word("model"))
            })
            .collect();
        assert_eq!(
            roles,
            [("dream", dream), ("dreamSkeptic", other), ("dream", dream)]
        );
        assert_eq!(two.rig.spent(N22), 3_300);
        assert!(!two.rig.standing.skeptic_replaced(run.id()));
        two.finish();
    }
}

/// A declined skeptic isn't asked for again on the dream model.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_skeptic_is_not_replaced() {
    let two = Two::new("c8t25s", HELIUM, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, declined(1_000, 5));
    assert_eq!(ask(&mut caller, &skeptic(1)).await, Asked::Declined);
    let asked = two
        .cl
        .seen()
        .iter()
        .filter(|seen| seen.path == MESSAGES)
        .count();
    assert_eq!((asked, two.rig.tf.all().len()), (1, 0));
    assert!(!two.rig.standing.skeptic_replaced(run.id()));
    two.finish();
}
