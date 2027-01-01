//! What holds for all four methods: only windows may ask, an answer goes only to its window, and nothing of it is logged. D-GUARD of the test cases.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use serde_json::{Value, json};

use crate::fixture::unique;
use crate::h24::{
    Opts, Probe, World, always, clone_chat, hello_frame, one, path_rule, result_texts, run_with,
    start, write_rules,
};
use crate::support::{D, say};
use crate::x::*;

const METHODS: [&str; 4] = ["chat.find", "chat.search", "chat.stopSearch", "chat.files"];

fn params(method: &str, chat: &str, query: &str) -> Value {
    match method {
        "chat.search" => json!({ "query": query }),
        "chat.stopSearch" => json!({}),
        _ => json!({ "chatId": chat, "query": query }),
    }
}

/// This process's log, as the daemon's binary sets it up.
fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let path = crate::fixture::lab::base().join(format!("svapna-b2-{}.log", unique()));
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

fn refused(out: &str, what: &str) {
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first = first.unwrap_or_else(|| panic!("{what} never connected: {out}"));
    let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(first["error"]["code"], -32004, "{what}: {out}");
    assert_eq!(first["id"], Value::Null, "{what}: {out}");
    assert!(!out.contains("\"result\""), "{what}: {out}");
}

/// T-B2-78 (R1): a process that svapna started, in the turn and outliving its command, is refused; a held search of a window goes on.
#[tokio::test(flavor = "multi_thread")]
async fn t78_a_caller_svapna_started() {
    let world = World::new("b2-t78");
    let d = start(&world, "b2-t78", &Opts::default());
    let seam = Seam::new(&d);
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &world).await;
    let mut w = Win::new(&d).await;
    let mut probes = Vec::new();
    for method in METHODS {
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params(method, &chat, "a") });
        let bare = Probe::new(
            &world,
            &d,
            &format!("{method}-bare"),
            std::slice::from_ref(&frame),
        );
        let probe = Probe::new(&world, &d, method, &[hello_frame(), frame]);
        for (probe, what) in [
            (probe, method.to_owned()),
            (bare, format!("{method} without hello")),
        ] {
            let command = json!({ "command": probe.command() });
            d.tt.push(one("run_shell", &command));
            probes.push((probe, what));
        }
    }
    let late = Probe::new(&world, &d, "late", &[hello_frame()]);
    let command = format!("({} > /dev/null 2>&1 &) ; sleep 8", late.command());
    d.tt.push(one("run_shell", &json!({ "command": command })));
    probes.push((late, "a command in the background".to_owned()));
    for name in ["chat.search", "chat_search", "chat.files"] {
        d.tt.push(one(name, &json!({ "query": "a" })));
    }
    d.tt.push(say("ok"));
    seam.hold(&format!("searched {chat}"));
    let asked = w.ask("chat.search", json!({ "query": "nowhere" })).await;
    seam.held().await;
    let steps = ["record ", "searched ", "listing "].map(|kind| seam.count(kind));
    let _ = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    for (probe, what) in &probes {
        refused(&probe.output(), what);
    }
    let now = ["record ", "searched ", "listing "].map(|kind| seam.count(kind));
    assert_eq!(now, steps, "something was read for a refused caller");
    assert!(!w.has(asked));
    seam.go();
    let r = w.answer(asked).await;
    assert_eq!(r["result"]["stopped"], false, "{r}");
    let texts = result_texts(&d, &chat);
    for (_, text) in &texts[texts.len() - 3..] {
        assert!(text.contains("unknown tool"), "{text}");
    }
    let told = d.tt.model_requests()[0].body["tools"].to_string();
    assert!(!told.contains("chat.search") && !told.contains("chat.files"));
}

