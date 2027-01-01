//! A change over the pipe while the chat's run goes on (T-C4-02, 04, 05, 08, 25 and 40).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::a3::{World, answered, chat_in, events_of, never, results, rs, to_prompt};
use crate::cl::{self, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T, last, no_key, resume, set_key, until};
use crate::pick::*;
use crate::support::{Client, F0, Step, call, gate, say, turn};

/// How often a kind of record is stored in the chat.
fn count(t: &T, chat: &str, kind: &str) -> usize {
    let records = t.messages(chat);
    records.iter().filter(|r| r["type"] == kind).count()
}

/// T-C4-02 and 04: before the first message, during an answer, at rest and in a chat that is gone.
#[tokio::test]
async fn t02_at_any_time() {
    let f = F0::new("c4t02");
    let t = T::start("c4t02", &BOTH, &How::wake(OPUS));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    picks(&mut c, &chat, HELIUM).await;
    let held = gate();
    let read = call("read_file", &json!({ "path": "README.md" }));
    let answer = turn(&[read], "STOP").with_step(0, Step::Gate(Arc::clone(&held)));
    t.tt.push(answer);
    t.push([says("Done.")]);
    t.send(&mut c, &chat, "read it").await;
    until("the request", || !t.tt.requests().is_empty()).await;
    picks(&mut c, &chat, SONNET).await;
    held.add_permits(1);
    let events = t.collect(&mut c, &chat).await;
    assert_eq!(last(&events, "taskState")["state"], "finished");
    assert_eq!(events_of(&events, "toolResult").len(), 1);
    assert_eq!((t.tt.requests().len(), t.bodies().len()), (1, 1));
    assert!(t.last_body().to_string().contains("# Readme"));
    t.wait_idle(&chat).await;
    picks(&mut c, &chat, HELIUM).await;
    t.tt.push(say("Hello."));
    t.say(&mut c, &chat, "hello").await;
    t.done();

    let gone = c.call("chat.delete", json!({ "chatId": chat })).await;
    assert!(gone.get("result").is_some(), "{gone}");
    is_refused(&set_model(&mut c, &chat, SONNET).await, "unknownChat");
}

/// T-C4-05: a wait of 40 seconds ends with the change.
#[tokio::test]
async fn t05_a_change_ends_the_wait() {
    let f = F0::new("c4t05");
    let t = T::start("c4t05", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([cl::overloaded().headers(&[("retry-after", "40")])]);
    t.tt.push(say("Done."));
    t.send(&mut c, &chat, "hello").await;
    until("the wait", || count(&t, &chat, "retrying") == 1).await;
    let start = Instant::now();
    picks(&mut c, &chat, HELIUM).await;
    let events = t.collect(&mut c, &chat).await;
    assert!(start.elapsed() < Duration::from_secs(25), "it waited");
    assert_eq!(last(&events, "taskState")["state"], "finished");
    let ends = events_of(&events, "messageEnded");
    assert_eq!(ends[0]["finishReason"], "modelChanged");
    assert_eq!((t.bodies().len(), t.tt.requests().len()), (1, 1));
    t.done();
}

/// A chat in Ask on Gemini that waits with a card for a command which writes a line.
async fn asked(label: &str, stored: &[ProviderId]) -> (World, T, Client, crate::a3::Chat, Value) {
    let w = World::new(label);
    let t = T::start(label, stored, &How::wake(HELIUM).on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await;
    t.tt.push(rs("echo RAN >> ran.log"));
    let card = to_prompt(&t, &mut c, &chat.id).await;
    (w, t, c, chat, card)
}

fn lines(chat: &crate::a3::Chat) -> usize {
    let log = std::fs::read_to_string(chat.clone.join("ran.log"));
    log.unwrap_or_default().lines().count()
}

/// T-C4-08 and 25: the card stays the same one, the command runs once or not at all, and its result goes to the new model.
#[tokio::test]
async fn t08_an_open_question_stays_open() {
    for (given, ran) in [("allowOnce", 1), ("deny", 0)] {
        let (_w, t, mut c, chat, card) = asked("c4t08", &BOTH).await;
        picks(&mut c, &chat.id, SONNET).await;
        // A command that changed a file brings the reminder to finish.
        let turns = 1 + ran;
        t.push((0..turns).map(|_| says("Done.")));
        answered(&mut c, &chat.id, &card, given).await;
        let events = t.collect_answering(&mut c, &chat.id, never).await;
        assert!(events_of(&events, "permissionAsked").is_empty(), "{given}");
        assert_eq!(count(&t, &chat.id, "permissionAsked"), 1, "{given}");
        assert_eq!(lines(&chat), ran, "{given}");
        assert_eq!(results(&t, &chat.id).len(), 1, "{given}");
        assert_eq!((t.tt.requests().len(), t.bodies().len()), (1, turns));
        let body = t.last_body();
        let result = cl::blocks(&body).filter(|(_, block)| block["type"] == "tool_result");
        assert_eq!(result.count(), 1, "{given}: {body}");
        t.done();
    }
}

/// T-C4-40: nothing goes on by itself without the new provider's key, and nothing is lost.
#[tokio::test]
async fn t40_without_the_new_providers_key() {
    for comes_back in [false, true] {
        let (_w, t, mut c, chat, card) = asked("c4t40", &[ProviderId::Gemini]).await;
        picks(&mut c, &chat.id, SONNET).await;
        answered(&mut c, &chat.id, &card, "allowOnce").await;
        let events = t.collect_answering(&mut c, &chat.id, never).await;
        no_key(&events, &json!("claude"));
        assert_eq!(lines(&chat), 1);
        assert_eq!((t.tt.requests().len(), t.bodies().len()), (1, 0));
        t.wait_idle(&chat.id).await;
        if comes_back {
            picks(&mut c, &chat.id, HELIUM).await;
            t.tt.push_all([say("Done."), say("Done.")]);
        } else {
            set_key(&mut c, ProviderId::Claude, &t.claude).await;
            t.push([says("Done."), says("Done.")]);
        }
        let events = resume(&t, &mut c, &chat.id).await;
        assert_ne!(last(&events, "taskState")["state"], "stopped");
        assert_eq!((lines(&chat), results(&t, &chat.id).len()), (1, 1));
        let picked = 1 + usize::from(comes_back);
        assert_eq!(changes(&t, &chat.id).len(), picked, "only the user's");
        t.done();
    }
}
