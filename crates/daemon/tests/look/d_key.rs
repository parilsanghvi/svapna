//! EL-T35 (its first case) and EL-T33 through a whole daemon: the live sender as the daemon's transport, on a chat with a private copy.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{GeminiOptions, KeyStore as _, MemoryKeyStore, TokioClock};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};

use crate::fixture::git;
use crate::h::*;
use crate::h24::{always, clone_of, long, new_chat, one, result_texts, run_with};
use crate::live::{Ledger, Live, Task};
use crate::support::{D, NoJitter, say, sweep};

struct Whole {
    d: D,
    root: Root,
    repo: PathBuf,
    fake: Fake,
}

impl Whole {
    /// Stops the daemon first, so its folders can go.
    async fn end(self) {
        let _ = self.d.daemon.stop().await;
    }
}

fn whole(label: &str) -> Whole {
    let root = temp(label);
    let base = long(&root.path);
    let repo = root.dir("hello-app");
    root.write("hello-app/greeting.txt", "hello\n");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    let list = root.dir("money").join("spend.jsonl");
    let fake = Fake::new(&list, TOKENS);
    let home = temp(&format!("{label}-home"));
    let now = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
    let task = Task {
        ledger: Ledger::open(&list, "this-run", "explain-1", now).expect("the list"),
        marks: marks(&[("{BASE}", base.display().to_string())]),
        saved: home.path.join("live-answers.json"),
        fingerprint: "f1".to_owned(),
        secrets: vec![("the key", CANARY.to_owned())],
    };
    let keys = MemoryKeyStore::new();
    let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
    keys.set(&entry, &svapna_protocol::Secret::new(CANARY.to_owned()))
        .expect("the key");
    let daemon = TestDaemon::start_with_options(
        &home.path,
        TestParts {
            keys: Arc::new(keys.clone()),
            transport: Arc::new(Live::new(fake.clone(), task)),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
            resume_gate: None,
            tool_hook: None,
        },
        TestOptions {
            global_excludes: None,
            clones_root: Some(base.join("svwt")),
            shell: None,
            auto: None,
        },
    )
    .expect("start the daemon");
    let d = D {
        daemon,
        tt: fake.tt.clone(),
        keys,
        home,
        key: CANARY.to_owned(),
    };
    Whole {
        d,
        root,
        repo,
        fake,
    }
}

/// EL-T35: a command of the model prints every environment variable: the key is in none of them, nor in what the model gets back, the chat, the log, the list or the saved answers; and each call ends on the list with its real cost.
#[tokio::test]
async fn t35_a_command_never_sees_the_key() {
    let w = whole("t35");
    let mut c = w.d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    clone_of(&w.d, &chat).await.expect("a private copy");
    let command = "env; cat /proc/$$/environ | tr '\\0' '\\n'; echo THE-END";
    w.fake.tt.push_all([
        one("run_shell", &json!({ "command": command })),
        say("That is the environment."),
    ]);
    let _ = run_with(&w.d, &mut c, &chat, always("allowOnce")).await;
    let results = result_texts(&w.d, &chat);
    let printed = &results.first().expect("a result").1;
    assert!(
        printed.contains("PATH=") && printed.contains("THE-END"),
        "{printed}"
    );
    assert!(!printed.contains("CANARY"), "{printed}");
    let sent = w.fake.sent();
    assert_eq!(
        sent.len(),
        2,
        "{:?}",
        sent.iter().map(|r| &r.path).collect::<Vec<_>>()
    );
    assert!(
        sent.iter().all(|r| r.key == CANARY),
        "the sender has the key"
    );
    assert!(sent[1].body.to_string().contains("THE-END"));
    let requests = w.fake.tt.requests();
    sweep(w.d.home(), CANARY, &requests);
    sweep(&w.root.path, CANARY, &requests);

    let lines = parse(&std::fs::read_to_string(&w.fake.list).expect("list"));
    let costs: Vec<&Value> = lines.iter().map(|l| &l["costNanoUsd"]).collect();
    let real = json!(10 * IN + 5 * OUT);
    assert_eq!(costs, [&real, &real], "both answers were read to their end");
    let saved = std::fs::read_to_string(w.d.home().join("live-answers.json")).expect("saved");
    let saved: Value = serde_json::from_str(&saved).expect("json");
    assert_eq!(saved["replies"].as_array().map(Vec::len), Some(2));
    assert!(!w.d.home().join("live-stop.txt").exists());
    drop(c);
    w.end().await;
}

/// EL-T33: a model that calls `list` for ever gets six sends, whatever svapna tries after that, and the task ends by itself.
#[tokio::test]
async fn t33_c_a_model_that_never_ends() {
    let w = whole("t33c");
    let mut c = w.d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    clone_of(&w.d, &chat).await.expect("a private copy");
    for _ in 0..12 {
        w.fake.tt.push(one("list", &json!({ "path": "." })));
    }
    let _ = run_with(&w.d, &mut c, &chat, always("allowOnce")).await;
    assert_eq!(w.fake.sent().len(), 6);
    for sent in w.fake.sent() {
        let asked = &sent.body["generationConfig"]["maxOutputTokens"];
        assert!(asked.as_u64().is_some_and(|n| n <= 8_192), "{asked}");
    }
    let why = std::fs::read_to_string(w.d.home().join("live-stop.txt")).expect("why");
    assert!(why.contains("6 calls"), "{why}");
    assert_eq!(
        parse(&std::fs::read_to_string(&w.fake.list).expect("list")).len(),
        6
    );
    drop(c);
    w.end().await;
}

/// EL-T37: the fingerprint covers what a live task sends: its system prompt is the whole instruction, and its tools are all the declared tools, in their order.
#[tokio::test]
async fn t37_the_fingerprint_covers_what_is_sent() {
    let w = whole("t37");
    let mut c = w.d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    clone_of(&w.d, &chat).await.expect("a private copy");
    w.fake.tt.push(say("It prints the greeting."));
    let _ = run_with(&w.d, &mut c, &chat, always("allowOnce")).await;
    let sent = w.fake.sent();
    let body = &sent[0].body;
    let prompt = svapna_agent::system_prompt().expect("the prompt").text;
    let parts = body["systemInstruction"]["parts"].as_array();
    let system: String = parts
        .into_iter()
        .flatten()
        .filter_map(|p| p["text"].as_str())
        .collect();
    let more = system.strip_prefix(prompt.trim_end());
    assert_eq!(more, Some(""), "sent after the prompt");
    let tools = body["tools"].as_array().expect("tools").iter();
    let tools: Vec<Value> = tools
        .flat_map(|t| t["functionDeclarations"].as_array().expect("declarations"))
        .map(|d| json!([d["name"], d["description"], d["parametersJsonSchema"]]))
        .collect();
    let covered: Vec<Value> = svapna_agent::tools::declarations()
        .into_iter()
        .map(|t| json!([t.name, t.description, t.parameters]))
        .collect();
    let names = |of: &[Value]| of.iter().map(|t| t[0].to_string()).collect::<Vec<_>>();
    assert_eq!(names(&tools), names(&covered));
    assert_eq!(tools, covered);
    assert!(
        sent[0].path.contains(svapna_store::DEFAULT_WAKE_MODEL),
        "{}",
        sent[0].path
    );
    drop(c);
    w.end().await;
}
