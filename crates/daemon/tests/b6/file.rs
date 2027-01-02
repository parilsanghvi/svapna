//! Chats while `config.toml` or the meter can't be read, from the daemon's start on (T-USE-20 to 22 and 26).

use serde_json::json;
use svapna_protocol::ProviderId;

use crate::chats::resume;
use crate::day::*;

use crate::h::BOTH;
use crate::support::F0;

/// TF of the cases.
const NO_FILE: &str = "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again.";
/// TN of the cases.
const NO_TABLE: &str = "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again.";

/// TD of the cases.
fn damaged(provider: ProviderId) -> String {
    let name = name(provider);
    format!(
        "svapna can't read your daily limit for {name} in config.toml, so it makes no {name} calls. Set the limit again or clear it."
    )
}

/// TM of the cases.
fn no_meter(provider: ProviderId) -> String {
    format!(
        "svapna can't read what it used today, so it can't keep your daily limit for {}. Finished steps are kept.",
        name(provider)
    )
}

#[tokio::test]
async fn use21_no_call_until_the_next_start() {
    let f = F0::new("use21");
    for (text, words) in [
        (
            "[models\n[daily_limits]\ngemini_calls = 100\nclaude_calls = 100\n",
            NO_FILE,
        ),
        ("a = 1\na = 1\n", NO_FILE),
        (
            "[daily_limits]\nclaude_calls = 9223372036854775808\n",
            NO_FILE,
        ),
        ("daily_limits = 5\n", NO_TABLE),
        ("daily_limits = []\n", NO_TABLE),
    ] {
        let mut d = Day::new("use21", Some(text));
        let mut c = d.client().await;
        let mut chats = Vec::new();
        for provider in BOTH {
            let chat = d.chat(&mut c, provider, &f.repo).await;
            d.send(&mut c, &chat, "go").await;
            d.rests(&chat).await;
            d.stopped(&chat, provider, None, words);
            chats.push((provider, chat));
        }
        std::fs::write(d.home().join("config.toml"), "").expect("repaired");
        d.wall.pass(24 * HOUR);
        let (provider, chat) = &chats[0];
        resume(&d, &mut c, chat).await;
        d.stopped(chat, *provider, None, words);
        assert_eq!(d.all_sent(), 0);
        drop(c);
        d = d.again().await;
        let mut c = d.client().await;
        assert_eq!(d.all_sent(), 0, "nothing goes on by itself");
        for (provider, chat) in &chats {
            d.says(*provider, "Done.");
            resume(&d, &mut c, chat).await;
            assert_eq!(d.sent(*provider), 1, "{text}");
        }
        d.done();
    }
}

/// T-USE-20: one damaged number stops its own provider only, until it is set or cleared on the page.
#[tokio::test]
async fn use20_a_damaged_number() {
    let f = F0::new("use20");
    for provider in BOTH {
        for (unit, value) in [("calls", json!(500)), ("tokens", json!(null))] {
            let key = provider.as_str();
            let text = format!("[daily_limits]\n{key}_{unit} = \"500\"\n");
            let d = Day::new("use20", Some(&text));
            let mut c = d.client().await;
            let chat = d.chat(&mut c, provider, &f.repo).await;
            d.send(&mut c, &chat, "go").await;
            d.rests(&chat).await;
            d.stopped(&chat, provider, None, &damaged(provider));
            assert_eq!(d.all_sent(), 0);
            let free = d.chat(&mut c, other(provider), &f.repo).await;
            d.answers(other(provider), 1);
            d.says(other(provider), "Done.");
            d.send(&mut c, &free, "go").await;
            d.rests(&free).await;
            assert_eq!(d.sent(other(provider)), 2);
            set(&mut c, &[change(provider, unit, value)]).await;
            d.says(provider, "Done.");
            resume(&d, &mut c, &chat).await;
            assert_eq!(d.sent(provider), 1);
            d.done();
        }
    }
}

/// T-USE-22: no call without the day's count, and as before once it can be read.
#[tokio::test]
async fn use22_a_meter_that_cant_be_read() {
    let f = F0::new("use22c");
    for provider in BOTH {
        let text = format!("[daily_limits]\n{}_calls = 5\n", provider.as_str());
        let d = Day::new("use22c", Some(&text));
        d.used(provider, "wake", 4, 40);
        let meter = d.home().join("usage").join("meter").join("2027-01.jsonl");
        let good = std::fs::read_to_string(&meter).expect("the rows");
        let d = crate::totals::spoiled(d, &format!("{{broken\n{good}")).await;
        let mut c = d.client().await;
        let chat = d.chat(&mut c, provider, &f.repo).await;
        d.send(&mut c, &chat, "go").await;
        d.rests(&chat).await;
        d.stopped(&chat, provider, None, &no_meter(provider));
        assert_eq!(d.all_sent(), 0);
        std::fs::write(&meter, &good).expect("repaired");
        d.wall.pass(5);
        d.answers(provider, 1);
        resume(&d, &mut c, &chat).await;
        d.stopped(&chat, provider, Some(("calls", 5)), &reached(provider, 5));
        assert_eq!(d.sent(provider), 1, "the count goes on from the meter's");
        d.done();
    }
}
