//! Secrets and the diagnostics log, how often the windows are told, and dreams off (T-D9-06, 14 d, 22 and 45).

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore};
use svapna_protocol::Secret;

use crate::nodes::PA;
use crate::support::all_files;
use crate::w::{Logged, Opts};
use crate::x::*;

const HELD: &str = "TESTONLY-0123456789-abc";
const PEM: &str = "-----BEGIN OPENSSH PRIVATE KEY-----";

/// A keychain the test can break, as a whole or for the tool servers' keys only.
#[derive(Clone, Default)]
pub struct Keys {
    inner: MemoryKeyStore,
    is_broken: Arc<AtomicBool>,
    pub are_servers_locked: Arc<AtomicBool>,
}

impl KeyStore for Keys {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        let is_locked =
            entry.user.starts_with("mcp-") && self.are_servers_locked.load(Ordering::SeqCst);
        if is_locked || self.is_broken.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unavailable);
        }
        self.inner.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.inner.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.inner.delete(entry)
    }
}

/// Runs the named test again in a process of its own with the token in its environment, and says whether this is that process.
fn alone(test: &str) -> bool {
    if std::env::var("D9_ALONE").is_ok_and(|name| name == test) {
        return true;
    }
    let out = Command::new(std::env::current_exe().expect("current exe"))
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env("D9_ALONE", test)
        .env("GITHUB_TOKEN", HELD)
        .output()
        .expect("run the test alone");
    let printed = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && printed.contains("1 passed"),
        "{test} alone:\n{printed}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    false
}

fn secret(name: &str) -> Value {
    json!({ "reason": "secret", "name": name })
}

/// T-D9-06 and the log of T-D9-45 and QUIET.
#[tokio::test(flavor = "multi_thread")]
async fn t06_t45_secrets_and_the_log() {
    if !alone("wire::t06_t45_secrets_and_the_log") {
        return;
    }
    let log = Logged::start();
    let keys = Keys::default();
    let opts = Opts {
        key_store: Some(Arc::new(keys.clone())),
        ..Opts::default()
    };
    let mut x = X::with("t06", opts).await;
    let ch1 = x.at.ch1.clone();
    let before = x.files();
    let key = x.w.d().key.clone();
    for (text, name) in [
        (format!("Log in with {HELD} first"), "GITHUB_TOKEN"),
        (format!("The key is {key}."), "svapna key"),
        (format!("Mind {PEM}"), "private key"),
    ] {
        let r = x.a.call("pending.add", X::rem(&ch1, &text)).await;
        assert_refused(name, &r, &secret(name));
        let two = json!([typed(&format!("Use pnpm.\n{text}"))]);
        let mut data = secret(name);
        data["line"] = json!(2);
        assert_refused(name, &x.save(two).await, &data);
        let padded = format!("{text}{}", "a".repeat(300));
        let r = x.a.call("pending.add", X::rem(&ch1, &padded)).await;
        assert_reason("too long", &r, "tooLong");
        let spans = json!([typed("/remember "), pasted(&text)]);
        let params = json!({ "chatId": ch1, "spans": spans });
        let r = x.a.call("pending.add", params).await;
        assert_reason("pasted", &r, "pasted");
    }
    keys.is_broken.store(true, Ordering::SeqCst);
    let unavailable = json!({ "reason": "secretsUnavailable" });
    let r = x.a.call("pending.add", X::rem(&ch1, "Use tabs.")).await;
    assert_refused("no keychain", &r, &unavailable);
    let r = x.save(json!([typed("Use tabs.")])).await;
    assert_refused("no keychain", &r, &unavailable);
    keys.is_broken.store(false, Ordering::SeqCst);
    assert_eq!((x.files(), told(&x.a)), (before, vec![]));

    for (path, bytes) in all_files(&x.home()) {
        let text = String::from_utf8_lossy(&bytes);
        for value in [HELD, &key, PEM] {
            assert!(!text.contains(value), "{}", path.display());
        }
    }
    let sent = format!("{:?}{:?}", x.a.got(), x.b.got());
    for value in [HELD, &key, PEM] {
        assert!(!sent.contains(value), "in an answer or an event");
        assert!(!log.text().contains(value), "in the log");
    }
    let lower = HELD.to_lowercase();
    let (id, _) = x.add(&ch1, &format!("Say {lower}")).await;
    x.a.call("pending.drop", json!({ "itemId": id })).await;

    x.add(&ch1, "MARKER one").await;
    x.save(json!([typed("MARKER two\n"), pasted("MARKER skipped")]))
        .await;
    x.a.call("pending.add", X::rem(&ch1, "MARKER\tbad")).await;
    x.seam.refuse("write pending/PA.json");
    let r = x.a.call("pending.add", X::rem(&ch1, "MARKER full")).await;
    assert_reason("a full disk", &r, "dreamStateBusy");
    x.seam.calm();
    let off = x.stop().await;
    off.edit_pending(|file| {
        let form = json!({ "form": "preferences" });
        file["items"]["w0000091"] = forged("w0000091", "MARKER forged", &form);
        file["items"][W2]["text"] = json!("MARKER changed");
    });
    let x = off.start().await;
    x.check("the log");
    let warned = |id: &str| {
        let lines = log.lines(id);
        lines.iter().filter(|line| line.contains("WARN")).count()
    };
    assert_eq!(warned("w0000091"), 1, "{:?}", log.lines("w0000091"));
    assert_eq!(warned(W2), 1, "{:?}", log.lines(W2));
    let text = log.text();
    assert!(!text.contains("MARKER") && !text.contains(&lower), "QUIET");
    x.w.stop().await;
}

