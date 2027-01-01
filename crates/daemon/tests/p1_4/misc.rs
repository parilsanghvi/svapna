//! Other rules (P1.4 M4, N1, H31, H38, C2, P1.1 P2): T-P1.4-142 to 144, 148, 150, 151, 153.

use std::os::windows::fs::OpenOptionsExt as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::support::{D, F0, Step, gate, grammar, say, store_parity, text, turn};

fn repo_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// Waits for the run to settle: `idle`, or `stopped` after a store failure (P1.5 M1, W19).
async fn wait_idle(d: &D, chat: &str) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !matches!(d.meta(chat)["state"].as_str(), Some("idle" | "stopped")) {
        assert!(Instant::now() < deadline, "the chat never went idle");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// T-P1.4-142 (H31): the sender goes away mid-run; the loop finishes and stores everything.
#[tokio::test]
async fn t142_sender_disconnects() {
    let f = F0::new("t142");
    let d = D::start("t142");
    let g = gate();
    d.tt.push(say("finished").with_step(1, Step::Gate(Arc::clone(&g))));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "go").await;
    loop {
        let e = c
            .chat_event(&chat, Duration::from_secs(10))
            .await
            .expect("event");
        if e["event"]["type"] == "messageStarted" {
            break;
        }
    }
    c.close();
    g.add_permits(1);
    wait_idle(&d, &chat).await;
    let stored = d.messages(&chat);
    assert_eq!(
        stored.last().map(|r| r["state"].clone()),
        Some(json!("finished"))
    );
    let mut c2 = d.client().await;
    let got = c2.call("chat.get", json!({ "chatId": chat })).await;
    let events: Vec<(u64, Value)> = got["result"]["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|e| (e["seq"].as_u64().unwrap_or_default(), e["event"].clone()))
        .collect();
    grammar(&events);
    store_parity(&stored, &events);
    d.tt.push(say("again"));
    let ev = d.run(&mut c2, &chat, "again").await;
    d.check_all(&chat, &ev);
}

/// T-P1.4-143 (L1): two chats run at once, each on its own numbering.
#[tokio::test]
async fn t143_parallel_chats() {
    let f = F0::new("t143");
    let d = D::start("t143");
    d.tt.route(|body| {
        let last = body["contents"].as_array()?.last()?["parts"][0]["text"]
            .as_str()?
            .to_owned();
        let reply = turn(
            &[text(&format!("{last}-1")), text(&format!("-{last}-2"))],
            "STOP",
        );
        Some(reply.with_step(1, Step::Wait(Duration::from_millis(80))))
    });
    let mut c = d.ready().await;
    let a = d.create(&mut c, &f.repo).await;
    let b = d.create(&mut c, &f.repo).await;
    let ra = d.send(&mut c, &a, "alpha").await;
    let rb = d.send(&mut c, &b, "beta").await;
    assert!(ra.get("result").is_some() && rb.get("result").is_some());
    let eva = d.collect(&mut c, &a).await;
    let evb = d.collect(&mut c, &b).await;
    for (ev, word) in [(&eva, "alpha"), (&evb, "beta")] {
        grammar(ev);
        let text: String = ev
            .iter()
            .filter(|(_, e)| e["type"] == "textDelta")
            .map(|(_, e)| e["text"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(text, format!("{word}-1-{word}-2"));
        for (i, (seq, _)) in ev.iter().enumerate() {
            assert_eq!(*seq, i as u64 + 1);
        }
    }
    d.check_all(&a, &eva);
    d.check_all(&b, &evb);
}

/// T-P1.4-148: chats survive a restart; numbering and history go on.
#[tokio::test]
async fn t148_restart() {
    let f = F0::new("t148");
    let d = D::start("t148");
    d.tt.push_all([say("a1"), say("b1")]);
    let mut c = d.ready().await;
    let a = d.create(&mut c, &f.repo).await;
    let b = d.create(&mut c, &f.repo).await;
    let ev_a = d.run(&mut c, &a, "one").await;
    let _ = d.run(&mut c, &b, "two").await;
    let list = c.call("chat.list", json!({})).await["result"].clone();
    let get_a = c.call("chat.get", json!({ "chatId": a })).await["result"].clone();
    drop(c);
    let d = d.restart().await;
    let mut c = d.client().await;
    assert_eq!(c.call("chat.list", json!({})).await["result"], list);
    assert_eq!(
        c.call("chat.get", json!({ "chatId": a })).await["result"],
        get_a
    );
    d.tt.push(say("a2"));
    let r = d.send(&mut c, &a, "three").await;
    assert_eq!(r["result"]["seq"], json!(ev_a.len() + 1));
    let ev = d.collect(&mut c, &a).await;
    d.check_all(&a, &ev);
    let reqs = d.tt.model_requests();
    let body = &reqs.last().expect("request").body;
    assert_eq!(body["contents"][0]["parts"][0]["text"], "one");
    assert_eq!(body["contents"][1]["parts"][0]["text"], "a1");
}

/// T-P1.4-153 (H38): a store failure mid-run ends the run with no final event; the daemon keeps serving.
#[tokio::test]
async fn t153_store_failure() {
    let f = F0::new("t153");
    let d = D::start("t153");
    let g = gate();
    d.tt.push(say("never stored").with_step(1, Step::Gate(Arc::clone(&g))));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "go").await;
    let mut seen = Vec::new();
    loop {
        let e = c
            .chat_event(&chat, Duration::from_secs(10))
            .await
            .expect("event");
        let started = e["event"]["type"] == "messageStarted";
        seen.push(e);
        if started {
            break;
        }
    }
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(d.chat_dir(&chat).join("messages.jsonl"))
        .expect("lock the transcript");
    g.add_permits(1);
    assert!(
        c.quiet(&chat, Duration::from_secs(4)).await,
        "an event was sent that could not be stored"
    );
    let list = c.call("chat.list", json!({})).await;
    assert!(list.get("result").is_some(), "{list}");
    drop(lock);
    wait_idle(&d, &chat).await;
    let stored = d.messages(&chat);
    assert_eq!(
        stored.len(),
        seen.len(),
        "every sent event is stored, nothing more"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    d.tt.push(say("later"));
    loop {
        let r = d.send(&mut c, &chat, "again").await;
        if r.get("result").is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "the chat stayed claimed: {r}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // P1.5 R2, W3, W19: the send first repairs the cut-off run, then runs its own.
    let repair = d.collect(&mut c, &chat).await;
    let last = &repair.last().expect("repair").1;
    assert_eq!(last["state"], "stopped", "{repair:#?}");
    assert_eq!(last["reason"], "interruptedByRestart", "{repair:#?}");
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(ev[0].1["type"], "userMessage", "{ev:#?}");
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("finished"))
    );
}

/// T-P1.4-144 [S] (N1): the tool code uses no process, network or write API; since P2.4 T2, T3 only `files.rs` writes, through a temporary file and one rename.
#[test]
fn t144_tools_spawn_write_connect_nothing() {
    let dir = repo_root()
        .join("crates")
        .join("agent")
        .join("src")
        .join("tools");
    let forbidden = [
        "std::process",
        "tokio::process",
        "Command::new",
        "reqwest",
        "TcpStream",
        "UdpSocket",
        "std::net",
        "fs::write",
        ".write(true)",
        ".append(true)",
        ".create(true)",
        "create_new",
        "remove_file",
        "remove_dir",
        "fs::rename",
        "create_dir",
        "set_permissions",
        "File::create",
        "fs::hard_link",
        "fs::symlink",
    ];
    for e in std::fs::read_dir(&dir).expect("tools dir").flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap_or_default();
        if e.file_name() == "files.rs" {
            for f in &forbidden[..8] {
                assert!(!text.contains(f), "{f} in {}", e.path().display());
            }
            continue;
        }
        for f in forbidden {
            assert!(!text.contains(f), "{f} in {}", e.path().display());
        }
    }
    let manifest =
        std::fs::read_to_string(repo_root().join("crates").join("agent").join("Cargo.toml"))
            .expect("manifest");
    for dep in ["reqwest", "hyper", "ureq", "duct"] {
        assert!(!manifest.contains(dep), "{dep}");
    }
}

/// T-P1.4-150 [S]: every backticked tool or argument name in the system prompt is declared.
#[test]
fn t150_prompt_names() {
    let source = std::fs::read_to_string(repo_root().join("crates/agent/prompts/system.md"))
        .expect("prompt");
    let decls = svapna_agent::tools::declarations();
    let mut known: Vec<String> = decls.iter().map(|d| d.name.clone()).collect();
    for d in &decls {
        if let Some(props) = d.parameters["properties"].as_object() {
            known.extend(props.keys().cloned());
        }
    }
    let names: Vec<&str> = source.split('`').skip(1).step_by(2).collect();
    assert_ne!(names, [] as [&str; 0]);
    for n in names {
        if n.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            assert!(
                known.iter().any(|k| k == n),
                "`{n}` in system.md is not a tool or argument"
            );
        }
    }
}

