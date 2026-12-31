//! The menu of models as a window uses it, and what it leaves in config.toml.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_store::load_config;

use crate::h::{How, T};
use crate::support::{Client, reason};

pub async fn set_model(c: &mut Client, chat: &str, model: &str) -> Value {
    let params = json!({ "chatId": chat, "model": model });
    c.call("chat.setModel", params).await
}

/// The user picks a model for the chat, and new chats start on it.
pub async fn picks(c: &mut Client, chat: &str, model: &str) {
    let answer = set_model(c, chat, model).await;
    assert_eq!(answer["result"], json!({}), "{model}: {answer}");
}

pub async fn set_job(c: &mut Client, job: &str, model: &Value) -> Value {
    c.call("models.set", json!({ "job": job, "model": model }))
        .await
}

pub async fn sets(c: &mut Client, job: &str, model: &Value) {
    let answer = set_job(c, job, model).await;
    assert_eq!(answer["result"], json!({}), "{job} {model}: {answer}");
}

/// Refused as invalid for this reason.
pub fn is_refused(answer: &Value, why: &str) {
    assert_eq!(reason(answer), Some(why), "{answer}");
}

/// The model each job uses, as `chat.list` tells it.
pub async fn jobs(c: &mut Client) -> Value {
    let list = c.call("chat.list", json!({})).await;
    let models = list["result"]["models"].clone();
    assert!(models.is_object(), "{list}");
    models
}

/// The next `models.changed` this window hears.
pub async fn hears(c: &mut Client) -> Value {
    loop {
        let note = c.next_note(Duration::from_secs(30)).await;
        let note = note.expect("models.changed");
        if note["method"] == "models.changed" {
            return note["params"].clone();
        }
    }
}

pub fn config(t: &T) -> PathBuf {
    t.home().join("config.toml")
}

pub fn text(t: &T) -> String {
    std::fs::read_to_string(config(t)).expect("config.toml")
}

/// The same daemon again, on config.toml as it is now.
pub fn as_it_is(t: &T, how: &How) -> How {
    How {
        config: std::fs::read_to_string(config(t)).ok(),
        ..how.clone()
    }
}

/// The name config.toml has for a role.
pub fn named(t: &T, role: &str) -> Option<String> {
    let loaded = load_config(&config(t));
    loaded.config.role_model(role).map(str::to_owned)
}

/// Keeps everyone else from reading or replacing a file until it is dropped.
pub fn locked(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut open = std::fs::OpenOptions::new();
    open.read(true).share_mode(0);
    open.open(path).expect("the file")
}

/// The models of the chat's `modelChanged` records, in order.
pub fn changes(t: &T, chat: &str) -> Vec<String> {
    let records = t.messages(chat);
    let changes = records.iter().filter(|r| r["type"] == "modelChanged");
    changes
        .map(|r| r["model"].as_str().expect("a model").to_owned())
        .collect()
}
