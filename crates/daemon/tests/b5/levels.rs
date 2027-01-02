//! `chat.setThinkingLevel` and what windows and requests have of it (T-B5-05).

use std::time::Duration;

use serde_json::{Value, json};

use crate::a3::{World, chat_in, info};
use crate::cl::{OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T};
use crate::pick::picks;
use crate::support::{Client, reason, say};

const UNLISTED: &str = "gemini-9-unlisted";

async fn set_level(c: &mut Client, chat: &str, level: &str) -> Value {
    let params = json!({ "chatId": chat, "level": level });
    c.call("chat.setThinkingLevel", params).await
}

async fn sets(c: &mut Client, chat: &str, level: &str) {
    let answer = set_level(c, chat, level).await;
    assert_eq!(answer["result"], json!({}), "{level}: {answer}");
}

/// The level the user picked, as `chat.list` tells it; `None` when it tells none.
async fn pick_of(c: &mut Client, chat: &str) -> Option<Value> {
    let (told, _) = info(c, chat).await;
    told.get("thinkingPick").cloned()
}

/// The levels of the chat's records, in order.
fn stored(t: &T, chat: &str) -> Vec<Value> {
    let records = t.messages(chat);
    let changes = records
        .iter()
        .filter(|r| r["type"] == "thinkingLevelChanged");
    changes.map(|r| r["level"].clone()).collect()
}

/// The next level this window hears of.
async fn hears(c: &mut Client, chat: &str) -> Value {
    loop {
        let note = c.chat_event(chat, Duration::from_secs(30)).await;
        let event = note.expect("a new level")["event"].clone();
        if event["type"] == "thinkingLevelChanged" {
            return event["level"].clone();
        }
    }
}

fn last_level(t: &T) -> Value {
    let request = t.tt.model_requests().pop().expect("a request");
    request.body["generationConfig"]["thinkingConfig"]["thinkingLevel"].clone()
}

/// The level in the record that opened the chat's last task.
fn opened_at(t: &T, chat: &str) -> Value {
    let tasks = t.tasks(chat);
    let mut opened = tasks.iter().rev().filter_map(|r| r.get("thinkingLevel"));
    opened.next().expect("a task").clone()
}

/// T-B5-05 a to d and g (TL2).
#[tokio::test]
async fn t05_what_it_takes_and_stores() {
    let w = World::new("b5t05");
    let t = T::start("b5t05", &BOTH, &How::wake(HELIUM).on(&w));
    let mut a = t.client().await;
    let chat = chat_in(&t, &mut a, &w, "ask").await.id;
    let (mut a, mut b) = (t.window(&chat).await, t.window(&chat).await);
    let (low, none) = (json!("low"), Value::Null);

    sets(&mut a, &chat, "high").await;
    assert_eq!(stored(&t, &chat).len(), 0, "its default");
    assert_eq!(pick_of(&mut a, &chat).await, None);
    sets(&mut a, &chat, "low").await;
    sets(&mut b, &chat, "low").await;
    assert_eq!(stored(&t, &chat), std::slice::from_ref(&low));
    for window in [&mut a, &mut b] {
        assert_eq!(hears(window, &chat).await, low);
        assert_eq!(pick_of(window, &chat).await, Some(low.clone()));
    }
    sets(&mut b, &chat, "high").await;
    for window in [&mut a, &mut b] {
        assert_eq!(hears(window, &chat).await, none);
        assert_eq!(pick_of(window, &chat).await, None);
    }
    for level in ["max", "turbo", "", "LOW"] {
        let answer = set_level(&mut a, &chat, level).await;
        assert_eq!(reason(&answer), Some("unsupportedLevel"), "{answer}");
    }
    let params = json!({ "chatId": chat, "level": null });
    let answer = a.call("chat.setThinkingLevel", params).await;
    assert_eq!(answer["error"]["code"], -32602, "{answer}");
    for odd in ["nope", "0193a1b2-c3d4-7e5f-8a9b-0123456789ab"] {
        let level = set_level(&mut a, odd, "low").await;
        let mode = crate::a3::set_mode(&mut a, odd, "ask").await;
        assert!(level["error"].is_object(), "{level}");
        assert_eq!(level["error"], mode["error"]);
    }
    assert_eq!(stored(&t, &chat), [low, none]);
    assert!(t.tt.requests().is_empty(), "no pick runs anything");
    t.done();
}

