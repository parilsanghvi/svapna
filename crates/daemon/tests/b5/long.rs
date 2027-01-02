//! A chat that gets long enough for a summary, with two windows, a restart and other budgets (T-B5-30, 31, 32).

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::a3::{World, chat_in, info};
use crate::cl::{HAIKU, says};
use crate::fixture::git;
use crate::h::{BOTH, HELIUM, How, T, last};
use crate::support::{Client, call, say, turn};

/// The files that take a history of 40,000 tokens past three quarters, each step a little over a tenth of it.
const FILES: usize = 8;

/// 100 lines that take 105 bytes as read and 120 in a request.
fn write_file(folder: &Path, n: usize) {
    let line = |i: usize| {
        let width = 90 - i.to_string().len();
        format!("{:x<width$}{}\n", "", "\"".repeat(13))
    };
    let text: String = (1..=100).map(line).collect();
    std::fs::write(folder.join(format!("f{n}.txt")), text).expect("a file");
}

/// What this window was told of how full the chat is, until now; a measure that a newer one overtakes may be missing.
async fn told(c: &mut Client, chat: &str) -> Vec<Value> {
    let _ = info(c, chat).await;
    let mut all = Vec::new();
    while let Some(note) = c.next_note(Duration::ZERO).await {
        if note["method"] == "chat.fullness" && note["params"]["chatId"] == chat {
            all.push(note["params"]["fullness"].clone());
        }
    }
    all
}

async fn fullness(c: &mut Client, chat: &str) -> Option<Value> {
    let (told, _) = info(c, chat).await;
    told.get("fullness").cloned()
}

/// The first text of the chat's last request.
fn first_text(t: &T) -> String {
    let request = t.tt.model_requests().pop().expect("a request");
    let text = request.body["contents"][0]["parts"][0]["text"].as_str();
    text.expect("a text").to_owned()
}

async fn found(c: &mut Client, query: &str) -> usize {
    let answer = c.call("chat.search", json!({ "query": query })).await;
    let chats = answer["result"]["chats"].as_array();
    chats.unwrap_or_else(|| panic!("{answer}")).len()
}

#[tokio::test]
async fn t30_a_long_chat() {
    let w = World::new("b5t30");
    let with = |context: &str| How {
        config: Some(format!("[models]\nwake = \"{HELIUM}\"\n{context}\n")),
        ..How::default().on(&w)
    };
    let small = with("[context.history_tokens]\n\"gemini-helium\" = 40000");
    (1..=FILES).for_each(|n| write_file(&w.repo, n));
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "files"]);
    let t = T::start("b5t30", &BOTH, &small);
    let mut a = t.client().await;
    let chat = chat_in(&t, &mut a, &w, "ask").await;
    let mut b = t.window(&chat.id).await;
    for n in 1..=FILES {
        let read = call("read_file", &json!({ "path": format!("f{n}.txt") }));
        t.tt.push(turn(&[read], "STOP"));
    }
    t.tt.push(say("QUOKKA is done."));
    t.tt.push(say("Done."));
    let events = t
        .say(&mut a, &chat.id, "RULE: never touch the WOMBAT.")
        .await;

    let made = last(&events, "historySummarised").clone();
    let mut fields: Vec<&String> = made.as_object().expect("an event").keys().collect();
    fields.sort();
    assert_eq!(fields, ["model", "taskId", "text", "type", "upToSeq"]);
    assert_eq!(made["text"], "QUOKKA is done.");
    assert_eq!(t.tt.model_requests().len(), FILES + 2);

    for window in [&mut a, &mut b] {
        let told = told(window, &chat.id).await;
        let (end, full) = told.split_last().expect("a measure");
        assert!(end.is_null(), "{end}");
        assert!(full.len() <= 3, "{full:?}");
        for one in full {
            let percent = one["percent"].as_u64().expect("a percent");
            assert!((60..90).contains(&percent), "{one}");
            assert_eq!(one["canSummarise"], true);
        }
        assert_eq!(fullness(window, &chat.id).await, None);
    }
    assert_eq!(
        found(&mut a, "QUOKKA").await,
        0,
        "the summary isn't the user's chat"
    );
    assert_eq!(found(&mut a, "WOMBAT").await, 1);

    let before = first_text(&t);
    assert!(before.contains("| QUOKKA is done."));
    assert!(before.contains("| RULE: never touch the WOMBAT."));
    drop((a, b));
    let t = t
        .restart(&with("[context.budget_tokens]\nhistory = 300000"))
        .await;
    let mut c = t.window(&chat.id).await;
    t.tt.push(say("Done."));
    t.say(&mut c, &chat.id, "And now?").await;
    assert_eq!(first_text(&t), before);
    assert_eq!(told(&mut c, &chat.id).await.len(), 0);
    t.done();
}

/// T-B5-10 a and g (BM1, BM2): Haiku has its own budget until the file sets one for all.
#[tokio::test]
async fn t30_haiku_and_a_general_budget() {
    let w = World::new("b5t30h");
    let t = T::start("b5t30h", &BOTH, &How::wake(HAIKU).on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await.id;
    t.push([says("Done."), says("Done.")]);
    t.say(&mut c, &chat, &"word ".repeat(23_250)).await;
    assert!(told(&mut c, &chat).await.is_empty(), "59 percent");
    assert_eq!(fullness(&mut c, &chat).await, None);
    t.say(&mut c, &chat, &"word ".repeat(1_900)).await;
    let want = json!({ "percent": 64, "canSummarise": true });
    assert_eq!(told(&mut c, &chat).await, std::slice::from_ref(&want));
    assert_eq!(fullness(&mut c, &chat).await, Some(want));
    drop(c);

    let config =
        format!("[models]\nwake = \"{HAIKU}\"\n[context.budget_tokens]\nhistory = 200000\n");
    let all = How {
        config: Some(config),
        ..How::default().on(&w)
    };
    let t = t.restart(&all).await;
    let mut c = t.window(&chat).await;
    assert_eq!(
        fullness(&mut c, &chat).await,
        None,
        "unknown until a request"
    );
    t.push([says("Done.")]);
    t.say(&mut c, &chat, "more").await;
    assert_eq!(told(&mut c, &chat).await.len(), 0);
    t.done();
}
