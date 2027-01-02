//! `provider.setKey` and the stored key (T-P1.3-02, 58, 59, 61, 63 to 65, 69, 131).

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{
    AuthCause, CallRequest, Event, Message, Part, Provider as _, ProviderError, Role,
};

use svapna_provider::KeyEntry;
use svapna_store::unchecked_place_for_tests;

use super::support::{D, canary_key, code, expected_entry, fixture};

/// Whether an entry is this home's own: its Gemini key's, or its Claude key's.
fn is_this_homes(seen: &KeyEntry, gemini: &KeyEntry) -> bool {
    let claude = gemini.user.replacen("gemini-", "claude-", 1);
    seen == gemini || *seen == KeyEntry::new(&gemini.service, &claude)
}

fn simple() -> CallRequest {
    CallRequest {
        model: "gemini-4-hydrogen".to_owned(),
        system: String::new(),
        messages: vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "hi".to_owned(),
                provider: None,
            }],
        }],
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

async fn run(d: &D) -> Vec<Event> {
    d.daemon
        .provider()
        .call(simple(), unchecked_place_for_tests().1)
        .events
        .collect()
        .await
}

/// T-P1.3-58, 59 and 02: setKey stores the trimmed key; the next call sends it in the header only (A9, K1, K2, V18).
#[tokio::test]
async fn t58_t59_set_key_then_call() {
    let d = D::start("t58", vec![fixture("synthetic-text-answer")]);
    let key = canary_key();
    let mut raw = d.ready().await;
    let r = raw
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": format!("  {key}\r\n") }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "{r}");
    assert!(d.fake.requests().is_empty(), "setKey made a network call");
    let entry = expected_entry(&d.home.path);
    assert_eq!(&entry, d.daemon.provider().key_entry());
    assert_eq!(d.keys.len(), 1);
    assert_eq!(d.keys.stored(&entry).as_deref(), Some(key.as_str()));
    let events = run(&d).await;
    assert!(
        matches!(events.last(), Some(Event::Finished { .. })),
        "{events:?}"
    );
    let req = &d.fake.requests()[0];
    assert_eq!(req.api_key.expose(), key);
    assert!(!req.path.contains(&key) && !req.path.contains("key="));
    assert!(!format!("{req:?}").contains(&key));
    assert!(!r.to_string().contains(&key));
    for seen in d.keys.seen() {
        assert!(
            is_this_homes(&seen, &entry),
            "another entry was touched (N5): {seen:?}"
        );
    }
}

/// T-P1.3-61: a new key takes effect on the next call (K3).
#[tokio::test]
async fn t61_new_key_next_call() {
    let d = D::start(
        "t61",
        vec![
            fixture("synthetic-text-answer"),
            fixture("synthetic-text-answer"),
        ],
    );
    let mut raw = d.ready().await;
    let (a, b) = (canary_key(), canary_key());
    for k in [&a, &b] {
        let r = raw
            .call("provider.setKey", json!({ "provider": "gemini", "key": k }))
            .await;
        assert_eq!(r["result"], json!({}));
        let _ = run(&d).await;
    }
    let keys: Vec<String> = d
        .fake
        .requests()
        .iter()
        .map(|r| r.api_key.expose().to_owned())
        .collect();
    assert_eq!(keys, vec![a, b]);
}

/// T-P1.3-63: setKey before the handshake (P1.1 N1).
#[tokio::test]
async fn t63_set_key_before_hello() {
    let d = D::start("t63", vec![]);
    let mut raw = d.raw().await;
    let key = canary_key();
    let r = raw
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": key }),
        )
        .await;
    assert_eq!(code(&r), Some(-32001), "{r}");
    assert!(raw.recv().await.is_none(), "connection not closed");
    assert_eq!(d.keys.len(), 0);
    assert!(!r.to_string().contains(&key));
}

/// T-P1.3-64 and 65: setKey validation (K2, V17, P1.1 K11).
#[tokio::test]
async fn t64_t65_set_key_validation() {
    let d = D::start("t64", vec![]);
    let mut raw = d.ready().await;
    let key = canary_key();
    let refused: Vec<Value> = vec![
        json!({ "provider": "gemini", "key": "" }),
        json!({ "provider": "gemini", "key": " \t\r\n" }),
        json!({ "provider": "gemini", "key": "\u{a0}\u{3000}" }),
        json!({ "provider": "gemini" }),
        json!({ "provider": "gemini", "key": 42 }),
        json!({ "key": key }),
        json!({ "provider": "openai", "key": key }),
        json!({ "provider": "", "key": key }),
        json!({ "provider": "../gemini", "key": key }),
        json!({ "provider": "fake", "key": key }),
        json!({ "provider": "Gemini", "key": key }),
        json!({ "provider": "gemini", "key": format!("{key}\u{e9}") }),
        json!({ "provider": "gemini", "key": format!("{key}\u{0}x") }),
        json!({ "provider": "gemini", "key": format!("{key}\nx") }),
        json!({ "provider": "gemini", "key": "k".repeat(513) }),
        json!([key]),
    ];
    for params in refused {
        let r = raw.call("provider.setKey", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params} -> {r}");
        assert!(!r.to_string().contains(&key), "key echoed: {r}");
        assert_eq!(d.keys.len(), 0, "stored after {params}");
    }
    for (params, want) in [
        (
            json!({ "provider": "gemini", "key": "ab cd" }),
            "ab cd".to_owned(),
        ),
        (
            json!({ "provider": "gemini", "key": format!("\u{a0}\u{3000}{key}\u{3000}"), "extra": 1 }),
            key.clone(),
        ),
        (
            json!({ "provider": "gemini", "key": "k".repeat(512) }),
            "k".repeat(512),
        ),
    ] {
        let r = raw.call("provider.setKey", params.clone()).await;
        assert_eq!(r["result"], json!({}), "{params} -> {r}");
        assert_eq!(
            d.keys.stored(&expected_entry(&d.home.path)).as_deref(),
            Some(want.as_str())
        );
    }
    assert!(d.fake.requests().is_empty(), "setKey made a network call");
}

/// T-P1.3-69 and 62: no key, then a removed key: `keyMissing` and no request; only the test entry is read (A10, K3, K4, N5).
#[tokio::test]
async fn t69_t62_key_missing() {
    let d = D::start("t69", vec![fixture("synthetic-text-answer")]);
    let missing = Event::Error(ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    });
    assert_eq!(run(&d).await, vec![missing.clone()]);
    let mut raw = d.ready().await;
    let r = raw
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": canary_key() }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    let entry = expected_entry(&d.home.path);
    d.keys.remove(&entry);
    assert_eq!(run(&d).await, vec![missing]);
    assert!(d.fake.requests().is_empty());
    for seen in d.keys.seen() {
        assert!(is_this_homes(&seen, &entry), "{seen:?}");
    }
}
