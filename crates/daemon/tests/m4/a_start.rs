//! The fixtures, and memory's start and stop (UP): T-M4-01, 03 to 06, 08, 11; T-P1.1-98.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_ipc::home::{pipe_name_for_home, token_path};
use svapna_memory::{Action, Actor, Kind, MemoryError, StateName, WriteInputs};
use tokio::net::windows::named_pipe::ClientOptions;

use crate::build::{Files, opens};
use crate::client::{C, refusal};
use crate::fixtures::*;
use crate::nodes::PA;
use crate::support::{Tt, call, say, turn};
use crate::w::{Opts, W, alone, changes, until};

const GRAPH: &str = "called memory.graph";

fn starting() -> Value {
    json!({ "state": "starting", "canRevert": false, "canAcknowledge": false, "canStartFresh": false })
}

/// T-M4-01: the standard memories pass the real checker and a restart, and hostile text doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn t01_fixtures_are_real() {
    for (label, tree) in [("mv", mv()), ("mo", mo())] {
        let w = W::on(fresh(label), &Opts::default()).await;
        let before = tree.with(|t| {
            t.gone(&format!("PA/tombstones/{TS}"));
            t.add(
                &format!("PA/nodes/{TS}"),
                m("Old advice", Kind::ProjectConvention, Vec::new()),
            );
            t.join("PA/root", opens([TS]));
        });
        w.write(&Files::default(), &before, Action::Create);
        let made = w.write(&before, &tree, Action::Delete);
        assert_eq!(w.repo().status().state, StateName::Ok);
        let lab = w.stop().await;
        let w = W::on(lab, &Opts::default()).await;
        let status = w.repo().status();
        assert_eq!(status.state, StateName::Ok, "{label}: {status:?}");
        assert_eq!(status.last, Some(made), "{label}");
        w.stop().await;
    }
    let w = W::mv("mx").await;
    for title in ["with \u{202e}bidi", "zero\u{200b}width", "a\u{7}bell"] {
        let hostile = m(title, Kind::ProjectConvention, Vec::new());
        let new = mv().with(|t| t.add(&format!("PA/nodes/{A4}"), hostile));
        let changes = changes(&mv(), &new);
        let inputs = WriteInputs::default();
        let refused = w
            .repo()
            .write(&changes, w.head(), &inputs, Actor::User, Action::Edit);
        assert!(
            matches!(refused, Err(MemoryError::CheckFailed { .. })),
            "{title:?}: {refused:?}"
        );
    }
    w.stop().await;
}

/// T-M4-03: the first start makes the repo while chats already work.
#[tokio::test(flavor = "multi_thread")]
async fn t03_first_start() {
    let opts = Opts::default();
    opts.steps.hold("repo RepoMade");
    let w = W::starting(fresh("first"), &opts);
    let mut a = w.client().await;
    let chats = a.call("chat.list", json!({})).await;
    assert_eq!(chats["result"]["chats"], json!([]), "{chats}");
    assert_eq!(a.status_no(1).await, starting());
    assert_eq!(a.ok("getStatus", json!({})).await, starting());
    w.steps.held("repo RepoMade", 1).await;
    assert_eq!(a.statuses().len(), 1);
    w.steps.release_all();
    let status = a.state("ok").await;
    let ok = json!({
        "state": "ok", "commit": w.live(),
        "canRevert": false, "canAcknowledge": false, "canStartFresh": false,
    });
    assert_eq!(status, ok);
    assert_eq!(a.statuses().len(), 2, "{:?}", a.statuses());
    let home = &w.lab().home;
    assert!(home.join("memory.git").is_dir() && home.join("memory.state.json").is_file());
    w.stop().await;
}

/// T-M4-04: with 5,000 memories, chats answer while the start check is held.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "heavy: 5,000 memories; run before the PR"]
async fn t04_a_large_memory_holds_up_no_chat() {
    let mut tree = Files::default();
    tree.grow("user", 'a', 200);
    for (k, letter) in ('b'..='h').chain(['j', 'k', 'm']).enumerate() {
        let project = format!("{k:08x}-1b7d-4e8a-9c0f-5d6e7f8a9b0c");
        tree.grow(&project, letter, 480);
    }
    let lab = trusted("large", &tree);
    let folder = chat_folder(&lab);
    let spy = lab.spy();
    let held = spy.hold(lab.id_at(
        lab.mem.commit,
        &path("00000001-1b7d-4e8a-9c0f-5d6e7f8a9b0c/nodes/c0000000"),
    ));
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::starting(lab, &opts);
    let mut a = w.client().await;
    held.wait();
    let chats = a.call("chat.list", json!({})).await;
    assert!(chats.get("result").is_some(), "{chats}");
    let chat = a.chat(&folder).await;
    let resumed = a.call("chat.resume", json!({ "chatId": chat })).await;
    assert_ne!(resumed["error"]["code"], -32603, "{resumed}");
    assert_eq!(a.ok("getStatus", json!({})).await, starting());
    held.release();
    a.state("ok").await;
    let lab = w.stop().await;
    let w = W::starting(lab, &Opts::default());
    let a = w.client().await;
    let first = a.status_no(1).await["state"].clone();
    assert!(first == "starting" || first == "ok", "{first}");
    a.state("ok").await;
    w.stop().await;
}

