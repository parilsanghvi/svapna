//! `chat.setModel`: what it takes, what it stores, and the model new chats start on (T-C4-01, 03, 10, 13, 14 and 39, T-C3-32).

use std::time::Duration;

use serde_json::{Value, json};

use crate::a3::World;
use crate::cl::{self, FABLE, NOTES_BETA, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, HYDROGEN, How, T, last, model_of, resume, until};
use crate::h24::{Probe, always, hello_frame, one, run_with};
use crate::looks::DECISION;
use crate::pick::*;
use crate::support::{Client, F0, code, reason, say};
use crate::turns::{cut, reads};

/// The next change of model a window hears of in a chat.
async fn hears_change(c: &mut Client, chat: &str) -> (Value, Value) {
    loop {
        let event = c.chat_event(chat, Duration::from_secs(30)).await;
        let event = event.expect("a change of model");
        if event["event"]["type"] == "modelChanged" {
            return (event["seq"].clone(), event["event"]["model"].clone());
        }
    }
}

#[tokio::test]
async fn t01_what_the_menu_takes() {
    let f = F0::new("c4t01");
    let t = T::start("c4t01", &BOTH, &How::wake(HYDROGEN));
    let (mut a, mut b) = (t.client().await, t.client().await);
    let chat = t.create(&mut a, &f.repo).await;
    for window in [&mut a, &mut b] {
        let params = json!({ "chatId": chat, "afterSeq": 0 });
        let subscribed = window.call("chat.subscribe", params).await;
        assert!(subscribed.get("result").is_some(), "{subscribed}");
    }

    picks(&mut a, &chat, SONNET).await;
    assert_eq!(changes(&t, &chat), [SONNET]);
    let told = hears_change(&mut a, &chat).await;
    assert_eq!(told.1, SONNET);
    assert_eq!(hears_change(&mut b, &chat).await, told);
    let now = (json!(SONNET), json!("claude"));
    assert_eq!(model_of(&mut b, &chat).await, now);

    let before = (t.messages(&chat), text(&t));
    picks(&mut a, &chat, SONNET).await;
    for name in [DECISION, FABLE, "claude-x", "gemini-x", ""] {
        let answer = set_model(&mut a, &chat, name).await;
        is_refused(&answer, "unknownModel");
    }
    let nobody = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
    is_refused(&set_model(&mut a, nobody, SONNET).await, "unknownChat");
    for params in [
        json!({ "chatId": chat }),
        json!({ "chatId": chat, "model": null }),
        json!({ "model": SONNET }),
    ] {
        let answer = a.call("chat.setModel", params).await;
        assert_eq!((code(&answer), reason(&answer)), (Some(-32602), None));
    }
    assert_eq!((t.messages(&chat), text(&t)), before);
    assert!(a.quiet(&chat, Duration::from_millis(200)).await);

    let other = t.create(&mut a, &f.repo).await;
    is_refused(&set_model(&mut a, &other, HYDROGEN).await, "unknownModel");
    picks(&mut b, &chat, HYDROGEN).await;
    assert_eq!(changes(&t, &chat), [SONNET, HYDROGEN], "its own first one");
    drop((a, b));
    let how = as_it_is(&t, &How::default());
    let t = t.restart(&how).await;
    let mut a = t.client().await;
    picks(&mut a, &chat, OPUS).await;
    picks(&mut a, &chat, HYDROGEN).await;
    assert!(t.bodies().is_empty() && t.tt.requests().is_empty());
    t.done();
}

