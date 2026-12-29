//! What needs a tool hook, the project config's clone settings or a process of the agent: T-O7-13, 15 and 22 b.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use serde_json::{Value, json};
use svapna_agent::run::ToolHook;
use svapna_daemon_lib::provider::{GeminiOptions, MemoryKeyStore, TokioClock};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};

use crate::h::*;
use crate::h24::{Probe, hello_frame, posix, run_with};
use crate::support::{NoJitter, canary_key};

/// T-O7-13: a process in the agent's job that sends `onboarding.start` gets -32004 with a null id, and nothing is created (G1, P2.4 C1).
#[tokio::test]
async fn t13_agent_process_cannot_start() {
    let l = L::new("t13");
    let mut c = l.d.ready().await;
    let (chat, _) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &chat).await;
    let projects = project_files(&l.d);
    let frame = json!({
        "jsonrpc": "2.0", "id": 2, "method": "onboarding.start",
        "params": { "folder": folder(&l.w.repo) },
    });
    let probe = Probe::new(&l.w, &l.d, "start", &[hello_frame(), frame]);
    l.d.tt.push_all([
        one("run_shell", &json!({ "command": probe.command() })),
        say("ok"),
    ]);
    let _ = run_with(&l.d, &mut c, &chat, |_| Some("allowOnce")).await;
    let out = probe.output();
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first = first.unwrap_or_else(|| panic!("the probe never connected: {out}"));
    let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(first["error"]["code"], -32004, "{out}");
    assert!(first["id"].is_null(), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    assert!(onboarding_chats(&mut c).await.is_empty());
    assert_eq!(project_files(&l.d), projects);
    assert_eq!(l.requests(), 2, "the plain chat's two");
}

/// T-O7-15: an onboarding clone holds the uncommitted edit and the new file, but the project's install and copy list, which a plain chat's clone gets, are skipped; the listing names the new file (G6, O2 F4).
#[tokio::test]
async fn t15_clone_takes_no_config() {
    let l = L::new("t15");
    let mut c = l.d.ready().await;
    let (first, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &first).await;
    let marker = l.w.base.join("installs.txt");
    let install = format!("echo ran >> {}", posix(&marker));
    let changes = json!({ "copyIgnored": [".env.local", "cache/**"], "install": install });
    let config = config_with(&mut c, &project, &changes).await;
    let _ = set_config(&mut c, &project, config).await;
    let (plain, _) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    l.d.tt.push(pr(&pv()));
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    for (id, copied) in [(&plain, true), (&chat, false)] {
        let clone = clone_dir(&l.d, id);
        for name in [".env.local", "cache/c.bin"] {
            assert_eq!(clone.join(name).exists(), copied, "{name}, plain {copied}");
        }
        let edited = std::fs::read_to_string(clone.join("src/b.js")).expect("b.js");
        assert_eq!(edited, "// b, edited\n");
        assert!(clone.join("src/new.js").exists());
        let log = l.d.log(id);
        let installs = of(&log, "install");
        assert_eq!(installs.len(), usize::from(copied), "{installs:?}");
        let record = std::fs::read(l.d.chat_dir(id).join("workspace.json")).expect("workspace");
        let record: Value = serde_json::from_slice(&record).expect("json");
        for name in ["install", "copiedItems"] {
            assert_eq!(record.get(name).is_some(), copied, "{name}: {record}");
        }
    }
    let ran = std::fs::read_to_string(&marker).expect("the plain chat's install");
    assert_eq!(ran.lines().count(), 1, "{ran}");
    let listing = l.d.messages(&chat)[0].clone();
    assert_eq!(listing["kind"], "onboardingListing");
    assert!(listing.to_string().contains("new.js"), "{listing}");
}

/// Blocks a tool's read from when it is armed until it is let go.
#[derive(Default)]
struct Block {
    armed: AtomicBool,
    inside: AtomicBool,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Block {
    fn enter(&self) {
        if self.armed.swap(false, Ordering::SeqCst) {
            self.inside.store(true, Ordering::SeqCst);
            let open = self.open.lock().expect("lock");
            drop(self.opened.wait_while(open, |o| !*o).expect("wait"));
        }
    }

    fn let_go(&self) {
        *self.open.lock().expect("lock") = true;
        self.opened.notify_all();
    }
}

/// A world and a daemon whose tools call `hook` before each entry.
fn hooked(label: &str, hook: ToolHook) -> L {
    let w = world(label);
    let home = Root::new(&format!("o7d-{label}-home"));
    let (tt, keys) = (Tt::default(), MemoryKeyStore::new());
    let parts = TestParts {
        keys: Arc::new(keys.clone()),
        transport: Arc::new(tt.clone()),
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(NoJitter),
        options: GeminiOptions::default(),
        resume_gate: None,
        tool_hook: Some(hook),
    };
    let options = TestOptions {
        clones_root: Some(w.svwt.clone()),
        ..TestOptions::default()
    };
    let daemon = TestDaemon::start_with_options(&home.path, parts, options).expect("start");
    let key = canary_key();
    let d = D {
        daemon,
        tt,
        keys,
        home,
        key,
    };
    L { w, d }
}

/// T-O7-22 b: a Stop while the first of a turn's two calls runs: the second is not run, "interrupted by the user", and the run stops with no other request (H7, P1.5 S1 to S4).
#[tokio::test]
async fn t22_stop_between_tools() {
    let block = Arc::new(Block::default());
    let hook = Arc::clone(&block);
    let l = hooked("t22b", Arc::new(move || hook.enter()));
    let mut c = l.d.ready().await;
    let g = gate();
    let calls = [
        call("search", &json!({ "pattern": "SENT" })),
        call("read_file", &json!({ "path": "src/b.js" })),
    ];
    let two = turn(&calls, "STOP");
    l.d.tt.push_all([
        rf("README.md"),
        rf("package.json"),
        held(two, &g),
        pr(&pv()),
    ]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    requested(&l, 3).await;
    block.armed.store(true, Ordering::SeqCst);
    open(&g);
    until(30, "the search", || block.inside.load(Ordering::SeqCst)).await;
    let r = on_chat(&mut c, "chat.cancel", &chat).await;
    block.let_go();
    assert!(r["result"].is_object(), "{r}");
    ended(&l.d, &chat).await;
    let records = l.d.messages(&chat);
    let results = of(&records, "toolResult");
    assert_eq!(results.len(), 4, "{results:#?}");
    assert_eq!(results[3]["outcome"], "notRun");
    let text = results[3]["modelCopy"].to_string();
    assert!(text.contains("interrupted by the user"), "{text}");
    assert_eq!(errors(&l.d, &chat)[0].0, "userStopped");
    assert!(of(&records, "onboardingProposal").is_empty());
    let end = &of(&l.d.log(&chat), "onboardingEnded")[0];
    assert_eq!(
        (&end["outcome"], &end["calls"]),
        (&json!("stopped"), &json!(3))
    );
    assert_eq!(l.requests(), 3);
}
