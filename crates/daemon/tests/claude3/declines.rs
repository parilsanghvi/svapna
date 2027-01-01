//! Continue after a decline, asked of a daemon that was started again (T-C3-34, 48).

use serde_json::{Value, json};

use crate::cl::{self, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T, last, resume};
use crate::support::{F0, reason, say};
use crate::turns::refusal;

/// What Claude declined in a chat on Sonnet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Declined {
    Message,
    Results,
}

/// `chat.resume` is refused, and nothing is sent or stored.
async fn is_refused(t: &T, chat: &str) {
    let mut c = t.client().await;
    let before = (
        t.bodies().len(),
        t.tt.requests().len(),
        t.messages(chat).len(),
    );
    let refused = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert_eq!(reason(&refused), Some("declined"), "{refused}");
    let after = (
        t.bodies().len(),
        t.tt.requests().len(),
        t.messages(chat).len(),
    );
    assert_eq!(after, before);
}

#[tokio::test]
async fn t48_who_may_go_on_after_a_restart() {
    for what in [Declined::Message, Declined::Results] {
        for model in [OPUS, HELIUM] {
            let f = F0::new("c3t48");
            let how = How::wake(SONNET);
            let t = T::start("c3t48", &BOTH, &how);
            let mut c = t.client().await;
            let chat = t.create(&mut c, &f.repo).await;
            if what == Declined::Results {
                t.push([cl::answer(&[cl::read("toolu_1", "README.md")], "tool_use")]);
            }
            t.push([refusal(&[cl::text("I was going to")], None)]);
            let events = t.say(&mut c, &chat, "do MARK-1").await;
            let error = last(&events, "error");
            assert_eq!(error["kind"], "declined", "{error}");
            is_refused(&t, &chat).await;
            drop(c);
            let t = t.restart(&how).await;
            is_refused(&t, &chat).await;
            t.pick(&chat, model);
            let t = t.restart(&how).await;
            if what == Declined::Message && model == OPUS {
                is_refused(&t, &chat).await;
                t.done();
                continue;
            }
            let mut c = t.window(&chat).await;
            if model == HELIUM {
                t.tt.push(say("Done."));
            } else {
                t.push([says("Done.")]);
            }
            let events = resume(&t, &mut c, &chat).await;
            assert_ne!(
                last(&events, "taskState")["state"],
                "stopped",
                "{what:?} {model}"
            );
            t.done();
            if model == HELIUM {
                let request = t.tt.requests().pop().expect("a request").body.to_string();
                assert!(request.contains("do MARK-1"), "{request}");
                assert!(!request.contains("I was going to"), "{request}");
            }
        }
    }
}

/// What was on screen of a declined answer is still there after a restart, marked as declined, and is no part of the chat.
#[tokio::test]
async fn t34_the_half_answer_stays_on_screen() {
    let f = F0::new("c3t34d");
    let how = How::wake(SONNET);
    let t = T::start("c3t34d", &BOTH, &how);
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([refusal(&[cl::text("I was going to")], Some("No."))]);
    t.say(&mut c, &chat, "do MARK-1").await;
    drop(c);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let events = got["result"]["events"].as_array().expect("events");
    let events: Vec<&Value> = events.iter().map(|stored| &stored["event"]).collect();
    let shown: String = events
        .iter()
        .filter(|event| event["type"] == "textDelta")
        .filter_map(|event| event["text"].as_str())
        .collect();
    assert_eq!(shown, "I was going to");
    let ends = events
        .iter()
        .filter(|event| event["type"] == "messageEnded");
    let ends: Vec<(&Value, &Value)> = ends
        .map(|end| (&end["messageId"], &end["finishReason"]))
        .collect();
    let declined = json!("declined");
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!(ends[0].1, &declined);
    let texts = ["textDelta", "partEnd"];
    for event in events
        .iter()
        .filter(|event| texts.iter().any(|kind| event["type"] == *kind))
    {
        assert_eq!(&event["messageId"], ends[0].0, "no mark covers {event}");
    }

    t.push([says("Done.")]);
    t.say(&mut c, &chat, "do MARK-2").await;
    let body = t.last_body().to_string();
    assert!(body.contains("do MARK-2"), "{body}");
    assert!(body.contains("[left out: Claude declined this message]"));
    for gone in ["MARK-1", "I was going to"] {
        assert!(!body.contains(gone), "{gone}: {body}");
    }
    t.done();
}