/// T-M4-05: with no git, or one too old, memory says why and chats go on.
#[tokio::test(flavor = "multi_thread")]
async fn t05_no_git_or_an_old_one() {
    for (label, reason) in [("none", "gitMissing"), ("old", "gitTooOld")] {
        let lab = trusted(label, &mv());
        let folder = chat_folder(&lab);
        let spy = lab.spy();
        spy.rule("version", json!("git version 2.45.1.windows.1"));
        let opts = Opts {
            git: (label == "old").then(|| spy.located()),
            ..Opts::default()
        };
        let w = W::on(lab, &opts).await;
        let mut c = w.chat_client().await;
        let want = json!({
            "state": "unavailable", "reason": { "kind": reason },
            "canRevert": false, "canAcknowledge": false, "canStartFresh": false,
        });
        let status = c.call("memory.getStatus", json!({})).await;
        assert_eq!(status["result"], want, "{label}");
        let chats = c.call("chat.list", json!({})).await;
        assert_eq!(chats["result"]["chats"], json!([]), "{label}");
        let chat = w.d().create(&mut c, &folder).await;
        w.tt.push(say("done"));
        let events = w.d().run(&mut c, &chat, "hello").await;
        assert_eq!(events.last().expect("an end").1["state"], "waiting");
        assert_eq!(spy.calls(), [], "{label}: only the version was asked for");
        w.stop().await;
    }
}

/// T-M4-06: the check at start is given no secret to look for, and the key store isn't read for it.
#[tokio::test(flavor = "multi_thread")]
async fn t06_start_check_gets_no_values() {
    let value = secret();
    if !alone(
        "a_start::t06_start_check_gets_no_values",
        &[("GITHUB_TOKEN", &value)],
    ) {
        return;
    }
    let tree = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.summary.clone_from(&value)));
    let opts = Opts::default();
    let w = W::on(trusted("values", &tree), &opts).await;
    assert_eq!(w.repo().status().state, StateName::Ok);
    assert_eq!(opts.keys.count(), 0, "the key store was read");
    let mut a = w.client().await;
    let node = a.ok("node", with_id(project(PA), A4)).await;
    assert_eq!(node["node"]["summary"], json!(value), "sent as stored");
    w.stop().await;
}

/// T-M4-08: one repo serves everything, and a change right after the start isn't missed.
#[tokio::test(flavor = "multi_thread")]
async fn t08_one_repo() {
    let w = W::mv("one-repo").await;
    let repo = w.repo();
    let mut a = w.client().await;
    let mut b = w.client().await;
    assert_eq!(a.status_no(1).await["state"], "ok", "not starting");
    let folder = chat_folder(w.lab());
    let mut c = w.chat_client().await;
    for _ in 0..2 {
        let chat = w.d().create(&mut c, &folder).await;
        w.tt.push(say("done"));
        w.d().run(&mut c, &chat, "hello").await;
    }
    let starts = repo.reader().starts();
    for _ in 0..5 {
        a.ok("graph", project(PA)).await;
        b.ok("node", with_id(user(), U1)).await;
    }
    assert!(Arc::ptr_eq(&repo, &w.repo()));
    assert_eq!(repo.reader().starts(), starts, "one reader for all of them");
    drop(repo);
    w.stop().await;

    let opts = Opts::default();
    opts.steps.hold("repo FirstRecorded");
    let w = W::starting(fresh("missed"), &opts);
    w.steps.held("repo FirstRecorded", 1).await;
    let mut a = w.client().await;
    let first = svapna_memory::CommitId::parse(&w.live()).expect("a commit");
    let moved = outside(w.lab(), first, &Files::default(), &mv());
    w.steps.release_all();
    let status = a.ok("getStatus", json!({})).await;
    assert_eq!(status["state"], "held", "{status}");
    let live = json!({ "kind": "at", "commit": moved.to_string() });
    assert_eq!(status["live"], live);
    assert_eq!(a.state("held").await, status);
    w.stop().await;
}

