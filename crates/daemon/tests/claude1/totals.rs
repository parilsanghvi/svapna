//! Totals and rows of two providers on one daemon, and a home from before (T-C1-02, 19, 20, 22, 25).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::DreamSeams;
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_provider::fake_provider::{FakeProvider, FakeStep};
use svapna_provider::{GeminiOptions, Provider, TokioClock};
use svapna_store::ChatId;

use crate::support::*;

const CLAUDE_CONFIG: &str = "[models]\nwake = \"claude-sonnet-5-6\"\n";

/// Stops the daemon and starts one on the same home and network, with `config` and, if given, a client for Claude's models.
async fn again(d: D, config: &str, claude: Option<&FakeProvider>) -> D {
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    std::fs::write(home.path.join("config.toml"), config).expect("config");
    let parts = TestParts {
        keys: Arc::new(keys.clone()),
        transport: Arc::new(tt.clone()),
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(NoJitter),
        options: GeminiOptions::default(),
        resume_gate: None,
        tool_hook: None,
    };
    let daemon = match claude {
        None => TestDaemon::start(&home.path, parts),
        Some(claude) => {
            let options = TestOptions::default();
            let claude: Arc<dyn Provider> = Arc::new(claude.clone());
            TestDaemon::start_with_claude(&home.path, parts, options, DreamSeams::default(), claude)
        }
    };
    D {
        daemon: daemon.expect("start again"),
        tt,
        keys,
        home,
        key,
    }
}

/// Each provider's calls and input tokens in the first `usage.totals` that fits `is_it`.
async fn totals(c: &mut Client, is_it: impl Fn(&[(String, u64)]) -> bool) -> Vec<(String, u64)> {
    let mut seen = Vec::new();
    loop {
        let note = c.next_note(Duration::from_secs(60)).await;
        let note = note.unwrap_or_else(|| panic!("no such totals; seen: {seen:?}"));
        if note["method"] != "usage.totals" {
            continue;
        }
        let providers = note["params"]["providers"].as_array().expect("providers");
        let calls = providers.iter().map(|p| {
            let name = p["provider"].as_str().expect("a name").to_owned();
            (name, p["calls"].as_u64().expect("calls"))
        });
        let calls: Vec<(String, u64)> = calls.collect();
        if is_it(&calls) {
            return calls;
        }
        seen.push(calls);
    }
}

fn of(calls: &[(&str, u64)]) -> Vec<(String, u64)> {
    let all = calls.iter();
    all.map(|(name, calls)| ((*name).to_owned(), *calls))
        .collect()
}

#[tokio::test]
async fn t19_t22_both_windows_get_both_providers_totals() {
    let f = F0::new("c1t19");
    let mut d = D::start("c1t19");
    let mut c = d.ready().await;
    assert_eq!(totals(&mut c, |_| true).await, of(&[("gemini", 0)]));
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("one"));
    let events = d.run(&mut c, &chat, "a").await;
    d.check_all(&chat, &events);
    d.wait_idle(&chat).await;
    drop(c);
    let change = json!({ "type": "modelChanged", "model": "claude-sonnet-5-6" });
    let id = ChatId::parse(&chat).expect("the chat's id");
    d.daemon
        .store()
        .append_message(&id, change.as_object().expect("a record"))
        .expect("the chat's new model");

    let claude = FakeProvider::new(Arc::new(TokioClock::new()));
    d = again(d, CLAUDE_CONFIG, Some(&claude)).await;
    let (mut c, mut w) = (d.client().await, d.client().await);
    let before = of(&[("gemini", 1)]);
    assert_eq!(
        totals(&mut c, |_| true).await,
        before,
        "Claude isn't named before a call"
    );
    claude.push([FakeStep::chat("two"), FakeStep::chat("three")]);
    for text in ["b", "c"] {
        let events = d.run(&mut c, &chat, text).await;
        store_parity(&d.messages(&chat), &events);
        d.wait_idle(&chat).await;
    }
    claude.assert_done();
    let both = of(&[("gemini", 1), ("claude", 2)]);
    for window in [&mut c, &mut w] {
        assert_eq!(totals(window, |calls| calls == both).await, both);
    }
    assert_eq!(
        d.tt.model_requests().len(),
        1,
        "Gemini got its own call only"
    );
    let rows = d.meter();
    let names: Vec<&Value> = rows.iter().map(|row| &row["provider"]).collect();
    assert_eq!(names, ["gemini", "claude", "claude"]);
    drop((c, w));

    d = again(d, "", None).await;
    let mut c = d.client().await;
    assert_eq!(totals(&mut c, |_| true).await, both, "after a restart");
}

