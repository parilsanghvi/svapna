//! A copy still being made, an onboarding run, a Stop that comes too late, and a bring-back of another chat under way: T-CU-02 g and h, 03 e, 50 b and c.

use std::os::windows::fs::OpenOptionsExt;

use serde_json::{Value, json};

use crate::x::*;

/// How many files of a chat's own work make its bring-back take a while.
const WORK: usize = 600;

fn ours(records: &[Value]) -> usize {
    let kinds = [
        "catchUpStarted",
        "caughtUp",
        "catchUpSkipped",
        "folderBranch",
    ];
    let hit = |r: &&Value| kinds.iter().any(|k| r["type"] == *k);
    records.iter().filter(hit).count()
}

/// T-CU-02 g: the message sent while the copy is made has no look; the next one has.
#[tokio::test]
async fn t02_g_while_the_copy_is_made() {
    let l = L::new("cu02g").await;
    let repo = &l.g.w.repo;
    let held: Vec<std::fs::File> = (0..20)
        .map(|n| {
            let rel = format!("hold/{n:02}.txt");
            l.user(&rel, "held\n");
            let mut file = std::fs::OpenOptions::new();
            let file = file.read(true).share_mode(0);
            file.open(repo.join(rel)).expect("lock")
        })
        .collect();
    let mut c = l.g.d.client().await;
    let (chat, _) = new_chat(&mut c, repo).await;
    l.g.d.tt.push(calls(&[finish("one")]));
    let r = l.g.d.send(&mut c, &chat, "one").await;
    assert!(r.get("result").is_some(), "{r}");
    let file =
        l.g.d
            .home()
            .join("chats")
            .join(&chat)
            .join("workspace.json");
    let text = std::fs::read_to_string(file).unwrap_or_else(|_| "{}".to_owned());
    let stored: Value = serde_json::from_str(&text).expect("json");
    assert_ne!(stored["state"], "ready", "sent while it was made");
    drop(held);
    ended(&l, &chat, 1).await;
    assert!(clone_of(&l.g.d, &chat).await.is_some(), "a ready copy");
    assert_eq!(ours(&l.g.d.tasks(&chat)), 0, "no look");
    l.user(DOC, "by the user\n");
    l.g.d.tt.push(calls(&[finish("two")]));
    let r = l.g.d.send(&mut c, &chat, "two").await;
    assert!(r.get("result").is_some(), "{r}");
    ended(&l, &chat, 2).await;
    let took = trecs(&l.g.d, &chat, "caughtUp").pop().expect("a take");
    assert_eq!(took["changed"], json!([DOC]), "{took}");
}

/// T-CU-02 h: an onboarding run opens its task with no look.
#[tokio::test]
async fn t02_h_an_onboarding_run() {
    let l = L::new("cu02h").await;
    let held = gate();
    let asked = l.g.d.tt.model_requests().len();
    l.g.d.tt.push_all([
        say("nothing to propose").with_step(0, Step::Gate(held.clone())),
        say("nothing to propose"),
    ]);
    let mut c = l.g.d.client().await;
    let folder = l.g.w.repo.display().to_string();
    let r = c
        .call("onboarding.start", json!({ "folder": folder }))
        .await;
    let chat = word(&r["result"]["chatId"]);
    let tt = &l.g.d.tt;
    eventually("the held call", || tt.model_requests().len() > asked).await;
    l.user(DOC, "by the user\n");
    held.add_permits(1);
    eventually("the run's end", || {
        let log = l.g.d.log(&chat);
        log.iter().any(|r| r["type"] == "onboardingEnded")
    })
    .await;
    assert_eq!(ours(&l.g.d.tasks(&chat)), 0, "{:#?}", l.g.d.tasks(&chat));
    assert_eq!(ours(&l.g.d.messages(&chat)), 0);
}