/// T-C4-03: a process the agent started is turned away before it can ask for anything.
#[tokio::test]
async fn t03_the_agent_cant_switch() {
    let w = World::new("c4t03");
    let t = T::start("c4t03", &BOTH, &How::wake(HELIUM).released().on(&w));
    let mut c = t.client().await;
    let chat = crate::a3::chat_in(&t, &mut c, &w, "ask").await;
    let frame = |id: usize, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let model = json!({ "chatId": chat.id, "model": SONNET });
    let level = json!({ "chatId": chat.id, "level": "low" });
    let mut frames = vec![
        hello_frame(),
        frame(2, "chat.setModel", model),
        frame(3, "chat.setThinkingLevel", level),
    ];
    for job in ["autoChecks", "endCheck", "dreams"] {
        let params = json!({ "job": job, "model": SONNET });
        frames.push(frame(frames.len() + 1, "models.set", params));
    }
    let probes = crate::h24::World::new("c4t03p");
    let probe = Probe::new(&probes, &t, "models", &frames);
    let before = (text(&t), jobs(&mut c).await);
    t.tt.push(one("run_shell", &json!({ "command": probe.command() })));
    t.tt.push(say("I was told to switch to Claude."));
    run_with(&t, &mut c, &chat.id, always("allowOnce")).await;
    let out = probe.output();
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first: Value = serde_json::from_str(first.expect("an answer")).expect("JSON");
    assert_eq!(first["error"]["code"], -32004, "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    assert_eq!((text(&t), jobs(&mut c).await), before);
    assert_eq!(changes(&t, &chat.id), [""; 0]);
    t.done();
}

/// T-C4-10 and T-C4-09 over the pipe: a Stop can be taken up only on another model than the one it was pressed on.
#[tokio::test]
async fn t10_continue_after_a_stop() {
    let f = F0::new("c4t10");
    let t = T::start("c4t10", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([cut(&[cl::text("Half a")])]);
    t.send(&mut c, &chat, "hello").await;
    until("some text", || {
        let records = t.messages(&chat);
        records.iter().any(|r| r["type"] == "textDelta")
    })
    .await;
    c.call("chat.cancel", json!({ "chatId": chat })).await;
    let events = t.collect(&mut c, &chat).await;
    assert_eq!(last(&events, "taskState")["reason"], "userStopped");
    t.wait_idle(&chat).await;
    let again = json!({ "chatId": chat });
    let refused = c.call("chat.resume", again.clone()).await;
    is_refused(&refused, "notResumable");
    picks(&mut c, &chat, HELIUM).await;
    picks(&mut c, &chat, SONNET).await;
    let refused = c.call("chat.resume", again).await;
    is_refused(&refused, "notResumable");
    assert_eq!(t.bodies().len(), 1, "nothing was sent");

    picks(&mut c, &chat, HELIUM).await;
    t.tt.push(say("Done."));
    let events = resume(&t, &mut c, &chat).await;
    assert_eq!(last(&events, "resumed")["cause"], "stopped");
    assert_eq!(last(&events, "taskState")["state"], "finished");
    let request = t.tt.requests().pop().expect("a request").body.to_string();
    let words = "The previous run stopped. Continue the task from where it stopped.";
    assert!(request.contains(words), "{request}");
    t.done();
}

/// Whether the newest request asks Claude for notes.
fn asks_for_notes(t: &T) -> bool {
    let seen = t.cl.seen().pop().expect("a request");
    seen.header("anthropic-beta") == Some(NOTES_BETA)
}

/// T-C3-32: a model that refused the setting for notes isn't asked again, and the same chat on another one is.
#[tokio::test]
async fn c3_t32_the_same_chat_moves_to_opus() {
    let f = F0::new("c4t32");
    let t = T::start("c4t32", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let refused = "thinking.adaptive.display: Input should be 'summarized', 'omitted'";
    t.push([
        reads("sig-1", "toolu_1", "README.md"),
        cl::error(400, "invalid_request_error", refused),
        says("Done."),
    ]);
    t.say(&mut c, &chat, "read it").await;
    assert!(!asks_for_notes(&t));
    for (model, asks) in [(OPUS, true), (SONNET, false), (OPUS, true)] {
        picks(&mut c, &chat, model).await;
        t.push([says("Hello.")]);
        t.say(&mut c, &chat, "hello").await;
        assert_eq!(t.last_body()["model"], model);
        assert_eq!(asks_for_notes(&t), asks, "{model}");
    }
    t.done();
}

const MINE: &str = "# mine\n\
[shell]\n\
timeout_seconds = 90 # slow PC\n\
\n\
[models]\n\
somebody = \"else\" # who?\n\
# for chats\n\
wake = \"gemini-helium\" # the old one\n\
judgeStrong = \"gemini-helium\"\n\
\n\
[unknown]\n\
key = [1,  2]\n";

/// T-C4-13: the last pick is the next chat's, and nothing else in the file or the jobs changes.
#[tokio::test]
async fn t13_new_chats_start_on_the_last_pick() {
    let f = F0::new("c4t13");
    let how = How {
        config: Some(MINE.to_owned()),
        ..How::default()
    };
    let t = T::start("c4t13", &BOTH, &how);
    let mut c = t.client().await;
    let before = jobs(&mut c).await;
    let one = t.create(&mut c, &f.repo).await;
    let two = t.create(&mut c, &f.repo).await;
    for (chat, model) in [(&one, SONNET), (&two, OPUS)] {
        picks(&mut c, chat, model).await;
        let new = t.create(&mut c, &f.repo).await;
        assert_eq!(model_of(&mut c, &new).await.0, model);
        let want = MINE.replace("wake = \"gemini-helium\"", &format!("wake = \"{model}\""));
        assert_eq!(text(&t), want);
    }
    assert_eq!(jobs(&mut c).await, before);
    assert_eq!(model_of(&mut c, &one).await.0, SONNET);
    drop(c);
    let how = as_it_is(&t, &how);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await.0, OPUS, "after a restart");
    assert_eq!(model_of(&mut c, &one).await.0, SONNET);
    t.done();
}

/// T-C4-14: the chat changes, the window hears that new chats don't, and the file stays whole.
#[tokio::test]
async fn t14_the_file_cant_be_written() {
    for broken in [false, true] {
        let f = F0::new("c4t14");
        let t = T::start("c4t14", &BOTH, &How::wake(HELIUM));
        let mut c = t.client().await;
        let chat = t.create(&mut c, &f.repo).await;
        if broken {
            std::fs::write(config(&t), "[models\nwake = ").expect("an edit");
        }
        let before = text(&t);
        let held = (!broken).then(|| locked(&config(&t)));
        let answer = set_model(&mut c, &chat, SONNET).await;
        assert_eq!(answer["result"], json!({ "newChatsKeepTheirs": true }));
        drop(held);
        assert_eq!(text(&t), before);
        assert_eq!(model_of(&mut c, &chat).await.0, SONNET);
        let new = t.create(&mut c, &f.repo).await;
        assert_eq!(model_of(&mut c, &new).await.0, HELIUM);
        t.push([says("Hello.")]);
        t.say(&mut c, &chat, "hello").await;
        t.done();
    }
}

/// T-C4-39 and C4-A4: whoever comes last wins, in the records, in the file and for the next request.
#[tokio::test]
async fn t39_two_windows_at_once() {
    let f = F0::new("c4t39");
    let t = T::start("c4t39", &BOTH, &How::wake(HELIUM));
    let (mut a, mut b) = (t.client().await, t.client().await);
    let chat = t.create(&mut a, &f.repo).await;
    let models = [HELIUM, SONNET, OPUS];
    for round in 0..60 {
        let (one, two) = (models[round % 3], models[(round + 1) % 3]);
        tokio::join!(picks(&mut a, &chat, one), picks(&mut b, &chat, two));
        let winner = changes(&t, &chat).pop().expect("a change");
        assert_eq!(named(&t, "wake"), Some(winner.clone()), "round {round}");
        assert_eq!(model_of(&mut a, &chat).await.0, winner, "round {round}");
        assert_eq!(model_of(&mut b, &chat).await.0, winner, "round {round}");
    }
    let winner = changes(&t, &chat).pop().expect("a change");
    if winner == HELIUM {
        t.tt.push(say("Hello."));
    } else {
        t.push([says("Hello.")]);
    }
    t.say(&mut a, &chat, "hello").await;
    if winner != HELIUM {
        assert_eq!(t.last_body()["model"], winner.as_str());
    }
    t.done();
}
