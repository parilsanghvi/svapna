//! T-D6-39 to 41: flex refused under load, flex that isn't offered, and the tier that was really used.

use serde_json::{Value, json};
use svapna_dream::{Asked, Pause, Stop};

use crate::rig::*;
use crate::tf::*;

const OK: A = A::Ok(3_000, 4_000);

const PAUSED: Asked = Asked::Stop(Stop::Paused(Pause::Input));

/// Asks debate calls until every answer is used; the tiers asked for and the seconds between the requests.
async fn tiers(rig: &Rig, run: &svapna_dream::Run, answers: &[A]) -> (Vec<bool>, Vec<u64>) {
    let mut caller = rig.caller(run);
    let good_ones = answers
        .iter()
        .filter(|answer| matches!(answer, A::Ok(..)))
        .count();
    let from = rig.tf.requests().len();
    rig.tf.answer(answers.iter().cloned());
    for n in 0..good_ones {
        let q = Q::debate(&format!("a{from}-{n}"), 3_000, 8_000);
        let asked = ask(&mut caller, &q).await;
        assert!(good(&asked), "{asked:?}");
    }
    let flex = rig.tf.requests()[from..]
        .iter()
        .map(|seen| seen.flex)
        .collect();
    let gaps = rig.tf.gaps();
    (flex, gaps[gaps.len() + 1 - answers.len()..].to_vec())
}