/// T-D9-45: each call that changes the list tells both windows once, and no other call does.
#[tokio::test(flavor = "multi_thread")]
async fn t45_how_often_they_are_told() {
    let mut x = X::new("t45").await;
    let (ch1, ch2) = (x.at.ch1.clone(), x.at.ch2.clone());
    let one = |text: &str| json!({ "projectId": PA, "spans": [typed(text)] });
    let mut times = 0;
    for (what, method, params, tells) in [
        ("add", "pending.add", X::rem(&ch1, "One"), true),
        ("another source", "pending.add", X::rem(&ch2, "one"), true),
        ("a refusal", "pending.add", X::rem(&ch1, ""), false),
        ("list", "pending.list", json!({ "projectId": PA }), false),
        ("save", "project.setPreferences", one("Two\nThree"), true),
        ("again", "project.setPreferences", one("Two\nThree"), false),
        ("order", "project.setPreferences", one("Three\nTwo"), false),
        ("refused", "project.setPreferences", one("a\tb"), false),
        (
            "load",
            "project.preferences",
            json!({ "projectId": PA }),
            false,
        ),
        ("fewer", "project.setPreferences", one("Two"), true),
        ("drop", "pending.drop", json!({ "itemId": W1 }), true),
        ("twice", "pending.drop", json!({ "itemId": W1 }), false),
    ] {
        x.a.call(method, params).await;
        times += usize::from(tells);
        told_times(&mut x.a, times).await;
        told_times(&mut x.b, times).await;
        assert!(told(&x.a).iter().all(|project| project == PA), "{what}");
    }
    x.check("t45");
    x.w.stop().await;
}

/// T-D9-22: the list works in every setting, and says when dreams are off.
#[tokio::test(flavor = "multi_thread")]
async fn t22_dreams_off() {
    for (config, is_off) in [
        ("# nothing\n", true),
        ("[dreams]\nenabled = false\n", true),
        ("[dreams]\nenabled = \"yes\"\n", true),
        ("dreams = 3\n", true),
        ("[dreams]\nenabled = true\n", true),
        (ON, false),
    ] {
        let opts = Opts {
            config: config.to_owned(),
            ..Opts::default()
        };
        let mut x = X::with("t22", opts).await;
        let ch1 = x.at.ch1.clone();
        let off = is_off.then_some(json!(true));
        let r = x.a.call("pending.add", X::rem(&ch1, "Use tabs.")).await;
        assert_eq!(r["result"].get("dreamsOff"), off.as_ref(), "{config}: {r}");
        assert_eq!(r["result"]["added"], json!(true), "{config}");
        let r = x.save(json!([typed("Use pnpm.")])).await;
        assert_eq!(r["result"].get("dreamsOff"), off.as_ref(), "{config}: {r}");
        assert_eq!(x.items().await.len(), 2, "{config}");
        let runs = x.home().join("dreams").join("runs");
        let has_run = std::fs::read_dir(runs).is_ok_and(|mut runs| runs.next().is_some());
        assert!(!has_run && x.w.tt.requests().is_empty(), "{config}");
        x.w.stop().await;
    }
}

/// T-D9-14 d and T-D9-45: the record is flushed before the item, and the app may call the five.
#[test]
fn t14_d_t45_the_sources() {
    let read = |path: &str| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(root.join(path));
        text.unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let body = |text: &str, start: &str| {
        let (_, rest) = text.split_once(start).unwrap_or_else(|| panic!("{start}"));
        rest.split("\n}\n").next().expect("a body").to_owned()
    };
    let chats = read("src/chats.rs");
    let store = body(&chats, "pub fn store_remembered(");
    assert!(store.contains("store.append_message_flushed(chat"));
    let chat = read("../store/src/chat.rs");
    let flushed = chat.split_once("pub fn append_message_flushed(");
    let flushed = flushed.expect("it").1.split("\n    }\n").next();
    let call = "self.append_message_with(id, body, false, true, true)";
    assert!(flushed.expect("its body").contains(call));
    let jsonl = read("../store/src/jsonl.rs");
    let append = body(&jsonl, "fn append_with(");
    assert!(append.contains("written.and_then(|()| flush(&handle, file))"));
    assert!(body(&jsonl, "\nfn flush(").contains("handle.sync_data()?"));
    let relay = read("../../app/src-tauri/src/relay.rs");
    let names = [
        "PENDING_ADD",
        "PENDING_LIST",
        "PENDING_DROP",
        "PROJECT_SET_PREFERENCES",
        "PROJECT_PREFERENCES",
    ];
    for name in names {
        assert!(relay.contains(&format!("method::{name},")), "{name}");
    }
    assert_eq!(svapna_protocol::PROTOCOL_VERSION, 27);
}