/// T-P1.4-151 [S] (G1, H13): the generated event types carry no stored-only field; `provider` is there twice, as the one called in `retrying` and the one whose key is needed in the `auth` of `error` (Claude C3 W1, K6).
#[test]
fn t151_generated_types() {
    let ts = std::fs::read_to_string(repo_root().join("app/src/generated/ChatEvent.ts"))
        .expect("ChatEvent.ts");
    for f in ["modelCopy", "author"] {
        assert!(!ts.contains(f), "{f} in ChatEvent.ts");
    }
    let code: Vec<&str> = ts.lines().filter(|l| !l.starts_with(" * ")).collect();
    let with = |word: &str| -> Vec<&str> {
        let own = code.iter().filter(|l| l.contains(word));
        own.copied().collect()
    };
    let auth = with(": AuthStop");
    assert_eq!(auth.len(), 1, "{auth:#?}");
    assert!(auth[0].starts_with("auth?: AuthStop | null"), "{auth:#?}");
    let stop = std::fs::read_to_string(repo_root().join("app/src/generated/AuthStop.ts"))
        .expect("AuthStop.ts");
    assert!(stop.contains("\nprovider: ProviderId | null, };"), "{stop}");
    let fields = with("provider");
    assert_eq!(fields.len(), 1, "{fields:#?}");
    assert!(
        fields[0].starts_with("provider?: ProviderId | null, } | { \"type\": \"layer1Reask\""),
        "the last field of `retrying`: {fields:#?}"
    );
    let part_end = ts
        .split("\"partEnd\"")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .unwrap_or_default();
    assert!(
        !part_end.contains("text"),
        "partEnd.text is stored only: {part_end}"
    );
}
