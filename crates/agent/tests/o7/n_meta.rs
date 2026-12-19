//! The tests' own safety and the repository checks: T-O7-01 to 03, 80.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_agent::prompt::{ONBOARDING_PROMPT_SOURCE, SYSTEM_PROMPT_SOURCE};

use crate::fix::{self, pv};
use crate::scan::{self, BUD, Seen};
use crate::script::*;
use crate::world::*;
use svapna_store::ContextBudgets;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn request(tools: &[&str], text: &str) -> Value {
    let declared: Vec<Value> = tools.iter().map(|t| json!({ "name": t })).collect();
    json!({
        "contents": [{ "role": "user", "parts": [{ "text": text }] }],
        "tools": [{ "functionDeclarations": declared }]
    })
}

/// T-O7-01: every shared scanner passes a clean run and catches a planted fault.
#[test]
fn t01_the_scanners() {
    let clean = Seen {
        requests: vec![request(&scan::TOOLS, "hello")],
        ..Seen::default()
    };
    assert!(scan::nc(&clean).is_ok() && scan::calls(&clean).is_ok());
    let ended = |text: &str| vec![json!({ "type": "onboardingEnded", "x": text })];
    let planted = [
        Seen {
            log: ended("CANARY-T1"),
            ..Seen::default()
        },
        Seen {
            log: ended("NAMECANARY.txt"),
            ..Seen::default()
        },
        Seen {
            diag: vec!["INFO CANARY-T1".to_owned()],
            ..Seen::default()
        },
        Seen {
            meter: vec![json!({ "x": "CANARY-I" })],
            ..Seen::default()
        },
        Seen {
            tasks: vec![json!({ "x": "CONTENT-CANARY" })],
            ..Seen::default()
        },
    ];
    for (i, seen) in planted.iter().enumerate() {
        assert!(scan::nc(seen).is_err(), "planted fault {i}");
    }
    for kind in [
        "userMessage",
        "permissionAsked",
        "permissionAnswered",
        "modeChanged",
    ] {
        assert!(scan::num(&[json!({ "type": kind })]).is_err(), "{kind}");
    }
    assert!(scan::num(&[json!({ "type": "harnessNote" })]).is_ok());

    let mut five = scan::TOOLS.to_vec();
    five.push("run_shell");
    assert!(scan::tools4(&[request(&five, "")]).is_err());
    assert!(scan::tools4(&[request(&scan::TOOLS[..3], "")]).is_err());
    assert!(scan::tools4(&clean.requests).is_ok());

    assert!(scan::cap(&vec![clean.requests[0].clone(); 8], 0, BUD).is_ok());
    assert!(scan::cap(&vec![clean.requests[0].clone(); 9], 0, BUD).is_err());
    let empty = request(&scan::TOOLS, "");
    let bytes = serde_json::to_vec(&empty["contents"]).expect("json").len();
    let fill = usize::try_from(BUD).expect("small") * 3 - bytes;
    assert!(scan::cap(&[request(&scan::TOOLS, &"a".repeat(fill))], 0, BUD).is_ok());
    assert!(scan::cap(&[request(&scan::TOOLS, &"a".repeat(fill + 1))], 0, BUD).is_err());

    let call = json!({ "type": "toolCall", "callId": "c1", "name": "list", "args": {} });
    let result = json!({ "type": "toolResult", "callId": "c1" });
    let with = |messages: Vec<Value>| Seen {
        messages,
        ..Seen::default()
    };
    assert!(scan::calls(&with(vec![call.clone(), result.clone()])).is_ok());
    assert!(scan::calls(&with(vec![call.clone()])).is_err());
    assert!(scan::calls(&with(vec![call, result.clone(), result])).is_err());

    let w = W::new("t01", |_| {});
    assert!(scan::nwr(&w.marks).is_ok());
    fix::put(&w.marks, "unit", "");
    assert!(scan::nwr(&w.marks).is_err());
    assert!(w.root.path.starts_with(env!("CARGO_TARGET_TMPDIR")));
}

