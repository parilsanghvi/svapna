//! A message that waits for memory before it opens its task (PN1, PN4, M3-A7): what else can happen meanwhile. T-M3-05 and 14.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::c::C;
use crate::fix::{mem, mem_in_pa};
use crate::support::{Client, reason, say};
use crate::w::*;

/// A chat whose first message waits at memory's check.
struct Waiting {
    w: W,
    a: Client,
    chat: String,
    c: C,
    sent: i64,
}

async fn waiting(label: &str) -> Waiting {
    let w = W::holding(label, &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    w.steps.hold("check");
    let mut c = w.c().await;
    let sent = c.say(&chat, "first").await;
    w.steps.held("check").await;
    Waiting {
        w,
        a,
        chat,
        c,
        sent,
    }
}

/// The texts of the chat's user messages.
fn said(w: &W, chat: &str) -> Vec<String> {
    let records = w.d().messages(chat);
    let users = records.iter().filter(|r| r["type"] == "userMessage");
    users
        .map(|r| r["spans"][0]["text"].as_str().expect("text").to_owned())
        .collect()
}

fn ends_stopped(w: &W, chat: &str) {
    let records = w.d().messages(chat);
    let end = &records[records.len() - 2..];
    assert_eq!(end[0]["type"], "error", "{end:?}");
    assert_eq!(end[1]["type"], "taskState", "{end:?}");
    for record in end {
        assert!(record.to_string().contains("userStopped"), "{record}");
    }
    assert_eq!(end[1]["state"], "stopped");
}

/// T-M3-14 (a) (PN4, P1.5 S1): a Stop during the wait is taken, and what was sent is kept and answered.
#[tokio::test(flavor = "multi_thread")]
async fn t14_a_stop_during_the_wait() {
    for from_another in [false, true] {
        let Waiting {
            w,
            mut a,
            chat,
            mut c,
            sent,
        } = waiting("stop").await;
        assert_eq!(w.d().messages(&chat), Vec::<Value>::new());
        assert_eq!(w.d().tasks(&chat), Vec::<Value>::new());
        assert_eq!(c.has(sent), None);
        let began = Instant::now();
        let stopped = if from_another {
            a.call("chat.cancel", json!({ "chatId": chat })).await
        } else {
            c.on("chat.cancel", &chat).await
        };
        assert_eq!(stopped["result"], json!({}), "{stopped}");
        let answer = c.answer(sent).await;
        assert!(answer["result"]["taskId"].is_string(), "{answer}");
        w.quiet().await;
        assert!(began.elapsed() < Duration::from_secs(4), "no wait");
        assert_eq!(said(&w, &chat), ["first"]);
        assert_eq!(w.starts(&chat).len(), 1);
        assert_eq!(w.sm(&chat), not_ready());
        ends_stopped(&w, &chat);
        assert!(w.tt.model_requests().is_empty(), "no model call");
        assert!(w.d().meter().is_empty(), "nothing metered");
        w.steps.release();
        w.steps.taken();
        let next = w.run(&mut a, &chat).await;
        assert_eq!(sys(&next), prompt(), "the same task, without memory");
        assert_eq!(w.steps.count("check"), 0);
        assert_eq!(w.starts(&chat).len(), 1);
        assert_eq!(w.sm(&chat), not_ready());
        w.stop().await;
    }
}

/// T-M3-14 (c) (PN4): cut off during the wait, the message was never accepted: nothing of it is stored, and sending it again opens one task.
#[tokio::test(flavor = "multi_thread")]
async fn t14_a_crash_during_the_wait() {
    let Waiting {
        w, chat, c, sent, ..
    } = waiting("crash").await;
    let after = w.crashed(&Opts::default()).await;
    assert_eq!(c.has(sent), None);
    assert_eq!(after.d().messages(&chat), Vec::<Value>::new());
    assert_eq!(after.d().tasks(&chat), Vec::<Value>::new());
    let mut again = after.client().await;
    let r = again.call("chat.get", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["events"], json!([]), "{r}");
    let req = after.run(&mut again, &chat).await;
    assert_eq!(slot(&req), Some(mem_in_pa()));
    assert_eq!(after.starts(&chat).len(), 1);
    assert_eq!(after.tt.model_requests().len(), 1, "nothing resumed");
    after.stop().await;
    w.stop().await;
}

/// T-M3-05 (a) (PN1): a second send during the wait is refused as during a run, and the first opens the only task.
#[tokio::test(flavor = "multi_thread")]
async fn t05_two_sends_at_once() {
    let Waiting {
        w,
        mut a,
        chat,
        mut c,
        sent,
    } = waiting("two").await;
    let other = w.d().send_once(&mut a, &chat, "second").await;
    assert_eq!(reason(&other), Some("chatBusy"), "{other}");
    let same = c.say(&chat, "third").await;
    assert_eq!(reason(&c.answer(same).await), Some("chatBusy"));
    w.tt.push(say("ok"));
    w.steps.release();
    let answer = c.answer(sent).await;
    assert!(answer.get("result").is_some(), "{answer}");
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first"]);
    assert_eq!(w.starts(&chat).len(), 1);
    assert_eq!(w.steps.count("check"), 1);
    assert_eq!(w.tt.model_requests().len(), 1);
    w.stop().await;
}

/// PN4: two chats that wait at once are each answered and each run.
#[tokio::test(flavor = "multi_thread")]
async fn two_chats_wait_at_once() {
    let Waiting {
        w,
        mut a,
        chat,
        mut c,
        sent,
    } = waiting("two-chats").await;
    let other = w.chat(&mut a, "pb").await;
    let also = c.say(&other, "other").await;
    until("the second wait", || w.steps.count("check") == 2).await;
    w.tt.push_all([say("ok"), say("ok")]);
    w.steps.release();
    for id in [sent, also] {
        let answer = c.answer(id).await;
        assert!(answer.get("result").is_some(), "{answer}");
    }
    w.quiet().await;
    for chat in [&chat, &other] {
        assert_eq!(w.sm(chat)["state"], "ok");
        assert_eq!(w.starts(chat).len(), 1);
    }
    assert_eq!(w.tt.model_requests().len(), 2);
    w.stop().await;
}

/// T-M3-05 (PN1): nothing else opens, ends, deletes or replaces the task's chat while its message waits.
#[tokio::test(flavor = "multi_thread")]
async fn t05_other_actions_during_the_wait() {
    let Waiting {
        w,
        mut a,
        chat,
        c,
        sent,
    } = waiting("others").await;
    for method in [
        "task.markDone",
        "task.close",
        "task.discard",
        "task.bringBack",
        "chat.delete",
    ] {
        let r = a.call(method, json!({ "chatId": chat })).await;
        assert!(r.get("error").is_some(), "{method}: {r}");
    }
    let newer = json!({ "semver": "99.0.0", "buildId": "newer" });
    let replace = json!({ "reason": "replace", "clientVersion": newer });
    let r = a.call("daemon.shutdown", replace).await;
    assert!(r.get("error").is_some(), "{r}");
    assert_eq!(c.has(sent), None);
    w.tt.push(say("ok"));
    w.steps.release();
    let answer = c.answer(sent).await;
    assert!(answer.get("result").is_some(), "{answer}");
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first"]);
    assert_eq!(w.sm(&chat)["state"], "ok");
    assert_eq!(w.tt.model_requests().len(), 1);
    w.stop().await;
}

/// PN4, M3-A7: the connection that sent it closes during the wait; the message is kept and its task runs.
#[tokio::test(flavor = "multi_thread")]
async fn the_connection_closes_during_the_wait() {
    let Waiting { w, chat, c, .. } = waiting("closed").await;
    drop(c);
    w.tt.push(say("ok"));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(w.d().messages(&chat), Vec::<Value>::new());
    w.steps.release();
    until("the run", || w.tt.model_requests().len() == 1).await;
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first"]);
    assert_eq!(w.starts(&chat).len(), 1);
    assert_eq!(w.sm(&chat)["state"], "ok");
    let last = w.d().messages(&chat).pop().expect("records");
    assert_eq!(last["state"], "finished", "{last}");
    w.stop().await;
}

/// PN4, P1.1 L3: Quit during the wait is a Stop: the message is kept, the task is stopped by the user, no model is called and nothing resumes.
#[tokio::test(flavor = "multi_thread")]
async fn quit_during_the_wait() {
    for who in ["the sender", "another", "another, the sender gone"] {
        let Waiting {
            w,
            a,
            chat,
            c,
            sent,
        } = waiting("quit").await;
        let quit = json!({
            "reason": "userQuit",
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
        });
        let (mut sender, mut other) = (Some(c), a);
        let began = Instant::now();
        if who == "the sender" {
            let c = sender.as_mut().expect("the sender");
            let _ = c.ask("daemon.shutdown", quit).await;
            let answer = c.answer(sent).await;
            assert!(answer.get("result").is_some(), "{who}: {answer}");
        } else {
            if who != "another" {
                sender = None;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let r = other.try_call("daemon.shutdown", quit).await;
            assert!(r.is_some_and(|r| r.get("result").is_some()), "{who}");
        }
        until("the daemon to stop", || !w.d().daemon.is_running()).await;
        assert!(began.elapsed() < Duration::from_secs(20), "{who}");
        drop(sender);
        let stopped = w.stop().await;
        let w = stopped.on(&Opts::default()).await;
        let mut c = w.client().await;
        assert_eq!(said(&w, &chat), ["first"], "{who}");
        assert_eq!(w.sm(&chat), not_ready(), "{who}");
        ends_stopped(&w, &chat);
        assert!(w.tt.model_requests().is_empty(), "{who}");
        w.run(&mut c, &chat).await;
        assert_eq!(w.starts(&chat).len(), 1, "{who}: the same task");
        w.stop().await;
    }
}
