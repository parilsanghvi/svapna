//! The daemon is killed (PL2, PL4, PL5, PL7): T-B7-22. One crash with two cards open, then one restart on homes cut back to each point.

use std::io::Write as _;
use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::plan::{ACCEPTED_NOTE, REFUSED};

use crate::h::*;
use crate::p::*;

/// Where a chat's records end after the crash.
enum Cut {
    Nowhere,
    After(u64),
    /// The next record is there in part.
    Inside(u64),
}

fn cut(home: &Path, chat: &str, at: &Cut) {
    let (Cut::After(seq) | Cut::Inside(seq)) = at else {
        return;
    };
    keep_messages(home, chat, |r| r["seq"].as_u64() <= Some(*seq));
    let is_inside = matches!(at, Cut::Inside(_));
    keep_tasks(home, chat, |r| {
        r["type"] != "finished" && !(is_inside && r["type"] == "continued")
    });
    if is_inside {
        let path = home.join("chats").join(chat).join("messages.jsonl");
        let file = std::fs::OpenOptions::new().append(true).open(path);
        let half = format!("{{\"v\":1,\"seq\":{},\"type\":\"planAcc", seq + 1);
        let mut file = file.expect("the messages");
        file.write_all(half.as_bytes()).expect("half a record");
    }
}

fn seqs(g: &G, chat: &Chat, kind: &str) -> Vec<u64> {
    let all = recs(&g.d, &chat.id, kind);
    all.iter().filter_map(|r| r["seq"].as_u64()).collect()
}

async fn stopped(g: &G, c: &mut Client, chat: &Chat, reason: &str) {
    let states = recs(&g.d, &chat.id, "taskState");
    let last = states.last().expect("a state");
    assert_eq!(last["state"], "stopped", "{last}");
    assert_eq!(last["reason"], reason, "{last}");
    assert!(!waits(c, chat).await);
}

/// `chat.resume`, then the end of its run.
async fn resume(g: &G, c: &mut Client, chat: &Chat) {
    let known = seqs(g, chat, "taskState").len();
    let r = c.call("chat.resume", json!({ "chatId": chat.id })).await;
    assert!(r["result"]["taskId"].is_string(), "chat.resume: {r}");
    eventually("the resumed run ends", || {
        let states = recs(&g.d, &chat.id, "taskState");
        states.len() > known + 1 && states[states.len() - 1]["state"] != "running"
    })
    .await;
    g.d.wait_idle(&chat.id).await;
}

fn told(g: &G) -> usize {
    let last = g.d.tt.model_requests().pop().expect("a request");
    let all = contents(&last);
    all.iter().filter(|(_, text)| text == ACCEPTED_NOTE).count()
}

