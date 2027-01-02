//! The question and its answer: when it is there, what a yes and a no store, and that nothing is sent without it (T-D10a-08, 09, 10, 14 and 61).

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};

use crate::lab::Home;
use crate::support::{canary_key, say};
use crate::w::*;
use crate::x::*;

const PROGRAM: &str = r"C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe";

/// The user's own file, without an answer.
const OWN: &str =
    "# mine\n[models]   # odd  spaces\ndream = \"gemini-helium\"\n\n[other]\nx = [1,  2]\n";

async fn asks(dd: &mut Dd) -> bool {
    let settings = settings(&mut dd.a).await;
    settings["ask"].as_bool().expect("ask")
}

async fn one_task(dd: &mut Dd) {
    let task = dd.task().await;
    dd.end(task).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t08_the_question_stands_until_it_is_answered() {
    let how = How {
        keyless: true,
        ..with_file(Some(OWN))
    };
    let mut dd = Off::new("t08", "20 09:00").start(&how).await;
    dd.tf.allow(false);
    let mut b = dd.c().await;
    assert!(!asks(&mut dd).await, "a: no key");
    let key = json!({ "provider": "gemini", "key": canary_key() });
    how.locked.store(true, Ordering::SeqCst);
    let r = dd.a.call("provider.setKey", key.clone()).await;
    assert!(r.get("error").is_some(), "b: {r}");
    how.locked.store(false, Ordering::SeqCst);
    assert!(!asks(&mut dd).await, "b: the key store refused it");
    assert_eq!((pushes(&mut dd.a).await, pushes(&mut b).await), (0, 0));

    ok(&mut dd.a, "provider.setKey", key.clone()).await;
    assert!(asks(&mut dd).await, "c");
    assert_eq!(settings(&mut b).await["ask"], true, "c: in B");
    assert_eq!((pushes(&mut dd.a).await, pushes(&mut b).await), (1, 1), "c");
    ok(&mut dd.a, "provider.setKey", key).await;
    assert_eq!(pushes(&mut b).await, 1, "the question was there");
    drop(b);
    one_task(&mut dd).await;
    assert!(asks(&mut dd).await, "d");
    for day in 21..26 {
        dd = dd.restart(&next_start()).await;
        dd.to(&format!("{day} 09:00")).await;
        assert!(asks(&mut dd).await, "e: day {day}");
        assert_eq!(dd.now().await, "notAnswered", "e: day {day}");
    }
    dd.fc.advance(Duration::from_hours(60 * 24));
    dd.settle().await;
    one_task(&mut dd).await;
    let mut dd = dd.restart(&next_start()).await;
    let now = settings(&mut dd.a).await;
    assert_eq!((&now["ask"], &now["enabled"]), (&json!(true), &Value::Null));
    assert_eq!(file(&dd), OWN, "f: nothing is counted");

    let mut b = dd.c().await;
    ok(&mut b, "dream.consent", answer(false, &["gemini"], false)).await;
    assert!(!asks(&mut dd).await, "g: in A");
    assert_eq!(settings(&mut b).await["ask"], false, "g: in B");
    assert_eq!((pushes(&mut dd.a).await, pushes(&mut b).await), (1, 1), "g");
    assert!(file(&dd).contains("enabled = false"), "{}", file(&dd));
    drop(b);
    dd.fc.advance(Duration::from_hours(60 * 24));
    dd.settle().await;
    one_task(&mut dd).await;
    let mut dd = dd.restart(&next_start()).await;
    assert!(!asks(&mut dd).await, "h");
    assert_eq!(dd.now().await, "off", "h");
    assert_eq!(dd.tf.all().len(), 0);
    dd.stop().await;
}

/// T-D10a-08 i and j: a home from before dreams were switched on.
#[tokio::test(flavor = "multi_thread")]
async fn t08_a_home_that_had_svapna_before() {
    let older = How {
        switched_on: Some(false),
        ..with_file(Some(OWN))
    };
    let mut dd = Off::new("t08i", "20 09:00").start(&older).await;
    dd.tf.allow(false);
    for _ in 0..5 {
        one_task(&mut dd).await;
    }
    assert!(!asks(&mut dd).await, "j");
    ok(&mut dd.a, "window.open", json!({})).await;
    dd.fc.advance(Duration::from_hours(24));
    assert!(!asks(&mut dd).await, "j, the next day");
    let mut dd = dd.restart(&next_start()).await;
    assert!(asks(&mut dd).await, "i: at the first start");
    dd.stop().await;
}

/// The lines of `text` without the answer's own.
fn without_answer(text: &str) -> Vec<&str> {
    let own = ["enabled", "agreed", "agreed_at", "keep_awake", "[dreams]"];
    let lines = text.lines().filter(|line| {
        let key = line.split(" =").next().unwrap_or_default();
        !own.contains(&key) && !line.is_empty()
    });
    lines.collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn t09_a_yes_holds_at_once() {
    let off = Off::new("t09a", "22 21:00");
    off.pc.install(PROGRAM);
    let mut dd = off.start(&with_file(Some(OWN))).await;
    dd.tf.allow(false);
    let mut b = dd.c().await;
    assert_eq!(dd.pc.entry(), None);
    let before = pushes(&mut dd.a).await;
    say_yes(&mut dd, &["gemini"]).await;
    let text = file(&dd);
    for line in [
        "enabled = true",
        "agreed = [\"gemini\"]",
        "agreed_at = \"2026-12-22T15:30:00",
        "keep_awake = false",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    assert_eq!(without_answer(&text), without_answer(OWN), "{text}");
    let now = settings(&mut b).await;
    assert_eq!(
        (&now["ask"], &now["enabled"], &now["agreed"]),
        (&json!(false), &json!(true), &json!(["gemini"])),
        "f: in B"
    );
    assert_eq!(
        (pushes(&mut dd.a).await, pushes(&mut b).await),
        (before + 1, 1)
    );
    assert!(dd.pc.entry().is_some(), "the Run value");
    dd.to("22 23:00").await;
    assert_ne!(dd.tf.requests().len(), 0, "the night of a real yes");
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t09_the_last_answer_holds() {
    let off = Off::new("t09b", "22 12:00");
    let mut dd = off.start(&with_file(Some(OWN))).await;
    dd.tf.allow(false);
    let no = answer(false, &["gemini"], false);
    ok(&mut dd.a, "dream.consent", no.clone()).await;
    assert!(file(&dd).contains("enabled = false"));
    assert!(!file(&dd).contains("agreed"), "{}", file(&dd));
    dd.to("23 12:00").await;
    assert_eq!((dd.tf.all().len(), asks(&mut dd).await), (0, false), "b");
    let agreed_at = |dd: &Dd| {
        let text = file(dd);
        let line = text.lines().find(|line| line.starts_with("agreed_at"));
        line.expect("agreed_at").to_owned()
    };
    say_yes(&mut dd, &["gemini"]).await;
    assert_eq!(settings(&mut dd.a).await["enabled"], true, "c");
    let first = agreed_at(&dd);
    assert!(first.contains("2026-12-23T06:30:00"), "{first}");
    dd.pc.types("23 12:00", "23 21:00");
    dd.to("23 13:00").await;
    ok(&mut dd.a, "dream.consent", no).await;
    dd.tf.allow(false);
    set(&mut dd, json!({ "nightlyTokens": 100_000 })).await;
    assert_eq!(settings(&mut dd.a).await["enabled"], false, "d");
    assert_eq!(agreed_at(&dd), first, "neither a no nor a setting moves it");
    dd.to("23 14:00").await;
    say_yes(&mut dd, &["gemini", "other"]).await;
    let second = agreed_at(&dd);
    assert!(second.contains("2026-12-23T08:30:00"), "{second}");
    assert_eq!(
        settings(&mut dd.a).await["agreed"],
        json!(["gemini", "other"])
    );
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t09_an_answer_that_cant_be_stored() {
    let off = Off::new("t09e", "22 12:00");
    let mut dd = off.start(&with_file(Some(OWN))).await;
    dd.tf.allow(false);
    let locked = lock(&dd.off().config_file());
    let yes = answer(true, &["gemini"], true);
    let r = dd.a.call("dream.consent", yes).await;
    assert!(r.get("error").is_some(), "e: {r}");
    drop(locked);
    assert_eq!(file(&dd), OWN, "e");
    let now = settings(&mut dd.a).await;
    assert_eq!((&now["enabled"], &now["ask"]), (&Value::Null, &json!(true)));
    assert_eq!(now["keepAwake"], false, "e");
    dd.to("23 12:00").await;
    assert_eq!(dd.tf.all().len(), 0, "e");

    // A PC in use, or a night could begin before the no.
    dd.pc.types("23 12:00", "23 21:00");
    say_yes(&mut dd, &["gemini"]).await;
    let stored = file(&dd);
    let locked = lock(&dd.off().config_file());
    let no = answer(false, &["gemini"], false);
    let r = dd.a.call("dream.consent", no).await;
    assert!(r.get("error").is_some(), "e2: {r}");
    drop(locked);
    dd.tf.allow(false);
    assert_eq!(file(&dd), stored, "e2");
    assert_eq!(settings(&mut dd.a).await["enabled"], false, "e2");
    dd.to("24 12:00").await;
    assert_eq!((dd.tf.all().len(), dd.now().await.as_str()), (0, "off"));
    dd.stop().await;
}

/// A night, a day with a window, `/dream now`, a correction in a chat and a restart, with an open run from before.
async fn everything(mut dd: Dd, row: &str, why: &str) -> Dd {
    ok(&mut dd.a, "window.open", json!({})).await;
    dd.to("23 12:00").await;
    assert_eq!(dd.now().await, why, "{row}");
    let chat = dd.chat().await;
    if why == "limitUnreadable" {
        let id = dd.a.say(&chat, "go").await;
        let answer = dd.a.answer(id).await;
        assert!(answer.get("result").is_some(), "{answer}");
    } else {
        dd.send(&chat, say("ok")).await;
    }
    until("the task's end", || dd.running() == 0).await;
    if why == "limitUnreadable" {
        assert_eq!(dd.tf.tt.model_requests().len(), 0, "{row}: the chat's own");
    }
    let mut dd = dd.restart(&next_start()).await;
    dd.to("24 12:00").await;
    assert_eq!(dd.now().await, why, "{row}, after a restart");
    dd
}

#[tokio::test(flavor = "multi_thread")]
async fn t10_no_path_without_the_cards_yes() {
    let on = json!({ "enabled": true });
    let more = json!({ "enabled": true, "nightlyTokens": 90_000, "keepAwake": true });
    let agreed = "agreed = [\"gemini\"]\nagreed_at = \"2026-12-15T09:00:00Z\"\n";
    let mut damaged = config(YES);
    damaged.insert_str(0, "[dreams\n");
    for (row, text, why) in [
        ("a", OWN.to_owned(), "notAnswered"),
        ("b", config("enabled = false\n"), "off"),
        (
            "d",
            config(&format!("enabled = \"yes\"\n{agreed}")),
            "notAnswered",
        ),
        (
            "d1",
            config(&format!("enabled = 1\n{agreed}")),
            "notAnswered",
        ),
        ("d2", damaged, "limitUnreadable"),
        ("f2", config(YES), "off"),
        ("g", config("enabled = true\n"), "notAnswered"),
        (
            "h",
            config(&YES.replace("gemini", "another")),
            "providerNotAgreed",
        ),
    ] {
        let off = Off::on(Home::begun("t10"), "22 20:00");
        off.tf.allow(false);
        let mut dd = off.start(&with_file(Some(&text))).await;
        if row == "f2" {
            set(&mut dd, json!({ "enabled": false })).await;
        }
        let before = file(&dd);
        for params in [&on, &more] {
            let data = refused(&mut dd.a, "dream.setSettings", params.clone()).await;
            assert_eq!(data, json!({ "reason": "needsConsent" }), "{row}");
        }
        assert_eq!(file(&dd), before, "{row}: e, f");
        let mut dd = everything(dd, row, why).await;
        assert_eq!(dd.tf.all().len(), 0, "{row}: not even a count");
        if row == "d2" {
            dd.stop().await;
            continue;
        }
        say_yes(&mut dd, &["gemini"]).await;
        dd.to("25 12:00").await;
        assert_ne!(dd.tf.requests().len(), 0, "{row}: after a real yes");
        dd.stop().await;
    }
}

/// Each model with a price, its usual night and a million tokens out in cents, and the price's day (Claude C8 P5).
const PRICES: [(&str, [u32; 2], u32, &str); 3] = [
    ("gemini-helium", [22, 45], 750, "27 Dec 2026"),
    ("claude-sonnet-5-6", [80, 80], 1_000, "31 Dec 2026"),
    ("claude-opus-5-6", [160, 160], 2_000, "31 Dec 2026"),
];

/// T-D10a-14, the part that is the daemon's: what the card is made of.
#[tokio::test(flavor = "multi_thread")]
async fn t14_what_the_card_is_made_of() {
    let mut dd = Off::new("t14", "22 12:00").start(&with("")).await;
    let models = json!({ "dream": "gemini-helium", "dreamSkeptic": "gemini-4-hydrogen" });
    let want = json!({
        "enabled": null, "ask": true, "nightlyTokens": 150_000, "usualTokens": 80_000,
        "keepAwake": false, "models": models, "providers": ["gemini"], "agreed": [],
        "prices": PRICES.map(|(model, [low, high], output, day)| json!({
            "model": model, "usualLow": low, "usualHigh": high, "output": output, "asOf": day,
        })),
    });
    assert_eq!(settings(&mut dd.a).await, want);
    let change = json!({ "nightlyTokens": 60_000, "models": { "dream": "gemini-x" } });
    set(&mut dd, change).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["nightlyTokens"], &now["models"]["dream"], &now["ask"]),
        (&json!(60_000), &json!("gemini-x"), &json!(true))
    );
    dd.stop().await;
}

/// T-D10a-61 a to d2.
#[tokio::test(flavor = "multi_thread")]
async fn t61_the_tick_of_an_answer() {
    let kept = |dd: &Dd| {
        let text = file(dd);
        let line = text.lines().find(|line| line.starts_with("keep_awake"));
        line.map(str::to_owned)
    };
    let mut dd = Off::new("t61a", "22 12:00")
        .start(&with_file(Some(OWN)))
        .await;
    dd.tf.allow(false);
    assert_eq!(settings(&mut dd.a).await["keepAwake"], false, "a");
    assert_eq!(kept(&dd), None, "a");
    dd.stop().await;
    for (enabled, tick) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut dd = Off::new("t61b", "22 12:00")
            .start(&with_file(Some(OWN)))
            .await;
        dd.tf.allow(enabled);
        let params = answer(enabled, &["gemini"], tick);
        ok(&mut dd.a, "dream.consent", params).await;
        let now = settings(&mut dd.a).await;
        let want = (&json!(enabled), &json!(tick));
        assert_eq!((&now["enabled"], &now["keepAwake"]), want);
        let line = format!("keep_awake = {tick}");
        assert_eq!(kept(&dd).as_deref(), Some(line.as_str()));
        assert_eq!(dd.tf.all().len(), 0, "no answer sends anything itself");
        if !enabled {
            dd.to("23 12:00").await;
            assert_eq!(dd.pc.log(), [""; 0], "d: no power request");
            assert_eq!((dd.runs().len(), dd.tf.all().len()), (0, 0), "d");
        }
        dd.tf.allow(true);
        let (providers, again) = if tick && enabled {
            (["gemini", "other"], false)
        } else {
            (["gemini", "gemini"], true)
        };
        let params = answer(true, &providers, again);
        ok(&mut dd.a, "dream.consent", params).await;
        assert_eq!(settings(&mut dd.a).await["keepAwake"], again, "d2");
        dd.drop_daemon().await;
    }
}

/// T-D10a-61 e to i.
#[tokio::test(flavor = "multi_thread")]
async fn t61_the_tick_as_a_setting() {
    let cases = [
        ("", Value::Null),
        ("enabled = false\n", json!(false)),
        (YES, json!(true)),
    ];
    for (dreams, enabled) in cases {
        let mut dd = Off::new("t61e", "22 12:00").start(&with(dreams)).await;
        dd.pc.types("22 12:00", "22 21:00");
        let mut b = dd.c().await;
        let before = settings(&mut b).await;
        assert_eq!(before["enabled"], enabled);
        for (n, on) in [true, false].into_iter().enumerate() {
            set(&mut dd, json!({ "keepAwake": on })).await;
            let mut want = before.clone();
            want["keepAwake"] = json!(on);
            assert_eq!(settings(&mut b).await, want, "e: at once");
            assert_eq!(pushes(&mut b).await, n + 1, "e: one push for each");
        }
        let text = file(&dd);
        let both = json!({ "keepAwake": true, "enabled": true });
        let data = refused(&mut dd.a, "dream.setSettings", both).await;
        assert_eq!(data, json!({ "reason": "needsConsent" }), "f");
        for bad in [json!("yes"), json!(1), Value::Null] {
            let params = json!({ "keepAwake": bad, "nightlyTokens": 5 });
            let data = refused(&mut dd.a, "dream.setSettings", params).await;
            let want = json!({ "reason": "badSetting", "key": "keepAwake" });
            assert_eq!(data, want, "g");
        }
        for part in [
            json!({ "enabled": true, "providers": ["gemini"] }),
            json!({ "enabled": true, "keepAwake": true }),
            json!({ "providers": ["gemini"], "keepAwake": true }),
            json!({ "enabled": true, "providers": [], "keepAwake": true }),
        ] {
            wrong(&mut dd.a, "dream.consent", part).await;
        }
        assert_eq!(file(&dd), text, "f, g, i: nothing is written");
        assert_eq!(pushes(&mut b).await, 2, "f, g, i");
        assert_eq!(dd.tf.all().len(), 0);
        let log = dd.pc.log();
        assert_eq!(log.is_empty(), enabled != json!(true), "{log:?}");
        assert_eq!(dd.pc.held(), 0, "{log:?}");
        dd.drop_daemon().await;
    }
    let typed = with(&format!("{YES}keep_awake = \"on\"\n"));
    let mut dd = Off::new("t61h", "22 12:00").start(&typed).await;
    let now = settings(&mut dd.a).await;
    let want = (&json!(true), &json!(false));
    assert_eq!((&now["enabled"], &now["keepAwake"]), want, "h");
    dd.drop_daemon().await;
}
