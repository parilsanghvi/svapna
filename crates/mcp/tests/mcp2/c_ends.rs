//! How programs end: T-MCP2-09, 36, 47, 53 and 54.

use std::time::{Duration, Instant};

use serde_json::json;
use svapna_mcp::{Limits, Prepared};
use svapna_protocol::ToolServerFaultKind as Kind;

use crate::fs::Fs;
use crate::h::*;
use crate::h1::{kept, program, service};

fn busy() -> serde_json::Value {
    json!({ "children": true, "hold": true })
}

fn processes_of(chat: &Chat) -> Vec<u32> {
    let run = chat.one_run();
    let mut all = run.children.clone();
    assert!(all.len() >= 3, "{run:?}");
    all.push(run.pid);
    all
}

/// What ends a chat's programs in a row of T-MCP2-09.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Chat,
    Off,
    Removed,
    All,
}

/// T-MCP2-09: everything a program started ends with it, idle or in a call, and the folder is free at once.
#[tokio::test]
async fn t09_everything_ends() {
    for by in [By::Chat, By::Off, By::Removed, By::All] {
        for in_a_call in [false, true] {
            let row = format!("{by:?}, in a call: {in_a_call}");
            let w = World::new("t09");
            let (one, two) = (w.chat("ch1", &busy()), w.chat("ch2", &busy()));
            let id = w.add(&fp("Tickets"));
            let other = w.add(&program(
                "Other",
                &fp_exe().display().to_string(),
                vec![],
                &[],
            ));
            let _ = text(w.call(&one, &id, json!({})).await);
            let _ = text(w.call(&two, &other, json!({})).await);
            let (ours, others) = (processes_of(&one), processes_of(&two));
            let input = json!({ "do": "sleep", "ms": 60_000 });
            let calling = async {
                if in_a_call {
                    Some(failed(w.call(&one, &id, input).await))
                } else {
                    None
                }
            };
            let ending = async {
                if in_a_call {
                    until("the call reached FP", LONG, || one.sent() == 2).await;
                }
                match by {
                    By::Chat => w.con.end_chat(&one.id).await,
                    By::Off => {
                        w.book.set_on(&id, false).expect("off");
                        w.con.recheck().await;
                    }
                    By::Removed => {
                        w.book.remove(&id).expect("removed");
                        w.con.recheck().await;
                    }
                    By::All => w.con.end_all().await,
                }
                for pid in &ours {
                    assert!(!w.is_alive(*pid), "{row}: {pid} is left");
                }
                std::fs::remove_dir_all(&one.place.folder).expect(&row);
            };
            let (called, ()) = tokio::join!(calling, ending);
            let want = match by {
                By::Chat | By::All => Kind::Stopped,
                By::Off | By::Removed => Kind::OffOrGone,
            };
            assert_eq!(called, in_a_call.then_some((want, true)), "{row}");
            let alive = others.iter().filter(|pid| w.is_alive(**pid)).count();
            let left = if by == By::All { 0 } else { others.len() };
            assert_eq!(alive, left, "{row}: the other chat's");
        }
    }
}

/// T-MCP2-09: the idle time and the start limit end the children too.
#[tokio::test]
async fn t09_the_times_end_everything() {
    let idle = Duration::from_secs(1);
    let first_start = Duration::from_secs(8);
    let w = World::with(
        "t09b",
        Limits {
            idle,
            first_start,
            ..limits()
        },
    );
    let id = w.add(&fp("Tickets"));
    let one = w.chat("ch1", &busy());
    let _ = text(w.call(&one, &id, json!({})).await);
    let _ = processes_of(&one);
    w.all_gone("after the idle time").await;
    let mut plan = busy();
    plan["era"] = json!("silent");
    let exe = fp_exe().display().to_string();
    let silent = w.add(&program("Silent", &exe, vec![], &[]));
    let two = w.chat("ch2", &plan);
    let late = failed(w.call(&two, &silent, json!({})).await);
    assert_eq!(late, (Kind::StartTimedOut, false));
    let _ = processes_of(&two);
    w.all_gone("after the start limit").await;
}

/// T-MCP2-47: a program may tidy up when its input is closed, and one that stays is ended by force.
#[tokio::test]
async fn t47_time_to_clean_up() {
    let w = World::new("t47");
    let id = w.add(&fp("Tickets"));
    let tidy = w.chat("tidy", &json!({ "bye": 1000 }));
    let _ = text(w.call(&tidy, &id, json!({})).await);
    w.con.end_chat(&tidy.id).await;
    w.assert_nothing_runs("a tidy program");
    assert_eq!(tidy.said_bye(), 1, "it had the time to tidy up");

    let mut plan = busy();
    plan["bye"] = json!("never");
    let stubborn = w.chat("stubborn", &plan);
    let _ = text(w.call(&stubborn, &id, json!({})).await);
    let began = Instant::now();
    w.con.end_chat(&stubborn.id).await;
    w.assert_nothing_runs("a stubborn program");
    let took = began.elapsed();
    let least = Duration::from_millis(2500);
    assert!(took >= least, "it had about 3 seconds: {took:?}");
}

