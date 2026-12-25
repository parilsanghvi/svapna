//! T-D6-36, 42 and 58: the provider's no, other errors in a row, and one call that can never work.

use std::time::Duration;

use svapna_dream::{Asked, Over, Pause, Stop};

use crate::rig::*;
use crate::tf::*;

const OK: A = A::Ok(3_000, 4_000);
const RETRY: Asked = Asked::Stop(Stop::Retry);
const E500: A = A::Fails(500, None);

#[tokio::test(start_paused = true)]
async fn t36_the_provider_says_no() {
    for (answer, over) in [
        (DAY, Over::Quota),
        (A::Status("synthetic-402"), Over::Quota),
        (BAD_KEY, Over::Auth),
        (A::Status("synthetic-401"), Over::Auth),
        (A::Status("synthetic-403"), Over::Auth),
        (NO_MODEL, Over::Model),
    ] {
        let what = format!("{answer:?}");
        let rig = Rig::new("t36");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["r1"]).await;
        let asked = rig.with(&mut caller, "r2", [answer]).await;
        assert_eq!(asked, Asked::Stop(Stop::Over(over)), "{what}");
        assert_eq!(caller.over(), Some(over), "{what}: the note's reason");
        for key in ["r3", "a1"] {
            let asked = ask(&mut caller, &call(key).0).await;
            assert_eq!(asked, Asked::Stop(Stop::Over(over)), "{what}: {key}");
        }
        assert!(
            !caller
                .fits(svapna_dream::Phase::Debate, &DEBATE)
                .expect("fits"),
            "{what}"
        );
        assert_eq!(
            (rig.tf.requests().len(), rig.tf.counts()),
            (2, 2),
            "{what}: sent once"
        );
        assert_eq!(rig.ends(&run).len(), 0, "{what}: the night isn't over");
        rig.assert_spent(&what, N22, 27_000);
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("the run is over");
        drop(run);
        let run = rig.begin();
        rig.go(&mut rig.caller(&run), &["r2"]).await;
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t36_the_key_was_removed() {
    use svapna_provider::KeyStore as _;
    let rig = Rig::new("t36key");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    rig.keys.delete(&entry()).expect("delete");
    let asked = ask(&mut caller, &call("r2").0).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Auth)));
    assert_eq!(rig.tf.all().len(), 2, "nothing is sent for r2");
    rig.assert_spent("no key", N22, 27_000);
    rig.finish();
}

