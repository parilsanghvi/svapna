//! What the user sets about dreams, and that another provider needs another yes (T-D10a-12, 13 and 79).

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::DreamChoice;

use crate::lab::Home;
use crate::w::*;
use crate::x::*;

/// Two providers, told apart by the model's name.
fn two(text: Option<&str>) -> How {
    How {
        provider_of: Some(Arc::new(|model| {
            let is_other = model.starts_with("other");
            if is_other { "other" } else { "gemini" }.to_owned()
        })),
        ..with_file(text)
    }
}

fn other() -> Value {
    json!({ "reason": "otherProvider", "provider": "other" })
}

/// A yes for `gemini` under these models.
fn under(models: &str) -> String {
    format!("[models]\n{models}\n[dreams]\n{YES}")
}

#[tokio::test(flavor = "multi_thread")]
async fn t12_another_provider_is_refused_until_the_yes_names_it() {
    let how = two(Some(&config(YES)));
    let mut dd = Off::new("t12a", "22 12:00").start(&how).await;
    dd.pc.types("22 12:00", "22 21:00");
    let before = file(&dd);
    for models in [
        json!({ "dream": "other-1" }),
        json!({ "dreamSkeptic": "other-1" }),
        json!({ "dream": "gemini-x", "dreamSkeptic": "other-1" }),
    ] {
        let params = json!({ "nightlyTokens": 7, "models": models });
        let data = refused(&mut dd.a, "dream.setSettings", params).await;
        assert_eq!(data, other(), "a, b");
    }
    assert_eq!(file(&dd), before, "nothing of a refused call is written");
    set(&mut dd, json!({ "models": { "dream": "gemini-x" } })).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["ask"], &now["providers"]),
        (&json!(false), &json!(["gemini"])),
        "g"
    );
    say_yes(&mut dd, &["gemini", "other"]).await;
    let both = json!({ "models": { "dream": "other-1", "dreamSkeptic": "other-2" } });
    set(&mut dd, both).await;
    let now = settings(&mut dd.a).await;
    let models = json!({ "dream": "other-1", "dreamSkeptic": "other-2" });
    assert_eq!((&now["models"], &now["ask"]), (&models, &json!(false)), "c");
    assert_eq!(now["providers"], json!(["other"]), "c");
    dd.stop().await;
}

/// T-D10a-12 d, e, h and i: a model that follows another setting.
#[tokio::test(flavor = "multi_thread")]
async fn t12_a_model_that_follows_asks_again() {
    let skeptic = "dreamSkeptic = \"gemini-4-hydrogen\"";
    let main = under(&format!("wake = \"other-1\"\n{skeptic}"));
    let judge = under("dream = \"gemini-helium\"\njudgeStrong = \"other-1\"");
    for (row, text) in [("d", main), ("e", judge)] {
        let off = Off::new("t12d", "22 12:00");
        off.tf.allow(false);
        let mut dd = off.start(&two(Some(&text))).await;
        ok(&mut dd.a, "window.open", json!({})).await;
        let now = settings(&mut dd.a).await;
        assert_eq!((&now["enabled"], &now["ask"]), (&json!(true), &json!(true)));
        let providers = now["providers"].as_array().expect("providers");
        assert!(providers.contains(&json!("other")), "{row}: {now}");
        dd.to("23 12:00").await;
        assert_eq!(dd.now().await, "providerNotAgreed", "{row}");
        assert_eq!(dd.tf.all().len(), 0, "{row}");
        dd.tf.allow(true);
        let mut dd = dd.restart(&two(Some(&config(YES)))).await;
        assert_eq!(settings(&mut dd.a).await["ask"], false, "h after {row}");
        dd.to("24 12:00").await;
        assert_ne!(dd.tf.requests().len(), 0, "h after {row}: the old yes");
        dd.stop().await;
    }

    let text = format!("[models]\ndream = \"other-1\"\n{skeptic}\n");
    let off = Off::new("t12i", "22 12:00");
    off.tf.allow(false);
    let mut dd = off.start(&two(Some(&text))).await;
    let yes = answer(true, &["gemini"], false);
    ok(&mut dd.a, "dream.consent", yes).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["agreed"], &now["ask"]),
        (&json!(["gemini"]), &json!(true)),
        "i"
    );
    dd.to("23 12:00").await;
    assert_eq!(dd.tf.all().len(), 0, "i");
    dd.stop().await;
}