/// T-CU-03 e: a Stop while the copy's files are moved comes too late for the take, and in time for the task.
#[test]
fn t03_e_stopped_while_the_copy_moves() {
    held(moving, async |hold| {
        let l = L::new("cu03e").await;
        many(&l);
        let seq = l.last_seq();
        let opened = l.trecs("startCommit").len();
        let (mut sender, mut other) = (l.listen().await, l.listen().await);
        let sent = async { l.g.d.send_once(&mut sender, l.id(), "go").await };
        let stop = async {
            eventually("the take", || !l.trecs("catchUpStarted").is_empty()).await;
            let r = other.call("chat.cancel", json!({ "chatId": l.id() })).await;
            drop(hold);
            r
        };
        let (sent, stopped) = tokio::join!(sent, stop);
        assert!(stopped.get("result").is_some(), "{stopped}");
        assert_eq!(reason(&sent), Some("stopped"), "{sent}");
        let took = l.trecs("caughtUp").pop().expect("the take ran to its end");
        assert_eq!(took["totals"]["added"], json!(MANY), "{}", took["totals"]);
        assert_eq!(order(&l, seq), ["caughtUp", "caughtUp"], "no message");
        assert_eq!(l.trecs("startCommit").len(), opened, "no task");
        assert_eq!(copy_head(&l), word(&took["base"]));
        open(&l).await;
        assert_eq!(told(&l), 2, "nothing new to take");
        assert_eq!(notes(&l, "caughtUp").len(), 1);
    });
}

/// T-CU-50 b: a look that meets another chat's bring-back takes all of its files in, never some of them.
#[tokio::test]
async fn t50_b_another_chat_is_writing() {
    let l = L::new("cu50b").await.and_chat().await;
    l.at(1);
    l.leave(&[m(APP)]).await;
    for n in 0..WORK {
        let dir = l.chat().clone.join("work").join(format!("{}", n / 500));
        if n % 500 == 0 {
            std::fs::create_dir_all(&dir).expect("mkdir");
        }
        std::fs::write(dir.join(format!("{n}.txt")), format!("{n}\n")).expect("write");
    }
    l.act_ok("close").await;
    let b = l.id().to_owned();
    l.at(0);
    let on = copy_head(&l);
    let mut a = l.listen().await;
    l.g.d.tt.push(calls(&[finish("read")]));
    let bring = l.call("task.bringBack", json!({ "chatId": b }));
    let look = async {
        eventually("the write", || {
            !trecs(&l.g.d, &b, "bringBackStarted").is_empty()
        })
        .await;
        l.g.d.send(&mut a, l.id(), "go").await
    };
    let (brought, sent) = tokio::join!(bring, look);
    assert_eq!(brought["result"]["broughtBack"], true, "{brought}");
    assert!(sent.get("result").is_some(), "{sent}");
    ended(&l, l.id(), 1).await;
    let took = l.trecs("caughtUp").pop().expect("a take");
    assert_eq!(took["changed"], json!([APP]), "{}", took["totals"]);
    assert_eq!(took["totals"]["added"], json!(WORK), "{}", took["totals"]);
    assert_eq!(parents(&l.chat().clone, &word(&took["base"])), [on]);
    open(&l).await;
    assert_eq!(l.trecs("caughtUp").len(), 1, "nothing was left behind");
}

/// T-CU-50 c: a bring-back pressed during another chat's look; both end, and the next look has what it brought.
#[tokio::test]
async fn t50_c_another_chat_brings_back_during_the_look() {
    let l = L::new("cu50c").await.and_chat().await;
    l.at(1);
    l.abandoned(&[m(APP)]).await;
    let b = l.id().to_owned();
    l.at(0);
    many(&l);
    let (mut sender, mut other) = (l.listen().await, l.listen().await);
    l.g.d.tt.push(calls(&[finish("read")]));
    let sent = async { l.g.d.send(&mut sender, l.id(), "go").await };
    let bring = async {
        announced(&mut other, l.id()).await;
        l.call("task.bringBack", json!({ "chatId": b })).await
    };
    let (sent, brought) = tokio::join!(sent, bring);
    assert!(sent.get("result").is_some(), "{sent}");
    assert_eq!(brought["result"]["broughtBack"], true, "{brought}");
    ended(&l, l.id(), 1).await;
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"), "in the folder");
    open(&l).await;
    let takes = l.trecs("caughtUp");
    let added: u64 = takes
        .iter()
        .filter_map(|t| t["totals"]["added"].as_u64())
        .sum();
    assert_eq!(added, MANY as u64, "each file once");
    assert_eq!(in_copy(&l, APP).as_deref(), Some("v2\n"), "in the copy");
}