/// Its name, the answers, whether the last one works, the seconds between the requests, and the cost.
type Row = (&'static str, Vec<A>, bool, Vec<u64>, u64);

#[tokio::test(start_paused = true)]
async fn t42_a_to_g_errors_in_a_row() {
    let day = "2026-12-22T16:35:00.000Z";
    let rows: [Row; 7] = [
        ("a", vec![E500, OK], true, vec![2], 7_000),
        ("b", vec![E500, E500, OK], true, vec![2, 4], 7_000),
        ("c", vec![E500, E500, E500], false, vec![2, 4], 0),
        (
            "d",
            vec![A::Never, A::Never, A::Never],
            false,
            vec![902, 904],
            33_000,
        ),
        ("e", vec![A::Minute("45s"), OK], true, vec![45], 7_000),
        (
            "e, at the limit",
            vec![A::Minute("300s"), OK],
            true,
            vec![300],
            7_000,
        ),
        ("f", vec![A::Minute("301s")], false, vec![], 0),
    ];
    for (row, answers, works, waits, cost) in rows {
        let rig = Rig::at("t42", day, 1.0);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let sent = answers.len();
        let asked = rig.with(&mut caller, "a1", answers).await;
        if works {
            assert!(good(&asked), "{row}: {asked:?}");
        } else {
            assert_eq!(asked, RETRY, "{row}");
            assert_eq!(caller.over(), None, "{row}: the night isn't over");
        }
        assert_eq!(rig.tf.gaps(), waits, "{row}");
        assert_eq!(rig.tf.counts(), sent, "{row}: a count before each");
        rig.assert_spent(row, N22, cost);
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t42_the_delay_of_a_5xx_counts_too() {
    let rig = Rig::at("t42delay", TUE_2205, 1.0);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig
        .with(&mut caller, "a1", [A::Fails(500, Some("45s")), OK])
        .await;
    assert!(good(&asked), "{asked:?}");
    assert_eq!(
        rig.tf.gaps(),
        [45],
        "P1.3 V5: a delay in a 5xx body is honoured"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_a_long_delay_of_a_5xx_stops_at_once() {
    let rig = Rig::at("t42long", TUE_2205, 1.0);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.tf.wild(|_| OK);
    let asked = rig
        .with(&mut caller, "a1", [A::Fails(500, Some("301s"))])
        .await;
    assert_eq!(asked, RETRY);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_g_an_answer_ends_the_row() {
    let rig = Rig::new("t42g");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    for key in ["a1", "a2", "a3"] {
        assert!(good(&rig.with(&mut caller, key, [E500, OK]).await), "{key}");
    }
    let asked = rig
        .with(&mut caller, "a4", [E500, E500, A::Useless(3_000, 10)])
        .await;
    assert_eq!(asked, Asked::Bad);
    let asked = rig.with(&mut caller, "a4", [E500, E500, OK]).await;
    assert!(
        good(&asked),
        "a whole answer the step can't use ends it too: {asked:?}"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_the_row_goes_on_over_two_questions() {
    let rig = Rig::new("t42two");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.tf.at_request({
        let checks = rig.checks.clone();
        move || checks.pause(Pause::Task)
    });
    let asked = rig.with(&mut caller, "a1", [E500]).await;
    assert_eq!(asked, Asked::Stop(Stop::Paused(Pause::Task)));
    rig.checks.clear();
    assert_eq!(rig.with(&mut caller, "v1", [E500, E500]).await, RETRY);
    let mut caller = rig.caller(&run);
    let asked = rig
        .with(&mut caller, "v1", [E500, E500, A::Ok(6_000, 5_000)])
        .await;
    assert!(good(&asked), "the next try begins anew: {asked:?}");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_h_refusals_and_errors_that_take_turns() {
    let rig = Rig::at("t42h", TUE_2205, 1.0);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let answers = [A::Full, E500, A::Full, E500, A::Full, E500];
    assert_eq!(rig.with(&mut caller, "a1", answers).await, RETRY);
    let flex: Vec<bool> = rig.tf.requests().iter().map(|seen| seen.flex).collect();
    assert_eq!(flex, [true, true, true, true, true, false]);
    assert_eq!(rig.tf.gaps(), [30, 2, 120, 4, 0]);
    rig.assert_spent("h", N22, 0);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_i_ten_offline_tries_cost_nothing() {
    let rig = Rig::new("t42i");
    let run = rig.begin();
    for hours in [1, 3, 20] {
        rig.tf
            .count([N::Status(500), N::Status(500), N::Status(500)]);
        let mut caller = rig.caller(&run);
        let asked = rig
            .with(&mut caller, "a1", [A::Offline, A::Offline, A::Offline])
            .await;
        assert_eq!(asked, RETRY, "{hours}");
        tokio::time::advance(Duration::from_hours(hours)).await;
    }
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "a1", [A::Offline, OK]).await;
    assert!(good(&asked), "{asked:?}");
    let nights: Vec<String> = rig
        .tf
        .requests()
        .into_iter()
        .map(|seen| seen.night)
        .collect();
    assert_eq!(nights.iter().filter(|night| *night == N22).count(), 9);
    assert_eq!(
        (nights.len(), rig.spent(N22), rig.spent(N23)),
        (11, 0, 7_000)
    );
    assert_eq!(rig.meter().len(), 1, "a connection never made has no row");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_b_a_task_starts_during_the_wait() {
    let rig = Rig::at("t42task", TUE_2205, 1.0);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let wall = rig.wall.clone();
    rig.checks.say(move |_| {
        if wall.elapsed().as_secs() < 4 {
            Ok(())
        } else {
            Err(Pause::Task)
        }
    });
    let asked = rig.with(&mut caller, "a1", [E500, E500]).await;
    assert_eq!(asked, Asked::Stop(Stop::Paused(Pause::Task)));
    assert_eq!(
        rig.tf.all().len(),
        4,
        "neither a third count nor a third request"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t42_d_timeouts_use_the_budget_up() {
    let rig = Rig::new("t42d");
    rig.used(N22, 0, 128_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "a1", [A::Never, A::Never]).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Budget)));
    assert_eq!((rig.tf.requests().len(), rig.spent(N22)), (2, 150_000));
    assert_eq!(rig.ends(&run), [N22]);
    rig.finish();
}

/// What each call of T-D6-58 is answered, in order, and how the step takes it.
async fn bad_row(row: &str, calls: &[(&str, bool)], requests: usize, spent: u64) {
    let rig = Rig::new("t58");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    for (key, works) in calls {
        if *works {
            rig.go(&mut caller, &[key]).await;
        } else {
            let asked = rig.with(&mut caller, key, [BAD, BAD]).await;
            assert_eq!(asked, Asked::Failed, "{row}: {key}");
        }
    }
    assert_eq!(rig.tf.requests().len(), requests, "{row}");
    rig.assert_spent(row, N22, spent);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t58_a_d_e_one_bad_call_is_the_steps() {
    const DEBATE_1: [(&str, bool); 3] = [("a1", true), ("s1", true), ("v1", true)];
    let rest = |first: &[(&'static str, bool)]| [first, &DEBATE_1].concat();
    let a = rest(&[("r1", true), ("r2", false), ("r3", true), ("g1", true)]);
    bad_row("a", &a, 8, 82_000).await;
    let d = [
        ("r1", true),
        ("r2", false),
        ("r2", false),
        ("r3", true),
        ("g1", true),
    ];
    bad_row("d", &rest(&d), 10, 82_000).await;
    let e = rest(&[("r1", true), ("r2", false), ("r3", true), ("g1", false)]);
    bad_row("e", &e, 9, 77_000).await;
}

#[tokio::test(start_paused = true)]
async fn t58_b_too_large_by_its_count() {
    let rig = Rig::new("t58b");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    rig.tf.count([N::Is(TPM + 1)]);
    assert_eq!(ask(&mut caller, &call("r2").0).await, Asked::Failed);
    rig.go(&mut caller, &["r3", "g1", "a1", "s1", "v1"]).await;
    let requests = rig.tf.requests();
    assert_eq!(requests.len(), 6);
    assert!(
        requests.iter().all(|seen| seen.key != "r2"),
        "r2 is never sent"
    );
    rig.assert_spent("b", N22, 82_000);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t58_c_f_two_different_bad_calls() {
    let rig = Rig::new("t58c");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    assert_eq!(rig.with(&mut caller, "r2", [BAD, BAD]).await, Asked::Failed);
    assert_eq!(rig.with(&mut caller, "r3", [BAD, BAD]).await, RETRY);
    assert_eq!(rig.tf.requests().len(), 5);
    rig.assert_spent("c", N22, 27_000);
    let mut caller = rig.caller(&run);
    assert!(good(&ask(&mut caller, &call("r1").0).await));
    assert_eq!(rig.tf.requests().len(), 5, "r1 isn't paid for again");
    rig.finish();

    let rig = Rig::new("t58f");
    let run = rig.begin();
    for _ in 0..3 {
        let mut caller = rig.caller(&run);
        assert_eq!(rig.with(&mut caller, "r1", [BAD, BAD]).await, Asked::Failed);
        assert_eq!(rig.with(&mut caller, "r2", [BAD, BAD]).await, RETRY);
    }
    assert_eq!(rig.tf.requests().len(), 12);
    rig.assert_spent("f", N22, 0);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t58_a_bad_call_isnt_one_of_three_errors() {
    let rig = Rig::new("t58row");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "a1", [E500, E500, BAD, BAD]).await;
    assert_eq!(asked, Asked::Failed);
    let asked = rig.with(&mut caller, "v1", [A::Ok(6_000, 5_000)]).await;
    assert!(good(&asked), "{asked:?}");
    rig.finish();
}
