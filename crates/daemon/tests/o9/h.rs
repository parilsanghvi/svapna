//! The rules wire harness: one project with a seeded rules file, its files and hashes, the three calls, the `rules.status` count and the diagnostics log.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use serde_json::{Value, json};

pub use crate::fixture::unique;
pub use crate::h24::{
    Opts, Probe, World, always, answer, clone_chat, hello_frame, new_chat, one, path_rule, rid,
    rules_file, rules_hash, rules_side, rules_status, rules_text, run_with, same, seed_rules,
    send_to_prompt, shell_rule, start, verdicts, write_rules,
};
pub use crate::support::{Client, D, code, of_type, reason, say};

pub const UNREADABLE: &str = "v = 1\n[[rule\n";
pub const STALE: &str = "0000000000000000000000000000000000000000000000000000000000000000";
pub const NO_PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";

/// A daemon with one project on a plain folder, its rules file still missing.
pub struct L {
    pub w: World,
    pub d: D,
    pub p: String,
}

impl L {
    pub async fn new(label: &str) -> (Self, Client) {
        let _ = log();
        let label = format!("o9-{label}");
        let w = World::new(&label);
        let d = start(&w, &label, &Opts::default());
        let mut c = d.client().await;
        let (_, p) = new_chat(&mut c, &w.plain).await;
        (Self { w, d, p }, c)
    }

    /// As [`L::new`], with a recorded rules file.
    pub async fn seeded(label: &str, text: &str) -> (Self, Client) {
        let (l, c) = Self::new(label).await;
        seed_rules(l.d.home(), &l.p, text);
        (l, c)
    }

    /// As [`L::new`], on the checkout and with a chat whose clone is ready.
    pub async fn with_clone(label: &str) -> (Self, Client, String) {
        let (l, mut c) = Self::new(label).await;
        let (chat, p, _) = clone_chat(&l.d, &mut c, &l.w).await;
        (Self { p, ..l }, c, chat)
    }

    pub fn put(&self, text: &str) {
        write_rules(self.d.home(), &self.p, text);
    }

    pub fn hash(&self) -> Value {
        json!(rules_hash(self.d.home(), &self.p))
    }

    /// The rules file's and its sidecar's bytes; `None` for a missing one.
    pub fn files(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        (
            std::fs::read(rules_file(&self.d, &self.p)).ok(),
            std::fs::read(rules_side(&self.d, &self.p)).ok(),
        )
    }

    /// The hash the sidecar records.
    pub fn recorded(&self) -> Value {
        let bytes = std::fs::read(rules_side(&self.d, &self.p)).expect("sidecar");
        serde_json::from_slice::<Value>(&bytes).expect("sidecar json")["hash"].clone()
    }

    pub async fn list(&self, c: &mut Client) -> Value {
        let r = c.call("rules.list", json!({ "projectId": self.p })).await;
        assert!(r["result"].is_object(), "rules.list: {r}");
        r["result"].clone()
    }

    pub async fn add(&self, c: &mut Client, base: &Value, rule: &Value) -> Value {
        c.call(
            "rules.add",
            json!({ "projectId": self.p, "baseHash": base, "rule": rule }),
        )
        .await
    }

    /// An add on the file as it is now, which must succeed; returns the rule's id.
    pub async fn added(&self, c: &mut Client, rule: &Value) -> String {
        let r = self.add(c, &self.hash(), rule).await;
        let result = r["result"]
            .as_object()
            .unwrap_or_else(|| panic!("{rule}: {r}"));
        assert_eq!(result.len(), 2, "{r}");
        assert_eq!(result["hash"], self.hash(), "{r}");
        result["ruleId"].as_str().expect("ruleId").to_owned()
    }

    pub async fn remove(&self, c: &mut Client, rule: &str) -> Value {
        c.call(
            "rules.remove",
            json!({ "projectId": self.p, "ruleId": rule }),
        )
        .await
    }

    /// A removal from the list, which must succeed with the new file's hash.
    pub async fn removed(&self, c: &mut Client, rule: &str) {
        let r = self.remove(c, rule).await;
        assert_eq!(r["result"], json!({ "hash": self.hash() }), "{r}");
    }

    /// The project's `rules.status` notes on `c`, until none comes for half a second.
    pub async fn statuses(&self, c: &mut Client) -> Vec<Value> {
        let mut out = Vec::new();
        while let Some(s) = rules_status(c, &self.p, Duration::from_millis(500)).await {
            out.push(s);
        }
        out
    }

    /// The diagnostics lines that name the project.
    pub fn logged(&self) -> Vec<Value> {
        log_text()
            .lines()
            .filter(|l| l.contains(&self.p))
            .map(|l| serde_json::from_str(l).expect("a JSON line"))
            .collect()
    }
}

pub fn refused(r: &Value, why: &str, what: &str) {
    assert_eq!(code(r), Some(-32602), "{what}: {r}");
    assert_eq!(reason(r), Some(why), "{what}: {r}");
}

pub fn deny(command: &str) -> Value {
    json!({ "verdict": "deny", "class": "shell", "command": command })
}

/// The ids of a `rules.list` answer, in order.
pub fn ids(list: &Value) -> Vec<Value> {
    let rules = list["rules"].as_array().expect("rules");
    rules.iter().map(|r| r["ruleId"].clone()).collect()
}

fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let path = crate::fixture::lab::base().join(format!("svapna-o9-{}.log", unique()));
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

pub fn log_text() -> String {
    std::fs::read_to_string(log()).expect("log")
}

pub fn read(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(rel);
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{rel}: {e}"))
}