/// T-MCP2-36: the end of a task ends its services and leaves its programs; the end of a chat ends both, and no other chat's.
#[tokio::test]
async fn t36_a_task_and_a_chat_end() {
    let w = World::new("t36");
    let fs = Fs::new();
    let program = w.add(&fp("Tickets"));
    let service = w.add(&service("GitHub", &fs.url(), None));
    let (one, two) = (w.chat("ch1", &json!({})), w.chat("ch2", &json!({})));
    for chat in [&one, &two] {
        for id in [&program, &service] {
            let _ = text(w.call(chat, id, json!({})).await);
        }
    }
    let read = fs.count("tools/list");
    assert_eq!(read, 2, "once for each chat's task");
    w.con.end_task(&one.id).await;
    let next = one.who("task-2");
    for id in [&program, &service] {
        let again = w.call_as(&next, id, "read_issue", json!({})).await;
        let _ = text(again);
    }
    let _ = one.one_run();
    assert_eq!(fs.count("tools/list"), read + 1, "a new task reads it anew");

    let input = json!({ "do": "sleep", "ms": 60_000 });
    let calling = w.call_as(&next, &program, "read_issue", input);
    let ending = async {
        until("the call reached FP", LONG, || one.sent() == 3).await;
        w.con.end_chat(&one.id).await;
        assert!(!w.is_alive(one.one_run().pid));
    };
    let (called, ()) = tokio::join!(calling, ending);
    assert_eq!(failed(called), (Kind::Stopped, true));
    for id in [&program, &service] {
        let _ = text(w.call(&two, id, json!({})).await);
    }
    let _ = two.one_run();
    assert_eq!(fs.count("tools/list"), read + 1, "the other chat's stay");
    let _ = text(w.call(&one, &program, json!({})).await);
    assert_eq!(one.runs().len(), 2, "a use after the end starts anew");
}

async fn prepared(w: &World, chat: &Chat, id: &str) -> Prepared {
    let who = chat.who("task-1");
    let shown = w.card(&who, id, "read_issue").await.expect("a card");
    w.con.prepare(&who, id, &shown).await.expect("ready")
}

/// T-MCP2-29, 53: when the connection ended after `prepare`, `send` sends nothing, starts nothing and says so.
#[tokio::test]
async fn t53_send_opens_nothing() {
    let w = World::new("t53");
    let input = || object(json!({ "number": 1 }));
    for (row, want) in [("end", Kind::Stopped), ("off", Kind::OffOrGone)] {
        let id = w.add(&program(row, &fp_exe().display().to_string(), vec![], &[]));
        let chat = w.chat(row, &json!({}));
        let ready = prepared(&w, &chat, &id).await;
        if row == "end" {
            w.con.end_chat(&chat.id).await;
        } else {
            w.book.set_on(&id, false).expect("off");
            w.con.recheck().await;
        }
        let sent = failed(ready.send(input()).await);
        assert_eq!(sent, (want, false), "{row}: it was never handed over");
        assert_eq!((chat.runs().len(), chat.sent()), (1, 0), "{row}");
    }

    let id = w.add(&fp("Tickets"));
    let chat = w.chat("itself", &json!({ "exitAfterListMs": 3000 }));
    let ready = prepared(&w, &chat, &id).await;
    w.all_gone("the program that ends by itself").await;
    let e = ready.send(input()).await.expect_err("nobody is there");
    assert_eq!(e.fault.kind(), Kind::EndedByItself, "{e:?}");
    assert_eq!((chat.runs().len(), chat.sent()), (1, 0));

    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let chat = w.chat("service", &json!({}));
    let ready = prepared(&w, &chat, &id).await;
    fs.close();
    let sent = failed(ready.send(input()).await);
    assert_eq!(sent, (Kind::NotReached, false));
    assert_eq!(fs.sent(), 0);
}

/// T-MCP2-54: a new program of the same server waits until the one before it is gone, also when nobody waited for that.
#[tokio::test]
async fn t54_two_never_work_in_one_folder() {
    let w = World::new("t54");
    let id = w.add(&fp("Tickets"));
    let chat = w.chat("ch1", &json!({ "bye": 1500, "hold": true }));
    let _ = text(w.call(&chat, &id, json!({})).await);

    let ending = w.con.end_chat(&chat.id);
    let given_up = tokio::time::timeout(Duration::from_millis(200), ending).await;
    assert!(given_up.is_err(), "it takes 1.5 seconds");
    // The new one can't open the file in the folder while the old one holds it.
    let _ = text(w.call(&chat, &id, json!({ "number": 2 })).await);
    assert_eq!((chat.runs().len(), chat.said_bye()), (2, 1));

    let mut renamed = kept(&w.view(&id));
    renamed.name = "Issues".to_owned();
    w.edit(&id, &renamed);
    let ending = w.con.recheck();
    let given_up = tokio::time::timeout(Duration::from_millis(500), ending).await;
    assert!(given_up.is_err(), "it takes 1.5 seconds");
    let _ = text(w.call(&chat, &id, json!({ "number": 3 })).await);
    assert_eq!((chat.runs().len(), chat.said_bye()), (3, 2));
}
