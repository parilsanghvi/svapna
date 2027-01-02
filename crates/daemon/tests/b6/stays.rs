//! Nothing goes on by itself, and nothing goes anywhere else (T-USE-31, 35, 62 and 65).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::a3::World;
use crate::chats::{resume, says};
use crate::day::*;
use crate::fixture::lab;
use crate::h::{BOTH, How, T, until};
use crate::support::{Client, F0, Step, call, gate, reason, turn};

/// The chats' records and models.
fn as_they_are(d: &Day, chats: &[String]) -> Vec<(Vec<Value>, Value)> {
    let one = |chat: &String| (d.messages(chat), d.meta(chat)["state"].clone());
    chats.iter().map(one).collect()
}

async fn stopped_chats(d: &Day, c: &mut Client, provider: ProviderId, f: &F0) -> Vec<String> {
    limit(c, provider, Some(1), None).await;
    d.used(provider, "wake", 1, 0);
    let mut chats = Vec::new();
    for _ in 0..3 {
        let chat = d.chat(c, provider, &f.repo).await;
        says(d, c, &chat, "go").await;
        d.stopped(&chat, provider, Some(("calls", 1)), &reached(provider, 1));
        chats.push(chat);
    }
    chats
}

/// A day, a higher limit, none, a start and a window later, the chats stand as they stood, and only Continue sends something.
#[tokio::test]
async fn use31_only_the_user_goes_on() {
    let f = F0::new("use31");
    for provider in BOTH {
        let mut d = Day::new("use31", Some("[tasks]\nresume_after_restart = true\n"));
        let mut c = d.client().await;
        let chats = stopped_chats(&d, &mut c, provider, &f).await;
        let before = as_they_are(&d, &chats);
        drop(c);
        d = d.again().await;
        c = d.client().await;
        for row in [
            "the same day",
            "midnight",
            "a day more",
            "a higher limit",
            "none",
            "a start",
            "a window",
        ] {
            match row {
                "midnight" => d.wall.pass(14 * HOUR),
                "a day more" => d.wall.pass(24 * HOUR),
                "a higher limit" => limit(&mut c, provider, Some(50), None).await,
                "none" => limit(&mut c, provider, None, None).await,
                "a start" => {
                    drop(c);
                    d = d.again().await;
                    c = d.client().await;
                }
                "a window" => {
                    drop(c);
                    c = d.client().await;
                }
                _ => {}
            }
            d.hand.advance(std::time::Duration::from_hours(1));
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            assert_eq!(d.all_sent(), 0, "{row}");
            assert_eq!(as_they_are(&d, &chats), before, "{row}");
            assert_eq!(d.daemon.running_tasks(), 0, "{row}");
        }
        d.says(provider, "Done.");
        resume(&d, &mut c, &chats[0]).await;
        assert_eq!((d.sent(provider), d.sent(other(provider))), (1, 0));
        d.done();
    }
}

/// T-USE-31: a chat that the end of the daemon cut off goes on by itself, as today, and the check stands before its first call.
#[tokio::test]
async fn use31_a_chat_that_was_cut_off() {
    let f = F0::new("use31c");
    for provider in BOTH {
        let d = Day::new("use31c", None);
        let mut c = d.client().await;
        let chat = d.chat(&mut c, provider, &f.repo).await;
        if provider == ProviderId::Gemini {
            let read = call("read_file", &json!({ "path": "README.md" }));
            d.gemini(turn(&[read], "STOP").with_step(0, Step::Gate(gate())));
        } else {
            d.door.shut(0);
            d.answers(provider, 1);
        }
        d.send(&mut c, &chat, "go").await;
        until("the request", || d.sent(provider) == 1).await;
        limit(&mut c, provider, Some(1), None).await;
        d.used(provider, "wake", 1, 0);
        let t = d.t.killed(&how(d.config(), &d.wall, &d.hand), [], |_| {});
        let after = Day {
            t,
            wall: d.wall.clone(),
            hand: d.hand.clone(),
        };
        until("the stop", || {
            let records = after.messages(&chat);
            records
                .last()
                .is_some_and(|last| last["reason"] == "dailyLimit")
        })
        .await;
        after.stopped(&chat, provider, Some(("calls", 1)), &reached(provider, 1));
        assert_eq!(after.all_sent(), 0);
    }
}

/// T-USE-35: a setup run has its own words, and can't be continued, with room neither.
#[tokio::test]
async fn use35_a_setup_run() {
    for provider in BOTH {
        let w = World::new("use35");
        let t = T::start("use35", &BOTH, &How::wake(model_of(provider)).on(&w));
        t.daemon
            .store()
            .record_model_call(&row(provider, "wake", 2, 0))
            .expect("a row");
        let mut c = t.client().await;
        limit(&mut c, provider, Some(2), None).await;
        let started = c
            .call(
                "onboarding.start",
                json!({ "folder": w.repo.display().to_string() }),
            )
            .await;
        let chat = started["result"]["chatId"]
            .as_str()
            .unwrap_or_else(|| panic!("{started}"))
            .to_owned();
        let error = || {
            t.messages(&chat)
                .into_iter()
                .find(|record| record["type"] == "error")
        };
        until("the stop", || error().is_some()).await;
        let error = error().expect("the stop");
        assert_eq!(error["kind"], "dailyLimit");
        let words = format!(
            "You've reached your limit of 2 {} calls for today. Run the setup again once the count has started over, or change the limit.",
            name(provider)
        );
        assert_eq!(error["message"], words);
        for calls in [Some(2), None] {
            limit(&mut c, provider, calls, None).await;
            t.wait_idle(&chat).await;
            let refused = c.call("chat.resume", json!({ "chatId": chat })).await;
            assert_eq!(reason(&refused), Some("notResumable"), "{refused}");
        }
        t.done();
    }
}

/// T-USE-62: one line in the log for each stop, with numbers and no words of the user's.
#[tokio::test]
async fn use62_one_line_for_each_stop() {
    let path = lab::base().join(format!("svapna-b6-{}.log", crate::fixture::unique()));
    svapna_daemon_lib::log::init(&path).expect("the log");
    let f = F0::new("use62");
    for (provider, calls) in [(ProviderId::Gemini, 7_771), (ProviderId::Claude, 7_772)] {
        let d = Day::new("use62", None);
        let mut c = d.client().await;
        limit(&mut c, provider, Some(calls), None).await;
        d.used(provider, "wake", calls, 0);
        for _ in 0..2 {
            let chat = d.chat(&mut c, provider, &f.repo).await;
            says(&d, &mut c, &chat, "CANARY-words").await;
        }
        let log = std::fs::read_to_string(&path).expect("the log");
        let lines = log
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("a line"));
        let lines: Vec<Value> = lines.filter(|line| line["limit"] == calls).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        for line in &lines {
            let numbers = ["provider", "role", "unit", "used"].map(|part| line[part].clone());
            let want = [
                json!(provider.as_str()),
                json!("wake"),
                json!("Calls"),
                json!(calls),
            ];
            assert_eq!(numbers, want);
            assert_eq!(
                line.as_object().map(serde_json::Map::len),
                Some(9),
                "nothing else: {line}"
            );
        }
        assert!(!log.contains("CANARY-words"));
    }
}