/// T-D10a-12 f.
#[tokio::test(flavor = "multi_thread")]
async fn t12_another_provider_in_the_middle_of_a_run() {
    let how = two(Some(&config(YES)));
    let mut dd = Off::new("t12f", "22 22:50").start(&how).await;
    dd.to("22 23:01").await;
    assert_eq!(dd.tf.keys(), ["r1"]);
    let choice = DreamChoice::DreamModel("other-1".to_owned());
    dd.d().daemon.choose(&choice).expect("a model");
    dd.to("23 12:00").await;
    assert_eq!(dd.tf.keys(), ["r1"], "f: the next call isn't made");
    assert_eq!(settings(&mut dd.a).await["ask"], true, "f");
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t13_each_setting_alone() {
    let mine = "# mine\n[models]   # odd  spaces\ndream = \"gemini-helium\"\n\n[dreams] # here\nstrange = 5\nnightly_tokens = 90_000 # why\n# last\n[other]\nx = [1,  2]\n";
    let mut dd = Off::new("t13", "22 12:00")
        .start(&with_file(Some(mine)))
        .await;
    assert_eq!(settings(&mut dd.a).await["nightlyTokens"], 90_000);
    for tokens in [0, 5_000_000, 1] {
        set(&mut dd, json!({ "nightlyTokens": tokens })).await;
        assert_eq!(settings(&mut dd.a).await["nightlyTokens"], tokens);
        let status = ok(&mut dd.a, "dream.status", json!({})).await;
        assert_eq!(status["cap"], tokens, "at once");
        let line = format!("nightly_tokens = {tokens} # why");
        assert_eq!(
            file(&dd),
            mine.replace("nightly_tokens = 90_000 # why", &line)
        );
    }
    let before = file(&dd);
    let bad = |key: &str| json!({ "reason": "badSetting", "key": key });
    for (key, value) in [
        ("nightlyTokens", json!(-1)),
        ("nightlyTokens", json!(5_000_001)),
        ("nightlyTokens", json!(1.5)),
        ("nightlyTokens", json!("5")),
        ("keepAwake", json!(1)),
        ("models", json!("gemini-x")),
        ("startWithWindows", json!(true)),
        ("agreed", json!(["other"])),
    ] {
        let mut params = json!({ "keepAwake": true });
        params[key] = value.clone();
        let data = refused(&mut dd.a, "dream.setSettings", params).await;
        assert_eq!(data, bad(key), "{key} {value}");
    }
    for name in [json!("a b"), json!(""), json!(5)] {
        let params = json!({ "models": { "dreamSkeptic": name } });
        let data = refused(&mut dd.a, "dream.setSettings", params).await;
        assert_eq!(data, bad("models.dreamSkeptic"));
    }
    let params = json!({ "models": { "judgeStrong": "gemini-x" } });
    let data = refused(&mut dd.a, "dream.setSettings", params).await;
    assert_eq!(data, bad("models.judgeStrong"));
    assert_eq!(file(&dd), before);
    set(&mut dd, json!({})).await;
    assert_eq!(file(&dd), before, "nothing to set");
    let skeptic = json!({ "models": { "dreamSkeptic": "gemini-y" } });
    set(&mut dd, skeptic).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(now["models"]["dreamSkeptic"], "gemini-y");
    assert_eq!(
        now["models"]["dream"], "gemini-helium",
        "the other one stays"
    );
    dd.stop().await;

    let mut dd = Off::new("t13d", "22 12:00")
        .start(&with("nightly_tokens = \"many\"\n"))
        .await;
    assert_eq!(settings(&mut dd.a).await["nightlyTokens"], 0, "D6 O2");
    dd.stop().await;
}

/// T-D10a-13 and 17: what the user decides needs no dream state.
#[tokio::test(flavor = "multi_thread")]
async fn t13_settings_with_damaged_dream_state() {
    let home = Home::seeded("t13b");
    let ledger = home.text("ledger.jsonl");
    home.write("ledger.jsonl", ledger.replacen('{', "[", 1));
    let mut dd = Off::on(home, "22 12:00").start(&How::default()).await;
    let r = dd.a.call("dream.notes", json!({ "limit": 1 })).await;
    let want = json!({ "reason": "dreamStateUnavailable", "why": "damaged" });
    assert_eq!(r["error"]["data"], want, "the setup");
    assert_eq!(settings(&mut dd.a).await["enabled"], true);
    set(&mut dd, json!({ "enabled": false })).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["enabled"], &now["ask"]),
        (&json!(false), &json!(false))
    );
    assert!(file(&dd).contains("enabled = false"));
    say_yes(&mut dd, &["gemini"]).await;
    assert_eq!(settings(&mut dd.a).await["enabled"], true);
    dd.stop().await;
}

