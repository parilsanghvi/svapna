//! What a chat keeps when the limit stops it: its queue, and how it goes on (T-USE-28, 30 and 32).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::day::*;

use crate::h::{BOTH, until};
use crate::support::{Client, F0, Step, call, gate, turn};

/// Continue, until the chat rests again.
pub async fn resume(d: &Day, c: &mut Client, chat: &str) {
    let before = d.messages(chat).len();
    let taken = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(taken.get("result").is_some(), "chat.resume: {taken}");
    ends(d, chat, before).await;
}

/// Waits for the end of the run that began after so many records.
async fn ends(d: &Day, chat: &str, before: usize) {
    until("the end of the run", || {
        let records = d.messages(chat);
        let mut new = records.iter().skip(before);
        new.any(|record| record["type"] == "taskState" && record["state"] != "running")
    })
    .await;
    d.wait_idle(chat).await;
}

pub async fn says(d: &Day, c: &mut Client, chat: &str, words: &str) {
    let before = d.messages(chat).len();
    let taken = d.send(c, chat, words).await;
    assert!(taken.get("result").is_some(), "chat.send: {taken}");
    ends(d, chat, before).await;
}

/// The last request that this provider got.
fn last_request(d: &Day, provider: ProviderId) -> String {
    match provider {
        ProviderId::Gemini => {
            let requests = d.tt.model_requests();
            requests.last().expect("a request").body.to_string()
        }
        ProviderId::Claude => d.last_body().to_string(),
    }
}

/// What waits for the user in the message box, once nothing waits for the model.
async fn returned(d: &Day, chat: &str) -> Vec<String> {
    let path = d.chat_dir(chat).join("queue.json");
    let queue = || {
        let text = std::fs::read_to_string(&path).ok()?;
        serde_json::from_str::<Value>(&text).ok()
    };
    let is_back = || queue().is_some_and(|queue| queue["pending"] == json!([]));
    until("the queue", is_back).await;
    let file = queue().expect("queue.json");
    let entries = file["returned"].as_array().expect("returned").iter();
    entries
        .map(|entry| {
            entry["spans"][0]["text"]
                .as_str()
                .expect("words")
                .to_owned()
        })
        .collect()
}

/// T-USE-28: both wait for the user, in order, also after a start, and the model never gets them.
#[tokio::test]
async fn use28_queued_messages_come_back() {
    let f = F0::new("use28");
    for provider in BOTH {
        let mut d = Day::new("use28", None);
        let mut c = d.client().await;
        limit(&mut c, provider, Some(1), None).await;
        let chat = d.chat(&mut c, provider, &f.repo).await;
        let door = gate();
        if provider == ProviderId::Gemini {
            let read = call("read_file", &json!({ "path": "README.md" }));
            let step = Step::Gate(std::sync::Arc::clone(&door));
            d.gemini(turn(&[read], "STOP").with_step(0, step));
        } else {
            d.door.shut(0);
            d.answers(provider, 1);
        }
        d.send(&mut c, &chat, "go").await;
        until("the request", || d.sent(provider) == 1).await;
        for words in ["message B", "message C"] {
            let spans = json!([{ "text": words, "origin": "typed" }]);
            let taken = c
                .call("chat.queue", json!({ "chatId": chat, "spans": spans }))
                .await;
            assert!(taken.get("result").is_some(), "{taken}");
        }
        door.add_permits(1);
        d.door.open();
        d.rests(&chat).await;
        d.stopped(&chat, provider, Some(("calls", 1)), &reached(provider, 1));
        assert_eq!(returned(&d, &chat).await, ["message B", "message C"]);
        assert_eq!(
            d.of(&chat, "userMessage").len(),
            1,
            "neither is in the history"
        );
        assert_eq!(d.of(&chat, "toolResult").len(), 1, "the result stays");
        drop(c);
        d = d.again().await;
        let mut c = d.client().await;
        assert_eq!(
            returned(&d, &chat).await,
            ["message B", "message C"],
            "after a start"
        );
        limit(&mut c, provider, None, None).await;
        d.says(provider, "Done.");
        resume(&d, &mut c, &chat).await;
        let request = last_request(&d, provider);
        assert!(
            !request.contains("message B") && !request.contains("message C"),
            "{request}"
        );
        d.done();
    }
}

/// T-USE-32 and 30: messages without room are kept in order, each with a stop of its own, and a new day sends all of them to the same task.
#[tokio::test]
async fn use32_messages_without_room() {
    let f = F0::new("use32");
    for provider in BOTH {
        let d = Day::new("use32", None);
        let mut c = d.client().await;
        limit(&mut c, provider, Some(1), None).await;
        d.used(provider, "wake", 1, 0);
        let chat = d.chat(&mut c, provider, &f.repo).await;
        for (n, words) in ["one", "two", "three"].into_iter().enumerate() {
            says(&d, &mut c, &chat, &format!("message {words}")).await;
            d.stopped(&chat, provider, Some(("calls", 1)), &reached(provider, 1));
            assert_eq!(d.of(&chat, "error").len(), n + 1);
        }
        assert_eq!(d.all_sent(), 0);
        d.wall.pass(14 * HOUR);
        d.says(provider, "Done.");
        says(&d, &mut c, &chat, "message four").await;
        let request = last_request(&d, provider);
        let places =
            ["one", "two", "three", "four"].map(|word| request.find(&format!("message {word}")));
        assert!(
            places.iter().all(Option::is_some) && places.is_sorted(),
            "{request}"
        );
        let tasks = d
            .of(&chat, "taskState")
            .into_iter()
            .map(|state| state["taskId"].clone());
        let mut tasks: Vec<Value> = tasks.collect();
        tasks.dedup();
        assert_eq!(tasks.len(), 1, "{tasks:?}");
        d.done();
    }
}
