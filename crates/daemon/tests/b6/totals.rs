//! `usage.totals`: what each window is told of the limits by itself, and when (T-USE-06, 22, 55 and 61).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::ProviderId;
use svapna_store::Place;

use crate::day::*;
use crate::h::BOTH;
use crate::support::Client;

const QUIET: Duration = Duration::from_millis(300);

/// The next totals, while the daemon's clock goes on in steps of a second.
async fn told(d: &Day, c: &mut Client) -> Value {
    for _ in 0..1_000 {
        d.hand.advance(Duration::from_secs(1));
        if let Some(note) = totals(c, Duration::from_millis(20)).await {
            return note;
        }
    }
    panic!("no totals");
}

/// Nothing is sent within some seconds of the daemon's clock.
#[track_caller]
fn silent(note: Option<&Value>, why: &str) {
    assert!(note.is_none(), "{why}: {note:?}");
}

async fn waits(d: &Day, c: &mut Client, seconds: u64) -> Option<Value> {
    d.hand.advance(Duration::from_secs(seconds));
    totals(c, QUIET).await
}

/// One provider's limits, use and room, which are those of `usage.get` too.
async fn state(c: &mut Client, note: &Value, provider: ProviderId) -> (Value, Value, Value) {
    let (told, asked) = (of(note, provider), of(&get(c).await, provider));
    for part in ["limits", "used", "room"] {
        assert_eq!(told[part], asked[part], "{part}");
    }
    (
        told["limits"].clone(),
        told["used"].clone(),
        told["room"].clone(),
    )
}

fn used(calls: u64, tokens: u64) -> Value {
    json!({ "calls": calls, "tokens": tokens })
}

#[tokio::test]
async fn use61_who_is_named_after_hello() {
    let named = |note: &Value| -> Vec<String> {
        let all = note["providers"].as_array().expect("providers").iter();
        all.map(|one| one["provider"].as_str().expect("a name").to_owned())
            .collect()
    };
    for (config, want) in [
        (None, &["gemini"][..]),
        (Some("[daily_limits]\ngemini_calls = 5\n"), &["gemini"]),
        (
            Some("[daily_limits]\nclaude_calls = 5\n"),
            &["gemini", "claude"],
        ),
        (
            Some("[daily_limits]\nclaude_tokens = 0\n"),
            &["gemini", "claude"],
        ),
        (Some("daily_limits = 5\n"), &["gemini", "claude"]),
        (Some("[models\n"), &["gemini", "claude"]),
    ] {
        let d = Day::with_keys("use61n", config, &[]);
        let mut c = d.client().await;
        let note = next(&mut c).await;
        assert_eq!(named(&note), want, "{config:?}");
        for provider in BOTH {
            if want.contains(&provider.as_str()) {
                let (_, count, _) = state(&mut c, &note, provider).await;
                assert_eq!(count, used(0, 0), "{config:?}");
            }
        }
    }
}

/// Each change is sent within a second, with and without a limit.
#[tokio::test]
async fn use61_every_change_is_sent() {
    for provider in BOTH {
        for calls in [None, Some(50)] {
            let d = Day::new("use61", None);
            let mut c = d.client().await;
            next(&mut c).await;
            let store = d.store();
            d.used(provider, "wake", 1, 0);
            assert_eq!(state_of(&d, &mut c, provider).await.1, used(1, 0), "a row");
            if calls.is_some() {
                limit(&mut c, provider, calls, None).await;
                let (limits, ..) = state_of(&d, &mut c, provider).await;
                assert_eq!(limits, json!({ "calls": 50, "damaged": [] }));
            }
            let (place, pass) = store.take_place(provider.into()).expect("room");
            assert_eq!(state_of(&d, &mut c, provider).await.1, used(2, 0), "taken");
            drop((place, pass));
            assert_eq!(
                state_of(&d, &mut c, provider).await.1,
                used(1, 0),
                "handed back"
            );
            let (place, pass) = store.take_place(provider.into()).expect("room");
            pass.mark_sent();
            assert_eq!(state_of(&d, &mut c, provider).await.1, used(2, 0), "sent");
            store
                .record_placed_call(&row(provider, "wake", 1, 700), place)
                .expect("a row");
            assert_eq!(
                state_of(&d, &mut c, provider).await.1,
                used(2, 700),
                "its row"
            );

            silent(waits(&d, &mut c, 2).await.as_ref(), "nothing changed");
            get(&mut c).await;
            c.call("dream.now", json!({})).await;
            silent(waits(&d, &mut c, 2).await.as_ref(), "only looked at");
            let refused = set(&mut c, &[change(provider, "calls", 0)]).await;
            assert!(refused.get("error").is_some(), "{refused}");
            silent(waits(&d, &mut c, 2).await.as_ref(), "nothing was saved");
            limit(&mut c, provider, Some(1), None).await;
            let (_, count, room) = state_of(&d, &mut c, provider).await;
            assert_eq!((count, room), (used(2, 700), json!("reached")));
            limit(&mut c, provider, None, None).await;
            let (limits, _, room) = state_of(&d, &mut c, provider).await;
            assert_eq!((limits, room), (json!({ "damaged": [] }), json!("open")));
        }
    }
}

/// The last of the totals that come now.
async fn state_of(d: &Day, c: &mut Client, provider: ProviderId) -> (Value, Value, Value) {
    let mut note = told(d, c).await;
    while let Some(newer) = waits(d, c, 1).await {
        note = newer;
    }
    state(c, &note, provider).await
}