/// Its name, the answers, whether each request asks for flex, and the seconds between them.
type Row = (&'static str, Vec<A>, Vec<bool>, Vec<u64>);

#[tokio::test(start_paused = true)]
async fn t39_refused_under_load() {
    let (f, s) = (true, false);
    let full = || A::Full;
    let rows: [Row; 6] = [
        (
            "a",
            vec![full(), full(), OK, OK],
            vec![f, f, f, f],
            vec![30, 120, 0],
        ),
        (
            "b",
            vec![full(), full(), full(), OK, OK],
            vec![f, f, f, s, s],
            vec![30, 120, 0, 0],
        ),
        (
            "c",
            vec![full(), OK, full(), OK, full(), OK],
            vec![f; 6],
            vec![30, 0, 30, 0, 30],
        ),
        (
            "d",
            vec![full(), full(), OK, full(), full(), OK],
            vec![f; 6],
            vec![30, 120, 0, 30, 120],
        ),
        (
            "e",
            vec![full(), A::Full429, full(), OK],
            vec![f, f, f, s],
            vec![30, 120, 0],
        ),
        (
            "f",
            vec![full(), full(), full(), A::Fails(503, None), OK],
            vec![f, f, f, s, s],
            vec![30, 120, 0, 2],
        ),
    ];
    for (row, answers, want, waits) in rows {
        let rig = Rig::at("t39", TUE_2205, 1.0);
        let run = rig.begin();
        assert_eq!(tiers(&rig, &run, &answers).await, (want, waits), "{row}");
        let sent = rig.tf.requests().len();
        assert_eq!(
            rig.tf.counts(),
            sent,
            "{row}: each request is counted again"
        );
        assert_eq!(rig.lines(&run).len(), 2 * sent, "{row}: and reserved again");
        let good_ones = answers
            .iter()
            .filter(|answer| matches!(answer, A::Ok(..)))
            .count();
        rig.assert_spent(row, N22, 7_000 * good_ones as u64);
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t39_standard_is_for_the_rest_of_the_run_only() {
    let rig = Rig::new("t39rest");
    let run = rig.begin();
    tiers(&rig, &run, &[A::Full, A::Full, A::Full, OK]).await;
    let (flex, _) = tiers(&rig, &run, &[OK]).await;
    assert_eq!(flex, [false], "a pause doesn't end the run");
    run.drop_run(svapna_dream::EndReason::Cancelled)
        .expect("drop");
    drop(run);
    let run = rig.begin();
    let (flex, _) = tiers(&rig, &run, &[OK]).await;
    assert_eq!(flex, [true], "the next run");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t39_the_user_comes_back_during_the_wait() {
    let rig = Rig::new("t39back");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let checks = rig.checks.clone();
    let wall = rig.wall.clone();
    checks.say(move |_| {
        if wall.elapsed().as_secs() < 60 {
            Ok(())
        } else {
            Err(Pause::Input)
        }
    });
    let asked = rig.with(&mut caller, "a1", [A::Full, A::Full]).await;
    assert_eq!(asked, PAUSED);
    assert_eq!(
        rig.tf.all().len(),
        4,
        "neither a count nor a request after the wait"
    );
    rig.checks.clear();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["a1"]).await;
    rig.finish();
}

/// The 400 seen live, and two others: only the status counts.
fn other_400s() -> [A; 3] {
    [BAD, A::Fails(400, None), A::Fails(400, Some("5s"))]
}

#[tokio::test(start_paused = true)]
async fn t40_a_flex_isnt_offered() {
    for refused in other_400s() {
        let rig = Rig::new("t40a");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        assert!(good(&rig.with(&mut caller, "a1", [refused, OK]).await));
        assert_eq!(rig.tf.gaps(), [0], "at once");
        rig.go(&mut caller, &["v1", "r1"]).await;
        let want = ["a1 flex", "a1 standard", "v1 standard", "r1 standard"];
        assert_eq!(rig.tf.asked(), want);
        assert_eq!(
            (rig.tf.counts(), rig.lines(&run).len()),
            (4, 8),
            "a reservation each"
        );
        rig.go(&mut caller, &["s1"]).await;
        assert!(
            rig.tf.requests()[4].flex,
            "the skeptic's model has a mark of its own"
        );
        rig.assert_spent("both 400s are free", N22, 53_000);
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("drop");
        drop(run);
        tokio::time::advance(std::time::Duration::from_hours(24)).await;
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["a2"]).await;
        assert!(!rig.tf.requests()[5].flex, "the next night");
        rig.standing.forget_tiers();
        rig.go(&mut caller, &["a3"]).await;
        assert!(rig.tf.requests()[6].flex, "a new key");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t40_a_asked_for_again_after_a_restart_or_with_another_model() {
    for restart in [true, false] {
        let mut rig = Rig::new("t40again");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        assert!(good(&rig.with(&mut caller, "a1", [BAD, OK]).await));
        drop(run);
        if restart {
            rig.restart();
        } else {
            rig.models.dream = "gemini-4-flash".to_owned();
        }
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["a2"]).await;
        assert!(rig.tf.requests()[2].flex, "restart: {restart}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t40_b_c_d_flex_isnt_marked() {
    for (row, answers, bad, keys) in [
        ("b", vec![BAD, BAD], true, vec!["a1 flex", "a1 standard"]),
        (
            "c",
            vec![BAD, A::Fails(500, None), OK],
            false,
            vec!["a1 flex", "a1 standard", "a1 flex"],
        ),
    ] {
        let rig = Rig::new("t40b");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let asked = rig.with(&mut caller, "a1", answers).await;
        assert_eq!(asked == Asked::Failed, bad, "{row}: {asked:?}");
        assert_eq!(good(&asked), !bad, "{row}: {asked:?}");
        assert_eq!(rig.tf.asked(), keys, "{row}");
        rig.go(&mut caller, &["v1"]).await;
        assert!(
            rig.tf.requests().last().expect("one").flex,
            "{row}: the next request"
        );
        rig.finish();
    }
    let rig = Rig::new("t40d");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "a1", [BAD_KEY]).await;
    assert!(matches!(asked, Asked::Stop(Stop::Over(_))), "{asked:?}");
    assert_eq!(rig.tf.asked(), ["a1 flex"]);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t40_the_pause_check_comes_before_the_second_request() {
    let rig = Rig::new("t40pause");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let checks = rig.checks.clone();
    rig.tf.at_request(move || checks.pause(Pause::Input));
    assert_eq!(rig.with(&mut caller, "a1", [BAD]).await, PAUSED);
    assert_eq!(rig.tf.all().len(), 2);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t40_only_the_refused_model_is_marked() {
    let rig = Rig::new("t40mark");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let checks = rig.checks.clone();
    rig.tf.at_request(move || checks.not_agreed(SKEPTIC));
    let asked = rig.with(&mut caller, "s1", [BAD, OK]).await;
    assert!(good(&asked), "{asked:?}");
    rig.go(&mut caller, &["a1"]).await;
    let asked: Vec<_> = rig
        .tf
        .requests()
        .into_iter()
        .map(|seen| (seen.model, seen.flex))
        .collect();
    let want = [(SKEPTIC, true), (DREAM, true), (DREAM, true)];
    assert_eq!(asked, want.map(|(model, flex)| (model.to_owned(), flex)));
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t41_the_tier_that_was_used() {
    let rows = [
        (true, Some("flex"), "flex"),
        (true, Some("standard"), "standard"),
        (true, None, "standard"),
        (true, Some("priority"), "standard"),
        (false, Some("standard"), "standard"),
        (false, None, "standard"),
        (false, Some("flex"), "flex"),
    ];
    for (flex, named, tier) in rows {
        for header in [false, true] {
            let rig = Rig::new("t41");
            let run = rig.begin();
            let mut caller = rig.caller(&run);
            if !flex {
                assert!(good(&rig.with(&mut caller, "a1", [BAD, OK]).await));
            }
            let answer = A::Named(6_000, 5_000, named, header);
            assert!(good(&rig.with(&mut caller, "v1", [answer]).await));
            assert_eq!(rig.tf.requests().last().expect("one").flex, flex);
            let mut row = rig.meter().pop().expect("a row");
            let fields = row.as_object_mut().expect("an object");
            for name in ["id", "at", "v"] {
                assert!(fields.remove(name).is_some(), "{name}");
            }
            let want = json!({
                "provider": "gemini", "model": DREAM, "calls": 1, "attempts": 1,
                "inputTokens": 6_000, "outputTokens": 5_000, "cachedInputTokens": 2_000,
                "tokensComplete": true, "role": "dream", "owner": run.id().as_str(),
                "tier": tier,
            });
            assert_eq!(row, want, "{flex} {named:?} {header}");
            rig.go(&mut caller, &["a2"]).await;
            assert_eq!(
                rig.tf.requests().last().expect("one").flex,
                flex,
                "the next call"
            );
            rig.finish();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t41_rows_of_the_skeptic_and_of_failures() {
    let rig = Rig::new("t41rows");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["s1"]).await;
    let row = &rig.meter()[0];
    assert_eq!(
        (&row["role"], &row["model"]),
        (&json!("dreamSkeptic"), &json!(SKEPTIC))
    );
    let answers = [A::Full, A::Fails(500, None), A::Never, OK];
    assert!(good(&rig.with(&mut caller, "a1", answers).await));
    assert!(good(
        &rig.with(&mut caller, "v1", [A::Offline, A::Ok(6_000, 5_000)])
            .await
    ));
    let rows = rig.meter();
    let tokens = |row: &Value| (row["inputTokens"].clone(), row["tokensComplete"].clone());
    let failed = (Value::Null, json!(false));
    let want = [
        (json!(4_500), json!(true)),
        failed.clone(),
        failed.clone(),
        failed,
        (json!(3_000), json!(true)),
        (json!(6_000), json!(true)),
    ];
    assert_eq!(
        rows.iter().map(tokens).collect::<Vec<_>>(),
        want,
        "offline has none"
    );
    for row in &rows[1..4] {
        assert_eq!(
            (&row["outputTokens"], &row["attempts"]),
            (&Value::Null, &json!(1)),
            "{row}"
        );
        assert!(row.get("chatId").is_none(), "{row}");
    }
    let provider = svapna_store::Provider::Gemini;
    let totals = rig.store.usage_totals(provider).expect("totals");
    let day = totals.for_day(N22, "dream");
    assert_eq!(
        (day.calls, day.input_tokens, day.output_tokens),
        (5, 9_000, 9_000)
    );
    assert_eq!(day.unknown_token_calls, 3);
    rig.finish();
}