/// T-O7-01: a step left over or a call with no answer fails the case.
#[tokio::test]
async fn t01_the_transport() {
    let tt = Tt::default();
    tt.push([say("one")]);
    assert!(tt.done(false).is_err() && tt.done(true).is_ok());
    let w = W::r("t01tt");
    let opts = Opts {
        extra_attempts: 20,
        ..Opts::spare()
    };
    let ran = tokio::spawn(async move { w.ob_with(vec![one(rf("README.md"))], opts).await }).await;
    assert!(ran.is_err(), "an unscripted call fails the case");
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            files(&e.path(), out);
        } else {
            out.push(e.path());
        }
    }
}

/// T-O7-02 and 80: no O7 test can reach a key or the network, and every run goes through the checked entry point.
#[test]
fn t02_no_live_call() {
    let mut all = Vec::new();
    files(&root().join("crates/agent/tests/o7"), &mut all);
    files(&root().join("crates/agent/tests/fixtures/o7"), &mut all);
    assert!(all.len() > 8);
    let banned = [
        ["GEMINI_", "API_KEY"],
        ["Windows", "KeyStore"],
        ["Reqwest", "Transport"],
        ["GeminiProvider::", "production"],
        ["#[ig", "nore"],
        ["recorded", "\": \"live"],
    ];
    for path in all {
        let text = std::fs::read_to_string(&path).expect("text");
        for bad in banned.map(|b| b.concat()) {
            assert!(!text.contains(&bad), "{bad} in {}", path.display());
        }
        if !path.ends_with("world.rs") {
            let bad = ["run_", "task("].concat();
            assert!(!text.contains(&bad), "{} runs unchecked", path.display());
        }
    }
}

/// T-O7-03 (L1, L2, D6): the prompt file's form, and no list of secret names beside P1.4's.
#[test]
fn t03_the_files() {
    for source in [ONBOARDING_PROMPT_SOURCE, SYSTEM_PROMPT_SOURCE] {
        let first = source.lines().next().expect("a line");
        let version = first.strip_prefix("version: ").expect("a version line");
        assert!(version.parse::<u32>().is_ok_and(|n| n > 0));
    }
    let mut sources = Vec::new();
    files(&root().join("crates/agent/src"), &mut sources);
    assert!(sources.iter().any(|p| p.ends_with("tools/propose.rs")));
    for path in sources {
        let text = std::fs::read_to_string(&path).expect("text");
        assert!(
            path.ends_with("tools/paths.rs") || !text.contains("\"id_rsa"),
            "a second secret list in {}",
            path.display()
        );
    }
}

/// T-O7-03 (R6): the caps are fixed in code, whatever `config.toml` says, and its keys are unknown ones.
#[tokio::test]
async fn t03_no_config_key() {
    let w = W::r("t03");
    let keys = "[onboarding]\nmax_calls = 20\nhistory = 100000\n";
    fix::put(&w.home, "config.toml", keys);
    let loaded = w.store.load_config();
    assert!(
        loaded.warnings.is_empty(),
        "P1.2 C3: unknown keys are ignored"
    );
    assert_eq!(loaded.config.context_budgets(), ContextBudgets::default());
    let script = (0..20).map(|i| one(sr(&format!("n{i}"), "lib"))).collect();
    w.ob_with(script, Opts::spare()).await.limit(8);
}

fn file_names(home: &Path) -> Vec<String> {
    let mut all = Vec::new();
    files(home, &mut all);
    let mut names: Vec<String> = all
        .iter()
        .map(|p| {
            p.file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// T-O7-03 (E2): a run leaves only the kinds of file a plain chat leaves.
#[tokio::test]
async fn t03_no_new_file_kind() {
    let (plain, ob) = (W::r("t03plain"), W::r("t03ob"));
    plain
        .plain(vec![one(rf("README.md")), say("hi")], Opts::default())
        .await;
    ob.ob(vec![one(rf("README.md")), one(pr(pv()))]).await;
    assert_eq!(file_names(&plain.home), file_names(&ob.home));
}