/// T-B5-05 e, f and the restart (TL1, TL7): the pick outlives a change of model and svapna; each model uses what it has of it.
#[tokio::test]
async fn t05_over_models_and_a_restart() {
    let w = World::new("b5t05e");
    let how = How::wake(HELIUM).on(&w);
    let t = T::start("b5t05e", &BOTH, &how);
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await.id;
    picks(&mut c, &chat, OPUS).await;
    sets(&mut c, &chat, "max").await;
    picks(&mut c, &chat, HELIUM).await;
    assert_eq!(pick_of(&mut c, &chat).await, Some(json!("max")));
    t.tt.push(say("Hello."));
    t.say(&mut c, &chat, "hi").await;
    assert_eq!(
        (last_level(&t), opened_at(&t, &chat)),
        (json!("xhigh"), json!("xhigh"))
    );
    drop(c);

    let t = t.restart(&how).await;
    let mut c = t.window(&chat).await;
    let (_, list) = info(&mut c, &chat).await;
    let thinking = list["thinking"].as_array().expect("the levels");
    let of = |model: &str| thinking.iter().find(|one| one["model"] == model);
    for (model, count, usual) in [
        (HELIUM, 5, "high"),
        (OPUS, 5, "medium"),
        (SONNET, 5, "medium"),
    ] {
        let one = of(model).expect(model);
        assert_eq!(one["levels"].as_array().map(Vec::len), Some(count), "{one}");
        assert_eq!(one["defaultLevel"], usual, "{one}");
    }
    assert_eq!(pick_of(&mut c, &chat).await, Some(json!("max")));
    picks(&mut c, &chat, OPUS).await;
    t.push([says("Hello.")]);
    t.say(&mut c, &chat, "hi").await;
    assert_eq!(t.last_body()["output_config"]["effort"], "max");
    assert_eq!(opened_at(&t, &chat), "max");

    picks(&mut c, &chat, HELIUM).await;
    sets(&mut c, &chat, "xhigh").await;
    assert_eq!(pick_of(&mut c, &chat).await, Some(json!("xhigh")), "R1");
    assert_eq!(stored(&t, &chat), [json!("max"), json!("xhigh")]);
    t.done();
}

/// T-B5-05 h (TL2): two windows at once.
#[tokio::test]
async fn t05_two_windows_at_once() {
    let w = World::new("b5t05h");
    let t = T::start("b5t05h", &BOTH, &How::wake(HELIUM).on(&w));
    let mut a = t.client().await;
    let chat = chat_in(&t, &mut a, &w, "ask").await.id;
    let mut b = t.window(&chat).await;
    for _ in 0..20 {
        tokio::join!(sets(&mut a, &chat, "low"), sets(&mut b, &chat, "minimal"));
        let last = stored(&t, &chat).pop();
        assert!(last.is_some());
        assert_eq!(pick_of(&mut a, &chat).await, last);
        assert_eq!(pick_of(&mut b, &chat).await, last);
    }
    let changes = stored(&t, &chat);
    assert!(
        changes.windows(2).all(|two| two[0] != two[1]),
        "{changes:?}"
    );
    t.tt.push(say("Hello."));
    t.say(&mut a, &chat, "hi").await;
    assert_eq!(Some(&last_level(&t)), changes.last());
    t.done();
}

/// T-B5-05 d (TL2): a model without levels takes none.
#[tokio::test]
async fn t05_a_model_without_levels() {
    let w = World::new("b5t05d");
    let t = T::start("b5t05d", &BOTH, &How::wake(UNLISTED).on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await.id;
    let answer = set_level(&mut c, &chat, "high").await;
    assert_eq!(reason(&answer), Some("unsupportedLevel"), "{answer}");
    let (_, list) = info(&mut c, &chat).await;
    let thinking = list["thinking"].as_array().expect("the levels");
    assert!(thinking.iter().all(|one| one["model"] != UNLISTED));
    assert_eq!(stored(&t, &chat).len(), 0);
    t.done();
}