/// `room` is what the check would answer, calls under way included.
#[tokio::test]
async fn use61_the_room() {
    for provider in BOTH {
        let d = Day::new("use61r", None);
        let mut c = d.client().await;
        let store = d.store();
        limit(&mut c, provider, Some(5), None).await;
        d.used(provider, "wake", 4, 0);
        assert_eq!(state_of(&d, &mut c, provider).await.2, "open", "4 of 5");
        let last: (Place, _) = store.take_place(provider.into()).expect("the last one");
        let (_, count, room) = state_of(&d, &mut c, provider).await;
        assert_eq!(
            (count, room),
            (used(5, 0), json!("reached")),
            "one under way"
        );
        drop(last);
        assert_eq!(
            state_of(&d, &mut c, provider).await.2,
            "open",
            "it sent nothing"
        );
        for (more, count) in [(1, 5), (2, 7)] {
            d.used(provider, "wake", more, 0);
            let (_, all, room) = state_of(&d, &mut c, provider).await;
            assert_eq!((all, room), (used(count, 0), json!("reached")));
        }
    }
}

/// T-USE-55: a burst gives one message a second at most, and the last one has the last numbers.
#[tokio::test]
async fn use55_a_burst() {
    let d = Day::new("use55", None);
    let mut c = d.client().await;
    next(&mut c).await;
    waits(&d, &mut c, 1).await;
    for _ in 0..50 {
        d.used(ProviderId::Gemini, "wake", 1, 10);
    }
    let first = next(&mut c).await;
    let too_soon = totals(&mut c, QUIET).await;
    silent(too_soon.as_ref(), "within the same second");
    if of(&first, ProviderId::Gemini)["used"] != used(50, 500) {
        let last = told(&d, &mut c).await;
        assert_eq!(of(&last, ProviderId::Gemini)["used"], used(50, 500));
    }
    for _ in 0..3 {
        let again = waits(&d, &mut c, 1).await;
        let is_new =
            again.is_some_and(|note| of(&note, ProviderId::Gemini)["used"] != used(50, 500));
        assert!(!is_new, "after the last");
    }
}

/// T-USE-06, 55 and 61: midnight, a clock set forward and a night asleep are seen within an hour, once, without a call.
#[tokio::test]
async fn use61_a_new_day_by_itself() {
    const HALF: i64 = 1_800;
    for provider in BOTH {
        let d = Day::new("use61m", None);
        let mut c = d.client().await;
        limit(&mut c, provider, Some(1), None).await;
        d.used(provider, "wake", 1, 10);
        assert_eq!(state_of(&d, &mut c, provider).await.2, "reached");
        d.wall.at(14 * 3_600 - HALF);
        silent(waits(&d, &mut c, 3_601).await.as_ref(), "the same day");
        d.wall.at(14 * 3_600 + HALF);
        let early = waits(&d, &mut c, 60).await;
        assert!(early.is_none_or(|note| note["day"] == "2027-01-06"));
        d.hand.advance(Duration::from_hours(1));
        let note = next(&mut c).await;
        assert_eq!(note["day"], "2027-01-06");
        let (_, count, room) = state(&mut c, &note, provider).await;
        assert_eq!((count, room), (used(0, 0), json!("open")));
        silent(waits(&d, &mut c, 3_601).await.as_ref(), "only once");
    }
}

/// T-USE-22: a meter that can't be read is tried again by itself while a window is there, and the room is told once it can.
#[tokio::test]
async fn use22_the_meter_comes_back() {
    for provider in BOTH {
        let d = Day::new("use22", None);
        let mut c = d.client().await;
        limit(&mut c, provider, Some(5), None).await;
        d.used(provider, "wake", 2, 20);
        d.used(provider, "wake", 1, 10);
        drop(c);
        let meter = d.home().join("usage").join("meter").join("2027-01.jsonl");
        let good = std::fs::read_to_string(&meter).expect("the rows");
        let d = spoiled(d, &format!("{{broken\n{good}")).await;
        let mut c = d.client().await;
        let page = get(&mut c).await;
        for who in BOTH {
            let one = of(&page, who);
            let is_limited = who == provider;
            assert_eq!(one["room"], if is_limited { "unreadable" } else { "open" });
            for gone in ["used", "notRecorded", "periods"] {
                assert!(one.get(gone).is_none(), "{gone}: {one}");
            }
        }
        let note = of(&next(&mut c).await, provider);
        assert_eq!(note["room"], "unreadable");
        assert!(note.get("used").is_none(), "{note}");
        while totals(&mut c, QUIET).await.is_some() {}
        for _ in 0..3 {
            silent(tries(&d, &mut c).await.as_ref(), "it can't be read yet");
        }
        std::fs::write(&meter, &good).expect("repaired");
        d.wall.pass(5);
        let back = told(&d, &mut c).await;
        let (limits, count, room) = state(&mut c, &back, provider).await;
        assert_eq!(limits["calls"], 5);
        assert_eq!((count, room), (used(3, 30), json!("open")));
        silent(tries(&d, &mut c).await.as_ref(), "only once");
    }
}

/// Some seconds pass on both clocks.
async fn tries(d: &Day, c: &mut Client) -> Option<Value> {
    d.wall.pass(5);
    for _ in 0..12 {
        d.hand.advance(Duration::from_secs(1));
        if let Some(note) = totals(c, Duration::from_millis(50)).await {
            return Some(note);
        }
    }
    None
}

/// The daemon starts on a meter that can't be read, and has no totals to fall back on.
pub async fn spoiled(d: Day, meter: &str) -> Day {
    let config = d.config();
    let Day { t, wall, hand } = d;
    let how = how(config, &wall, &hand);
    let t = t
        .restart_after(&how, |home| {
            let usage = home.join("usage");
            std::fs::write(usage.join("meter").join("2027-01.jsonl"), meter).expect("the meter");
            for provider in BOTH {
                let _ = std::fs::remove_file(usage.join(format!("{}.json", provider.as_str())));
            }
        })
        .await;
    Day { t, wall, hand }
}