/// T-B7-22 h, i (MD3, MD4): after a kill nothing that waited for an answer runs; in Plan the command asks again with two answers and the edit from before is refused.
#[tokio::test]
async fn t22_cards_over_a_crash() {
    let g = G::with("b7t22h", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let (command, edit) = (g.chat(&mut c).await, g.chat(&mut c).await);
    seed(&g, &command);
    g.mode(&mut c, &command, "plan").await;
    g.begin(&mut c, &command, vec![calls(&[sh("echo hi")])])
        .await;
    card(&mut c, &command, "permissionAsked").await;
    let change = || calls(&[ed("src/a.txt", "a2", "A2")]);
    g.begin(&mut c, &edit, vec![change()]).await;
    card(&mut c, &edit, "permissionAsked").await;
    drop(c);
    let g = g.crash("b7t22h").await;
    let mut c = g.d.client().await;
    let sent = requests(&g);
    for chat in [&command, &edit] {
        stopped(&g, &mut c, chat, "interruptedByRestart").await;
        assert_eq!(last_result(&g, chat).1, "notRun");
    }
    g.mode(&mut c, &edit, "plan").await;
    assert_eq!(requests(&g), sent, "nothing runs by itself");

    g.d.tt.push_all([change(), say("ok")]);
    resume(&g, &mut c, &edit).await;
    assert_eq!(last_result(&g, &edit), res("edit_file", "error", REFUSED));
    let text = std::fs::read_to_string(edit.clone.join("src/a.txt")).expect("a");
    assert!(text.contains("a2"), "{text}");

    g.d.tt.push_all([calls(&[sh("echo hi")]), say("ok")]);
    let params = json!({ "chatId": command.id });
    let r = c.call("chat.resume", params).await;
    assert!(r.get("result").is_some(), "{r}");
    let asks = || recs(&g.d, &command.id, "permissionAsked");
    eventually("it asks again", || asks().len() == 2).await;
    assert_eq!(asks()[1]["offers"], json!(TWO));
    let r = answer(&mut c, &command.id, &asks()[1], "deny").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the run ends", || g.d.tt.remaining() == 0).await;
    g.d.wait_idle(&command.id).await;
    assert_eq!(last_result(&g, &command).1, "error");
    g.audit_asked(&edit, &[]);
    g.audit_asked(&command, &[]);
}

/// T-B7-22 a to g (PL2, PL4, PL5, PL7): at every point between the turn and the wait the chat comes back with the plan waiting or with no plan; an acceptance holds with its one record.
#[tokio::test]
async fn t22_plans_over_a_restart() {
    let g = G::with("b7t22", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut chats = Vec::new();
    let turn = [rd("src/a.txt"), plan(ZEBRA)];
    for row in [
        "waits",
        "ended",
        "stored",
        "one result",
        "both results",
        "message",
        "accepted",
        "answered",
        "half",
    ] {
        let chat = g.chat(&mut c).await;
        g.mode(&mut c, &chat, "plan").await;
        let id = to_plan_by(&g, &mut c, &chat, &turn).await;
        let results = seqs(&g, &chat, "toolResult");
        let last = last_seq(&g, &chat);
        let at = match row {
            "ended" => Cut::After(seqs(&g, &chat, "messageEnded")[0]),
            "stored" => Cut::After(seqs(&g, &chat, "planProposed")[0]),
            "one result" => Cut::After(results[0]),
            "both results" => Cut::After(results[1]),
            "message" => {
                g.d.tt.push(say("ok"));
                quiet(&g, &mut c, &chat).await;
                Cut::Nowhere
            }
            "accepted" | "answered" | "half" => {
                g.d.tt.push(say("ok"));
                let r = accept(&mut c, &chat, &id, "acceptEdits").await;
                assert!(r.get("result").is_some(), "{r}");
                rest_quiet(&g, &mut c, &chat).await;
                if row == "half" {
                    Cut::Inside(last)
                } else {
                    Cut::After(last + 1)
                }
            }
            _ => Cut::Nowhere,
        };
        g.d.wait_idle(&chat.id).await;
        chats.push((row, chat, id, at));
    }
    drop(c);
    let g = g
        .restart(|home| {
            for (_, chat, _, at) in &chats {
                cut(home, &chat.id, at);
            }
        })
        .await;
    let mut c = g.d.client().await;
    let sent = requests(&g);
    for (row, chat, id, _) in &chats {
        let is_waiting = waits(&mut c, chat).await;
        match *row {
            "ended" => {
                assert_eq!(plans(&g, chat), Vec::<Value>::new());
                assert!(results_of(&g.d, &chat.id).iter().all(|r| *r != shown()));
                stopped(&g, &mut c, chat, "interruptedByRestart").await;
            }
            "message" => {
                assert!(!is_waiting, "{row}");
                is_over(&g, &mut c, chat, id).await;
            }
            "accepted" | "answered" => {
                stopped(&g, &mut c, chat, "interruptedByRestart").await;
                let listed = info(&mut c, &chat.id).await;
                assert_eq!(listed["mode"], "acceptEdits", "{row}");
                is_over(&g, &mut c, chat, id).await;
            }
            _ => {
                assert!(is_waiting, "{row}");
                let listed = info(&mut c, &chat.id).await;
                assert_eq!(listed["mode"], "plan", "{row}");
            }
        }
        assert_eq!(requests(&g), sent, "{row}: nothing runs by itself");
    }
    for (row, chat, id, _) in &chats {
        g.d.tt.push(say("ok"));
        match *row {
            "ended" => resume(&g, &mut c, chat).await,
            "message" => {
                quiet(&g, &mut c, chat).await;
            }
            "accepted" => {
                let no = json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": "no" } });
                let hold = gate();
                hold.add_permits(1);
                g.d.tt.route(move |_| {
                    let first = hold.try_acquire().ok()?;
                    first.forget();
                    Some(Reply::error(400, &no))
                });
                resume(&g, &mut c, chat).await;
                assert_eq!(told(&g), 1, "in the request that failed");
                stopped(&g, &mut c, chat, "invalidRequest").await;
                resume(&g, &mut c, chat).await;
                assert_eq!(told(&g), 1);
            }
            "answered" => {
                quiet(&g, &mut c, chat).await;
                assert_eq!(told(&g), 1);
                let last = g.d.tt.model_requests().pop().expect("a request");
                let all = contents(&last);
                let place = |text: &str| all.iter().rposition(|(_, own)| own == text);
                assert!(place(ACCEPTED_NOTE) < place("go"), "before the message");
            }
            _ => {
                let r = accept(&mut c, chat, id, "ask").await;
                assert!(r.get("result").is_some(), "{row}: {r}");
                rest_quiet(&g, &mut c, chat).await;
                let want = [not_run("read_file"), shown()];
                assert_eq!(results_of(&g.d, &chat.id), want, "{row}");
                assert_eq!(accepted(&g, chat).len(), 1, "{row}");
                is_over(&g, &mut c, chat, id).await;
            }
        }
        assert_eq!(g.d.tt.remaining(), 0, "{row}");
        g.audit_asked(chat, &[]);
    }
}
