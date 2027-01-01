//! Requests for which there is no key (T-C3-06 to 08, 45).

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::copy::NO_KEY;
use svapna_protocol::ProviderId;

use crate::a3::{World, chat_in};
use crate::cl::{self, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T, last, model_of, no_key, remove_key, resume, set_key, until};
use crate::h24::{always, one, result_texts, run_with};
use crate::support::{Client, F0, ManualClock, of_type, say};
use crate::turns::{reads, shape};

const GEMINI: ProviderId = ProviderId::Gemini;
const CLAUDE: ProviderId = ProviderId::Claude;

/// Runs a command in a chat on Gemini and gives its result.
async fn echo(t: &T, c: &mut Client, chat: &str) -> (String, String) {
    let command = json!({ "command": "echo RAN" });
    t.tt.push_all([one("run_shell", &command), say("ok")]);
    run_with(t, c, chat, always("allowOnce")).await;
    t.wait_idle(chat).await;
    result_texts(t, chat).pop().expect("a result")
}

#[tokio::test]
async fn t06_a_key_store_that_cant_be_read() {
    let w = World::new("c3t06");
    let t = T::start("c3t06", &[GEMINI], &How::default().on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await.id;
    let (outcome, output) = echo(&t, &mut c, &chat).await;
    assert_eq!(outcome, "ok", "a missing entry is no error: {output}");
    assert!(output.contains("RAN"), "{output}");

    t.ks.fail_on(Some(CLAUDE));
    let (outcome, output) = echo(&t, &mut c, &chat).await;
    assert_eq!(outcome, "error", "{output}");
    assert!(!output.contains("RAN"), "{output}");
    t.done();
}

#[tokio::test]
async fn t06_an_unreadable_key_is_not_a_missing_one() {
    let f = F0::new("c3t06b");
    let t = T::start("c3t06b", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.ks.fail_on(Some(CLAUDE));
    let events = t.say(&mut c, &chat, "hello").await;
    let error = last(&events, "error");
    assert_eq!(error["kind"], "authFailed");
    let auth = json!({ "cause": "keyUnreadable", "provider": "claude" });
    assert_eq!(error["auth"], auth);
    let message = error["message"].as_str().expect("a text");
    assert!(!message.contains("missing"), "{message}");
    assert!(message.contains("Claude"), "{message}");
    assert!(t.bodies().is_empty() && t.tt.requests().is_empty());
    t.ks.fail_on(None);
    t.push([says("Hello.")]);
    resume(&t, &mut c, &chat).await;
    t.done();
}

/// The key goes while an answer streams: the answer ends and its tool runs, then nothing more is sent.
#[tokio::test]
async fn t07_a_key_removed_while_claude_answers() {
    let f = F0::new("c3t07");
    let t = T::start("c3t07", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let blocks = [cl::text("I look."), cl::read("toolu_1", "README.md")];
    t.push([cl::answer(&blocks, "tool_use")]);
    t.door.shut(cl::block(0, &blocks[0]).len() + 1);
    t.send(&mut c, &chat, "read it").await;
    until("the first text", || {
        let records = t.messages(&chat);
        records.iter().any(|r| r["type"] == "textDelta")
    })
    .await;
    assert_eq!(remove_key(&mut c, CLAUDE).await["result"], json!({}));
    t.door.open();
    let events = t.collect(&mut c, &chat).await;
    no_key(&events, &json!("claude"));
    assert_eq!(of_type(&events, "toolResult")[0]["outcome"], "ok");
    assert_eq!(t.bodies().len(), 1);
    t.done();
}

/// A retry that waits when its key goes isn't sent, and the other provider's chat goes on.
#[tokio::test]
async fn t07_a_key_removed_while_a_retry_waits() {
    let f = F0::new("c3t07b");
    let clock = ManualClock::default();
    let how = How {
        clock: Some(clock.clone()),
        ..How::wake(SONNET)
    };
    let t = T::start("c3t07b", &BOTH, &how);
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([cl::overloaded().headers(&[("retry-after", "30")])]);
    t.send(&mut c, &chat, "hello").await;
    until("the wait", || {
        let records = t.messages(&chat);
        records.iter().any(|r| r["type"] == "retrying")
    })
    .await;
    remove_key(&mut c, CLAUDE).await;
    clock.advance(Duration::from_secs(31));
    let events = t.collect(&mut c, &chat).await;
    no_key(&events, &json!("claude"));
    assert_eq!(t.bodies().len(), 1, "the old key went out again");
    t.done();
}

/// How often a text stands in the last request to Claude.
fn times(t: &T, text: &str) -> usize {
    let all = shape(&t.last_body());
    all.iter().filter(|block| block.contains(text)).count()
}

#[tokio::test]
async fn t08_no_key_nothing_lost() {
    for restarts in [false, true] {
        let f = F0::new("c3t08");
        let how = How::wake(SONNET);
        let mut t = T::start("c3t08", &[GEMINI], &how);
        let mut c = t.client().await;
        let chat = t.create(&mut c, &f.repo).await;
        let events = t.say(&mut c, &chat, "the first message").await;
        no_key(&events, &json!("claude"));
        assert_eq!(of_type(&events, "messageStarted").len(), 0);
        assert_eq!(t.meter(), [] as [serde_json::Value; 0]);
        if restarts {
            drop(c);
            t = t.restart(&how).await;
            c = t.window(&chat).await;
        }
        let other = crate::support::canary_key();
        set_key(&mut c, GEMINI, &other).await;
        let still = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert!(still.get("result").is_some(), "{still}");
        no_key(&t.collect(&mut c, &chat).await, &json!("claude"));
        t.wait_idle(&chat).await;
        assert!(t.bodies().is_empty() && t.tt.requests().is_empty());

        set_key(&mut c, CLAUDE, &t.claude).await;
        t.push([reads("sig-1", "toolu_1", "README.md"), says("Done.")]);
        let events = resume(&t, &mut c, &chat).await;
        assert_eq!(last(&events, "taskState")["state"], "finished");
        assert_eq!(
            (times(&t, "the first message"), times(&t, "# Readme")),
            (1, 1)
        );
        let runs = t.messages(&chat);
        let resumed = runs.iter().filter(|r| r["type"] == "resumed").count();
        assert_eq!(resumed, 2, "nothing went on by itself");
        assert!(t.tt.requests().is_empty(), "nothing went to Gemini");
        t.done();
    }
}

#[tokio::test]
async fn t08_a_queued_message_is_kept() {
    let f = F0::new("c3t08q");
    let t = T::start("c3t08q", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([reads("sig-1", "toolu_1", "README.md")]);
    t.door.shut(1);
    t.send(&mut c, &chat, "read it").await;
    until("the request", || t.bodies().len() == 1).await;
    let spans = json!([{ "text": "and this too", "origin": "typed" }]);
    let queued = c
        .call("chat.queue", json!({ "chatId": chat, "spans": spans }))
        .await;
    assert!(queued.get("result").is_some(), "{queued}");
    remove_key(&mut c, CLAUDE).await;
    t.door.open();
    let events = t.collect(&mut c, &chat).await;
    no_key(&events, &json!("claude"));
    t.wait_idle(&chat).await;
    set_key(&mut c, CLAUDE, &t.claude).await;
    t.push([says("Done.")]);
    let events = resume(&t, &mut c, &chat).await;
    assert_eq!(last(&events, "taskState")["state"], "finished");
    assert_eq!((times(&t, "and this too"), times(&t, "# Readme")), (1, 1));
    t.done();
}

/// What the user does after the first message found no key.
struct Row {
    label: &'static str,
    keys: &'static [ProviderId],
    /// A second message is sent first, and finds no key either.
    twice: bool,
    restarts: bool,
    want: &'static str,
}

const ROWS: [Row; 7] = {
    const PLAIN: Row = Row {
        label: "a",
        keys: &[GEMINI],
        twice: false,
        restarts: false,
        want: HELIUM,
    };
    const ON_CLAUDE: Row = Row {
        label: "b",
        keys: &[CLAUDE],
        want: SONNET,
        ..PLAIN
    };
    [
        PLAIN,
        ON_CLAUDE,
        Row {
            label: "c",
            twice: true,
            ..ON_CLAUDE
        },
        Row {
            label: "d",
            twice: true,
            ..PLAIN
        },
        Row {
            label: "e",
            keys: &BOTH,
            ..PLAIN
        },
        Row {
            label: "g, Claude",
            restarts: true,
            ..ON_CLAUDE
        },
        Row {
            label: "g, Gemini",
            restarts: true,
            ..PLAIN
        },
    ]
};

/// The chat is created and its messages are sent before there is any key.
async fn without_a_key(t: &T, c: &mut Client, folder: &Path, row: &Row) -> String {
    let (label, chat) = (row.label, t.create(c, folder).await);
    let texts = if row.twice {
        &["first", "second"][..]
    } else {
        &["first"]
    };
    for text in texts {
        let events = t.say(c, &chat, text).await;
        no_key(&events, &Value::Null);
        let message = last(&events, "error")["message"].clone();
        assert_eq!(message, NO_KEY, "{label}");
    }
    let none = (Value::Null, Value::Null);
    assert_eq!(model_of(c, &chat).await, none, "{label}");
    assert!(t.bodies().is_empty() && t.tt.requests().is_empty());
    chat
}

#[tokio::test]
async fn t45_a_chat_made_before_there_is_any_key() {
    for row in &ROWS {
        let label = row.label;
        let f = F0::new("c3t45");
        let how = How::default();
        let mut t = T::start("c3t45", &[], &how);
        let mut c = t.client().await;
        let chat = without_a_key(&t, &mut c, &f.repo, row).await;
        if row.restarts {
            drop(c);
            t = t.restart(&how).await;
            c = t.window(&chat).await;
        }
        for provider in row.keys {
            let key = if *provider == CLAUDE {
                &t.claude
            } else {
                &t.key
            };
            set_key(&mut c, *provider, key).await;
        }
        let is_claude = row.want.starts_with("claude-");
        if is_claude {
            t.push([says("Done.")]);
        } else {
            t.tt.push(say("Done."));
        }
        resume(&t, &mut c, &chat).await;
        t.done();
        let provider = if is_claude { "claude" } else { "gemini" };
        let now = (json!(row.want), json!(provider));
        assert_eq!(model_of(&mut c, &chat).await, now, "{label}");
        assert_eq!(t.meta(&chat)["model"], row.want, "{label}");
        let asked = if is_claude {
            assert!(t.tt.requests().is_empty(), "{label}");
            assert_eq!(t.last_body()["model"], row.want, "{label}");
            t.last_body().to_string()
        } else {
            assert!(t.bodies().is_empty(), "{label}");
            let request = t.tt.model_requests().remove(0);
            assert!(request.path.contains(row.want), "{label}");
            request.body.to_string()
        };
        for (text, count) in [("\"first\"", 1), ("\"second\"", usize::from(row.twice))] {
            assert_eq!(asked.matches(text).count(), count, "{label}: {asked}");
        }

        for provider in BOTH {
            let key = if provider == CLAUDE {
                &t.claude
            } else {
                &t.key
            };
            set_key(&mut c, provider, key).await;
        }
        drop(c);
        let t = t.restart(&how).await;
        let mut c = t.client().await;
        assert_eq!(model_of(&mut c, &chat).await, now, "{label}, later");
    }
}

/// Row f: a name in config.toml picks no model while there is no key at all, so the card offers both providers.
#[tokio::test]
async fn t45_a_name_in_config_waits_for_a_key_too() {
    let f = F0::new("c3t45f");
    let t = T::start("c3t45f", &[], &How::wake(OPUS));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let before = t.say(&mut c, &chat, "first").await;
    set_key(&mut c, CLAUDE, &t.claude).await;
    t.push([says("Done.")]);
    resume(&t, &mut c, &chat).await;
    t.done();
    assert_eq!(t.last_body()["model"], OPUS);
    no_key(&before, &Value::Null);
}