/// Every method once well, once with each error, with marks in all that is asked and found.
async fn asked_with_marks(d: &D, world: &World, w: &mut Win, chat: &str, seam: &Seam) {
    for method in METHODS {
        for query in ["ZqFile", "ZqQuery", "ZqTitle", "ZqSaid", "ZqTool"] {
            let _ = w.good(method, params(method, chat, query)).await;
        }
        for query in [json!("ZqLong".repeat(34)), json!({ "ZqType": "ZqType" })] {
            let mut bad = params(method, chat, "");
            bad["query"] = query;
            let r = w.call(method, bad).await;
            assert!(r["error"].is_object() || method == "chat.stopSearch", "{r}");
            assert!(!r.to_string().contains("Zq"), "{r}");
        }
    }
    let search = json!({ "query": "ZqHeld" });
    for next in ["chat.search", "chat.stopSearch"] {
        seam.hold(&format!("searched {chat}"));
        let first = w.ask("chat.search", search.clone()).await;
        seam.held().await;
        let _ = w.good(next, params(next, chat, "ZqNext")).await;
        seam.go();
        let _ = w.answer(first).await;
    }
    let shut = held_shut(&d.chat_dir(chat).join("messages.jsonl"));
    let r = w.good("chat.search", json!({ "query": "ZqShut" })).await;
    assert_eq!(r["unread"], 1);
    let r = w
        .call("chat.find", params("chat.find", chat, "ZqShut"))
        .await;
    assert!(
        r["error"].is_object() && !r.to_string().contains("ZqShut"),
        "{r}"
    );
    drop(shut);
    let lost = world.root.dir("lost");
    let made = w
        .good(
            "chat.create",
            json!({ "folder": lost.display().to_string() }),
        )
        .await;
    let made = made["chatId"].as_str().expect("a chat");
    let _ = crate::h24::clone_of(d, made).await;
    std::fs::rename(&lost, world.base.join("elsewhere")).expect("move the folder");
    let r = w
        .call("chat.files", params("chat.files", made, "ZqGone"))
        .await;
    assert!(r["error"].is_object(), "{r}");
}

/// T-B2-79, 80, 81 (R1 to R3, N2): an answer goes to its own window only, the log holds no mark, and no model is asked.
#[tokio::test(flavor = "multi_thread")]
async fn t79_t80_t81_nothing_told_logged_or_asked() {
    let log = log();
    let world = World::new("b2-t80");
    std::fs::write(world.repo.join("ZqFile.txt"), "x").expect("a file");
    std::fs::write(world.repo.join("ZqDenied.txt"), "x").expect("a file");
    std::fs::write(world.repo.join("a.txt"), "ZqTool\n").expect("a file");
    let d = start(&world, "b2-t80", &Opts::default());
    let seam = Seam::new(&d);
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &world).await;
    d.tt.push(one("read_file", &json!({ "path": "a.txt" })));
    d.tt.push(say("ZqSaid it"));
    let r = d.send(&mut c, &chat, "ZqTitle").await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    let denied = path_rule(1, "read", "deny", "/ZqDenied.txt");
    write_rules(d.home(), &project, &format!("v = 1\n\n{denied}"));
    d.wait_idle(&chat).await;

    let mut w = Win::new(&d).await;
    let mut other = d.client().await;
    let _ = other.call("chat.list", json!({})).await;
    while other.next_note(Duration::from_millis(500)).await.is_some() {}
    let requests = d.tt.requests().len();
    let meter = d.meter();
    asked_with_marks(&d, &world, &mut w, &chat, &seam).await;
    while let Some(note) = other.next_note(Duration::from_millis(500)).await {
        // The rules file the test wrote names the denied file.
        if note["method"] == "rules.status" {
            continue;
        }
        assert!(!note.to_string().contains("Zq"), "{note}");
        assert!(note.get("id").is_none(), "another window's answer: {note}");
    }
    assert_eq!(d.tt.requests().len(), requests, "a model was asked");
    assert_eq!(d.meter(), meter);
    let text = std::fs::read_to_string(log).expect("the log");
    assert!(text.contains("chat.search"), "the log is on");
    let marked = text.lines().find(|line| line.contains("Zq"));
    assert_eq!(marked, None, "a mark is in the log");
}

/// T-B2-79 (R1): one more protocol version for all four methods, and the relay's list has them.
#[test]
fn t79_bookkeeping() {
    assert_eq!(svapna_protocol::PROTOCOL_VERSION, 23);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let relay = std::fs::read_to_string(root.join("app/src-tauri/src/relay.rs")).expect("relay");
    let list = relay
        .split_once("pub const ALLOWED_METHODS")
        .and_then(|(_, rest)| rest.split_once("];"))
        .expect("the relay's list")
        .0;
    for name in ["CHAT_FIND", "CHAT_SEARCH", "CHAT_STOP_SEARCH", "CHAT_FILES"] {
        assert_eq!(
            list.matches(&format!("method::{name},")).count(),
            1,
            "{name}"
        );
    }
}
