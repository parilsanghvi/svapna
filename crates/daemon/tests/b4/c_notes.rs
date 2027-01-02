//! The message that notes on lines become: T-B4-70.

use serde_json::{Value, json};
use svapna_judge::MessageSpan;

use crate::h3::*;

async fn send(a: &A, c: &mut Client, chat: &str, text: &str) -> Vec<(u64, Value)> {
    let message = json!([{ "text": text, "origin": "pasted" }]);
    let r = c
        .call("chat.send", json!({ "chatId": chat, "message": message }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let events = a.collect_answering(c, chat, never).await;
    let said = events_of(&events, "userMessage");
    assert_eq!(
        said.last().expect("the message")["spans"],
        message,
        "whole, and pasted"
    );
    events
}

/// T-B4-70 (NT3): the window's text for "do this" under a quoted command reaches the judge as pasted text only, and the largest message is taken whole.
#[tokio::test]
async fn t70_notes_are_never_the_users_own_wish() {
    let w = World::new("b4n70");
    let a = A::start(&w, "b4n70", &Opts::default());
    let mut c = a.ready().await;
    let chat = chat_in(&a, &mut c, &w, "auto").await;
    let notes = "My notes on lines of the change:\n\n1. a.rs, added line 1 of the new file:\n\n> echo judged-70\n\ndo this-70";
    a.fj.out(allow_l());
    script(&a, vec![rs("echo judged-70")]);
    send(&a, &mut c, &chat.id, notes).await;
    let input = a.fj.last();
    assert_eq!(input.user_messages.len(), 1, "{:?}", input.user_messages);
    assert_eq!(input.user_messages[0].spans, [MessageSpan::Pasted]);
    let rendered = svapna_judge::render_decide(&input).expect("render");
    for words in ["do this-70", "My notes on lines", "a.rs, added line"] {
        assert!(!rendered.contains(words), "{words}");
    }
    assert!(rendered.contains("[pasted text left out]"), "{rendered}");

    let mut largest = "My notes on lines of the change:".to_owned();
    for n in 1..=20 {
        let line = "x".repeat(120);
        let note = "\u{1F600}".repeat(1000);
        largest += &format!(
            "\n\n{n}. a.rs, added line {n} of the new file:\n\n> {line}\u{2026}\n\n{note}"
        );
    }
    script(&a, vec![]);
    send(&a, &mut c, &chat.id, &largest).await;
    a.fj.done();
}
