//! What the cases ask over the pipe, and what they hold an answer against.

use serde_json::{Value, json};

use crate::c::C;
use crate::w::*;

/// What a method answers when it works.
#[track_caller]
pub fn result(mut r: Value) -> Value {
    assert!(r.get("error").is_none(), "{r}");
    r["result"].take()
}

/// Waits for this while time goes by as in [`Dd::to`], step by step and no further than `limit`, however slow the machine is.
pub async fn until_by(dd: &Dd, limit: &str, what: &str, done: impl FnMut() -> bool) {
    let what = format!("{what}, with the clock no further than {limit}");
    let goes_by = async {
        dd.to(limit).await;
        std::future::pending::<()>().await;
    };
    tokio::select! {
        biased;
        () = until(&what, done) => {}
        () = goes_by => {}
    }
}

pub async fn ok(c: &mut C, method: &str, params: Value) -> Value {
    let r = c.call(method, params).await;
    assert!(r.get("error").is_none(), "{method}: {r}");
    r["result"].clone()
}

/// The data of a dream's own refusal.
pub async fn refused(c: &mut C, method: &str, params: Value) -> Value {
    let r = c.call(method, params).await;
    assert_eq!(r["error"]["code"], -32012, "{method}: {r}");
    r["error"]["data"].clone()
}

/// A call whose params are wrong.
pub async fn wrong(c: &mut C, method: &str, params: Value) {
    let r = c.call(method, params.clone()).await;
    assert_eq!(r["error"]["code"], -32602, "{method} {params}: {r}");
}

pub async fn settings(c: &mut C) -> Value {
    ok(c, "dream.settings", json!({})).await
}

/// Every `dream.changed` this window was sent before now.
pub async fn pushes(c: &mut C) -> usize {
    // What was sent before the answer is there before it.
    ok(c, "dream.status", json!({})).await;
    let lines = c.got().into_iter();
    let own: Vec<Value> = lines
        .filter(|line| line["method"] == "dream.changed")
        .map(|line| line["params"].clone())
        .collect();
    assert!(own.iter().all(|params| *params == json!({})), "{own:?}");
    own.len()
}

pub fn answer(enabled: bool, providers: &[&str], keep_awake: bool) -> Value {
    json!({ "enabled": enabled, "providers": providers, "keepAwake": keep_awake })
}

/// The yes of the card, which TF holds every later request against.
pub async fn say_yes(dd: &mut Dd, providers: &[&str]) {
    dd.tf.allow(true);
    let yes = ok(&mut dd.a, "dream.consent", answer(true, providers, false)).await;
    assert_eq!(yes, json!({}));
}

/// `dream.setSettings` that works.
pub async fn set(dd: &mut Dd, params: Value) {
    let done = ok(&mut dd.a, "dream.setSettings", params).await;
    assert_eq!(done, json!({}));
}

pub fn file(dd: &Dd) -> String {
    std::fs::read_to_string(dd.off().config_file()).unwrap_or_default()
}

/// A start of a daemon whose user has stored a key before, with this file; none leaves it.
pub fn with_file(text: Option<&str>) -> How {
    How {
        config: text.map(str::to_owned),
        ..How::default()
    }
}

/// The next start on the same PC.
pub fn next_start() -> How {
    How {
        keyless: true,
        ..again()
    }
}