/// T-D10a-79 a to c: neither of two changes is lost, whatever their order.
#[tokio::test(flavor = "multi_thread")]
async fn t79_two_windows_at_once() {
    let off = Off::new("t79", "22 09:00");
    off.pc.types("22 09:00", "22 21:30");
    let mut dd = off.start(&How::default()).await;
    let mut b = dd.c().await;
    for row in ["a", "b", "c"] {
        let mut want = (json!(150_000), json!("gemini-helium"), json!(false));
        for n in 0..50 {
            say_yes(&mut dd, &["gemini"]).await;
            let off = json!({ "enabled": false });
            let no = answer(false, &["gemini"], false);
            let (first, params) = if row == "c" {
                ("dream.consent", no)
            } else {
                ("dream.setSettings", off)
            };
            let second = match row {
                "a" => {
                    want.2 = json!(true);
                    json!({ "keepAwake": true })
                }
                "b" => {
                    want.1 = json!(format!("gemini-{n}"));
                    json!({ "models": { "dream": want.1 } })
                }
                _ => {
                    want.0 = json!(100_000 + n);
                    json!({ "nightlyTokens": want.0 })
                }
            };
            let one = dd.a.ask(first, params).await;
            let other = b.ask("dream.setSettings", second).await;
            assert_eq!(result(dd.a.answer(one).await), json!({}), "{row} {n}");
            assert_eq!(result(b.answer(other).await), json!({}), "{row} {n}");
            let now = settings(&mut b).await;
            assert_eq!(now["enabled"], false, "{row} {n}");
            let got = [
                &now["nightlyTokens"],
                &now["models"]["dream"],
                &now["keepAwake"],
            ];
            assert_eq!(got, [&want.0, &want.1, &want.2], "{row} {n}");
            assert_eq!(dd.pc.held(), 0, "{row} {n}: a no lets the PC sleep");
        }
        // In row a the wish to stay awake may hold for a moment before the no.
        let awake = dd.pc.take_log();
        assert!(row == "a" || awake.is_empty(), "{row}: {awake:?}");
        let before = settings(&mut b).await;
        dd = dd.restart(&next_start()).await;
        b = dd.c().await;
        assert_eq!(settings(&mut b).await, before, "{row}: in the file too");
        assert_eq!(dd.tf.all().len(), 0, "{row}");
        let back = json!({
            "nightlyTokens": 150_000, "keepAwake": false,
            "models": { "dream": "gemini-helium" },
        });
        set(&mut dd, back).await;
    }
    dd.tf.allow(false);
    dd.to("23 12:00").await;
    assert_eq!(dd.tf.all().len(), 0, "off after the restart");
    dd.stop().await;
}

/// T-D10a-79 d: who has switched dreams off is asked about no provider.
#[tokio::test(flavor = "multi_thread")]
async fn t79_off_and_another_provider() {
    let off = YES.replace("true", "false");
    for models in [
        "wake = \"other-1\"\ndreamSkeptic = \"gemini-4-hydrogen\"",
        "dream = \"gemini-helium\"\njudgeStrong = \"other-1\"",
    ] {
        let text = format!("[models]\n{models}\n[dreams]\n{off}");
        let home = Off::new("t79d", "22 12:00");
        home.tf.allow(false);
        let mut dd = home.start(&two(Some(&text))).await;
        let now = settings(&mut dd.a).await;
        assert_eq!(
            (&now["enabled"], &now["ask"]),
            (&json!(false), &json!(false))
        );
        let providers = now["providers"].clone();
        let mut names: Vec<&str> = providers
            .as_array()
            .expect("providers")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["gemini", "other"], "{models}");
        say_yes(&mut dd, &["gemini", "other"]).await;
        assert_eq!(settings(&mut dd.a).await["ask"], false, "{models}");
        dd.drop_daemon().await;
    }
}
