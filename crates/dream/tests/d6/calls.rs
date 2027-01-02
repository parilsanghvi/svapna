//! T-D6-38: what a dream request looks like and how long it may take; the pause check around the count; the diagnostics line.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::{Asked, Pause, Stop};

use crate::lab::MARK;
use crate::rig::*;
use crate::tf::*;

const SHORT: [&str; 5] = ["r1", "g1", "a1", "s1", "v1"];

fn after(wait: Duration) -> A {
    A::After(wait, Box::new(A::Ok(3_000, 4_000)))
}

#[tokio::test(start_paused = true)]
async fn t38_the_request() {
    let rig = Rig::new("t38");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &SHORT).await;
    let all = rig.tf.all();
    assert_eq!(
        (all.len(), rig.tf.counts()),
        (10, 5),
        "one HTTP request per call"
    );
    let reserved = [34_000, 12_000, 11_000, 12_500, 14_000];
    let lines = rig.lines(&run);
    for (n, (sent, key)) in rig.tf.requests().iter().zip(SHORT).enumerate() {
        let body: Value = serde_json::from_slice(&sent.body).expect("json");
        let (q, _) = call(key);
        assert_eq!(body["serviceTier"], "flex", "{key}");
        let text = String::from_utf8_lossy(&sent.body);
        assert_eq!(text.matches("\"serviceTier\"").count(), 1, "{key}");
        assert_eq!(body["cacheControl"], json!({ "mode": "OFF" }), "{key}");
        let config = json!({
            "maxOutputTokens": q.limit, "thinkingConfig": { "thinkingLevel": "medium" }
        });
        assert_eq!(body["generationConfig"], config, "{key}");
        let sent = u64::from(q.limit) + word_tokens(&q.text);
        assert_eq!(
            (sent, &lines[2 * n].1["reserved"]),
            (reserved[n], &json!(sent)),
            "{key}"
        );
    }
    for count in all.iter().filter(|seen| seen.count) {
        let text = String::from_utf8_lossy(&count.body);
        for never in [
            "serviceTier",
            "generationConfig",
            "maxOutputTokens",
            "cacheControl",
        ] {
            assert!(!text.contains(never), "a count holds {never}");
        }
    }
    rig.finish();
}

fn word_tokens(text: &str) -> u64 {
    let number = text.split_once("tokens=").expect("tokens").1;
    number
        .split(' ')
        .next()
        .expect("a number")
        .parse()
        .expect("a number")
}

/// How one answer to a first call ends, and after how long; at the standard tier if flex isn't offered.
async fn waits(flex: bool, answer: A) -> (bool, Duration, u64) {
    let rig = Rig::new("t38wait");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    if !flex {
        assert!(good(&rig.with(&mut caller, "a1", [BAD, A::Ok(0, 0)]).await));
    }
    let checks = rig.checks.clone();
    rig.tf.at_request(move || checks.pause(Pause::Task));
    let begun = rig.wall.elapsed();
    let asked = rig.with(&mut caller, "a2", [answer]).await;
    let took = rig.wall.elapsed().saturating_sub(begun);
    assert_eq!(rig.tf.requests().last().expect("one").flex, flex);
    let out = (good(&asked), took, rig.spent(N22));
    rig.finish();
    out
}

#[tokio::test(start_paused = true)]
async fn t38_how_long_it_may_take() {
    let secs = Duration::from_secs;
    for (flex, limit) in [(true, 900), (false, 300)] {
        let good = waits(flex, after(secs(limit - 1))).await;
        assert_eq!(good, (true, secs(limit - 1), 7_000), "flex {flex}");
        let late = waits(flex, A::Never).await;
        assert_eq!(
            late,
            (false, secs(limit), 11_000),
            "flex {flex}: counted in full"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t42_the_check_is_asked_again_after_the_count() {
    for why in [
        Pause::Input,
        Pause::Task,
        Pause::Battery,
        Pause::Memory,
        Pause::Off,
        Pause::Purge,
    ] {
        let rig = Rig::new("check");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let checks = rig.checks.clone();
        rig.tf.at_count(move || checks.pause(why));
        let paused = Asked::Stop(Stop::Paused(why));
        assert_eq!(
            ask(&mut caller, &call("s1").0).await,
            paused,
            "{why:?}: after the count"
        );
        assert_eq!((rig.tf.all().len(), rig.tf.counts()), (1, 1), "{why:?}");
        assert_eq!(
            ask(&mut caller, &call("r1").0).await,
            paused,
            "{why:?}: before it"
        );
        assert_eq!(rig.tf.all().len(), 1, "{why:?}: not even a count");
        assert_eq!((rig.lines(&run).len(), rig.spent(N22)), (0, 0), "{why:?}");
        rig.checks.clear();
        rig.go(&mut caller, &["s1", "r1"]).await;
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t31_a_call_in_flight_may_finish_and_is_stored() {
    let rig = Rig::new("flight");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let checks = rig.checks.clone();
    rig.tf.at_request(move || checks.pause(Pause::Off));
    rig.go(&mut caller, &["r1"]).await;
    let paused = Asked::Stop(Stop::Paused(Pause::Off));
    assert_eq!(ask(&mut caller, &call("r2").0).await, paused);
    rig.assert_spent("r1", N22, 27_000);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t41_one_diagnostics_line_per_call_and_no_text() {
    let rig = Rig::new("quiet");
    let run = rig.begin();
    listen();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    let answers = [A::Full, A::Never, A::Ok(4_500, 3_500)];
    assert!(good(&rig.with(&mut caller, "s1", answers).await));
    let lines = heard();
    let calls: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("a dream call ended"))
        .collect();
    assert_eq!(calls.len(), 4, "{lines:?}");
    assert!(
        calls[0].contains("role=\"dream\" tier=\"flex\" input=18000 output=9000"),
        "{calls:?}"
    );
    assert!(
        calls[2].contains("role=\"dreamSkeptic\"") && calls[2].contains("ms=900000"),
        "{calls:?}"
    );
    for line in &lines {
        assert!(!line.contains(MARK), "{line}");
    }
    rig.finish();
}