/// T-M4-11: a daemon that is stopping refuses new memory work, starts no tidy, and isn't held up by what runs.
#[tokio::test(flavor = "multi_thread")]
async fn t11_stopping() {
    let blocked = Arc::new((AtomicBool::new(false), AtomicBool::new(false)));
    let gate = Arc::clone(&blocked);
    let hook = move || {
        gate.0.store(true, Ordering::SeqCst);
        let until = Instant::now() + Duration::from_secs(60);
        while !gate.1.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let tt = Tt::default();
    let clock = crate::w::Moved::default();
    let opts = Opts {
        tool_hook: Some(Arc::new(hook)),
        clock: Some(clock.clone()),
        tt: tt.clone(),
        ..Opts::default()
    };
    let lab = trusted("stopping", &mv());
    let folder = chat_folder(&lab);
    crate::h::put(&folder.join("a.txt"), "words\n");
    let mut w = W::on(lab, &opts).await;
    let new = mv().with(|t| t.join(&format!("PA/nodes/{A4}"), opens([A3])));
    w.write(&mv(), &new, Action::Relink);
    let mut c = w.chat_client().await;
    let mut a = w.client().await;
    let chat = w.d().create(&mut c, &folder).await;
    tt.push_all([
        turn(&[call("read_file", &json!({ "path": "a.txt" }))], "STOP"),
        say("done"),
    ]);
    let sent = w.d().send(&mut c, &chat, "read it").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the tool runs", || blocked.0.load(Ordering::SeqCst)).await;
    w.steps.hold(GRAPH);
    let held = a.send("memory.graph", project(PA)).await;
    w.steps.held(GRAPH, 1).await;
    let steps = w.steps.clone();
    let stop = w.stopping();
    let begun = Instant::now();
    let stop = tokio::spawn(stop);
    until("the stop has begun", || steps.count(GRAPH) == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    for (method, params) in [("graph", project(PA)), ("getStatus", json!({}))] {
        let r = a.call(&format!("memory.{method}"), params).await;
        assert_eq!(refusal(&r), json!({ "reason": "shuttingDown" }), "{method}");
    }
    clock.on(&steps, Duration::from_mins(10)).await;
    blocked.1.store(true, Ordering::SeqCst);
    let closed = |c: &C| c.is_closed();
    until("the pipe closes", || closed(&a)).await;
    let took = begun.elapsed();
    assert!(took < Duration::from_secs(10), "the close took {took:?}");
    assert!(a.has(held).is_none(), "the held read got an answer");
    assert_eq!(steps.waiting(GRAPH), 1);
    assert_eq!(steps.count("repo ReaderStopped"), 0, "a tidy began");
    steps.release_all();
    stop.await.expect("the stop");
    let status = std::fs::read_to_string(w.lab().home.join("memory.state.json"));
    assert!(status.is_ok());
}

/// T-P1.1-98 (L3, K5, H2, S3): a stopping daemon's token is gone by the time its pipe name is, and it leaves alone the token of a daemon that starts while its memory still closes.
#[tokio::test(flavor = "multi_thread")]
async fn t98_the_token_goes_before_the_name() {
    let mut w = W::mv("token-first").await;
    let home = w.lab().home.clone();
    let token = || std::fs::read_to_string(token_path(&home));
    let first = token().expect("the first token");
    let mut a = w.client().await;
    w.steps.hold(GRAPH);
    a.send("memory.graph", project(PA)).await;
    w.steps.held(GRAPH, 1).await;
    // An open client would keep the pipe name in use.
    drop(a);

    let stop = tokio::spawn(w.stopping());
    let name = pipe_name_for_home(&home).expect("the pipe name");
    until("the pipe name is gone", || {
        let opened = ClientOptions::new().open(&name);
        opened.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    })
    .await;
    let left = token();
    assert!(
        left.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
        "the name went before the token"
    );

    let next = W::starting(w.lab.take().expect("a lab"), &Opts::default());
    let second = token().expect("the second token");
    assert_ne!(second, first);
    assert_eq!(w.steps.waiting(GRAPH), 1, "memory still closes");
    assert!(!stop.is_finished());
    drop(next.client().await);
    w.steps.release_all();
    stop.await.expect("the first daemon's end");
    assert_eq!(token().expect("the token after its end"), second);
    let mut b = next.client().await;
    b.ok("getStatus", json!({})).await;
    next.stop().await;
}