#[tokio::test]
async fn t02_a_claude_name_in_the_config_sends_nothing() {
    let f = F0::new("c1t02");
    let d = D::with_config("c1t02", CLAUDE_CONFIG);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let events = d.run(&mut c, &chat, "hello").await;
    let errors = of_type(&events, "error");
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0]["kind"], "authFailed");
    assert_eq!(
        errors[0]["message"],
        "The Claude key is missing or was rejected. Set it again."
    );
    assert!(d.tt.requests().is_empty(), "{:?}", d.tt.requests());
    assert_eq!(d.meter(), [] as [serde_json::Value; 0]);
}

/// The files chats and the meter are kept in, with their bytes; a chat's workspace record is checked anew at each start.
fn kept(d: &D) -> BTreeMap<PathBuf, Vec<u8>> {
    let home = d.still_home();
    let of_chats = all_files(&home.join("chats")).into_iter().filter(|file| {
        let is_lines = file.0.extension().is_some_and(|end| end == "jsonl");
        is_lines || file.0.ends_with("meta.json")
    });
    of_chats.chain(all_files(&home.join("usage"))).collect()
}

#[tokio::test]
async fn t20_a_row_from_a_later_version_does_no_harm() {
    let f = F0::new("c1t20");
    let mut d = D::start("c1t20");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("one"));
    d.run(&mut c, &chat, "a").await;
    d.wait_idle(&chat).await;
    drop(c);
    let meter = d.home().join("usage").join("meter");
    let file = std::fs::read_dir(meter)
        .expect("the meter")
        .flatten()
        .next();
    let file = file.expect("this month's file").path();
    let mut future = d.meter().remove(0);
    future["id"] = json!("019ad000-0000-7000-8000-0000000000f1");
    future["provider"] = json!("future");
    future["calls"] = json!(500);
    let mut text = std::fs::read_to_string(&file).expect("rows");
    text.push_str(&format!("{future}\n"));

    std::fs::write(&file, &text).expect("a row more");
    d = again(d, "", None).await;
    let mut c = d.client().await;
    assert_eq!(totals(&mut c, |_| true).await, of(&[("gemini", 1)]));
    d.tt.push(say("two"));
    d.run(&mut c, &chat, "b").await;
    let two = of(&[("gemini", 2)]);
    assert_eq!(totals(&mut c, |calls| calls == two).await, two);
    let now = std::fs::read_to_string(&file).expect("rows");
    assert!(now.starts_with(&text), "the row stays as it was");
    let usage = d.home().join("usage");
    assert!(!usage.join("future.json").exists() && !usage.join("claude.json").exists());
}

#[tokio::test]
async fn t25_reading_an_old_home_changes_no_file() {
    let f = F0::new("c1t25");
    let mut d = D::start("c1t25");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push_all([turn(&[call("list", &json!({}))], "STOP"), say("one")]);
    d.run(&mut c, &chat, "a").await;
    d.tt.push(cut_off("tw"));
    d.run(&mut c, &chat, "b").await;
    d.wait_idle(&chat).await;
    drop(c);
    d = again(d, "", None).await;

    let file = d.chat_dir(&chat).join("messages.jsonl");
    let mut old = std::fs::read_to_string(&file).expect("messages");
    for kind in ["answered", "toolCalls", "cutOff"] {
        let field = format!(",\"finishKind\":\"{kind}\"");
        assert!(old.contains(&field), "{kind}: {old}");
        old = old.replace(&field, "");
    }
    assert!(!old.contains("finishKind"));
    std::fs::write(&file, &old).expect("records of the version before");
    let before = kept(&d);
    assert!(before.len() > 4, "{:?}", before.keys());

    d = again(d, "", None).await;
    let mut c = d.client().await;
    assert_eq!(totals(&mut c, |_| true).await, of(&[("gemini", 3)]));
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"].as_array().map(Vec::len), Some(1));
    let from_start = json!({ "chatId": chat, "afterSeq": 0 });
    let opened = c.call("chat.subscribe", from_start).await;
    assert!(opened.get("result").is_some(), "{opened}");
    let first = c.chat_event(&chat, Duration::from_secs(30)).await;
    assert!(first.is_some(), "the chat is shown");
    drop(c);
    d = again(d, "", None).await;
    let after = kept(&d);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &before {
        assert!(after[path] == *bytes, "{} changed", path.display());
    }
}
