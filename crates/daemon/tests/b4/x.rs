//! Commits made by hand in place of a task's own, so that a case holds any change, and the two methods with their answers as short lines.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::l::*;

/// The word in every hidden file, in a path and in an ordinary diff that no log may hold.
pub const MARK: &str = "ZqMark";
pub const NOBODY: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";

/// A file of a commit made by hand: its mode, path and bytes.
pub type Entry = (&'static str, String, Vec<u8>);

pub fn f(path: &str, text: &str) -> Entry {
    ("100644", path.to_owned(), text.as_bytes().to_vec())
}

/// A hidden file, whose text holds the mark.
pub fn hid(path: &str) -> Entry {
    f(path, &format!("{MARK} {path}\n"))
}

/// A commit on `parent`, or on nothing, with these files set and removed and the message of `like`; its objects are loose.
pub fn made(
    clone: &Path,
    like: &str,
    parent: Option<&str>,
    set: &[Entry],
    gone: &[&str],
) -> String {
    const REF: &str = "refs/b4/made";
    let message = gout(clone, &["log", "-1", "--format=%B", like]);
    let mut text = format!(
        "commit {REF}\ncommitter t <t@example.invalid> 1766000000 +0000\ndata {}\n{message}\n",
        message.len()
    )
    .into_bytes();
    if let Some(parent) = parent {
        text.extend(format!("from {parent}\n").into_bytes());
    }
    for path in gone {
        text.extend(format!("D {path}\n").into_bytes());
    }
    for (mode, path, bytes) in set {
        text.extend(format!("M {mode} inline {path}\ndata {}\n", bytes.len()).into_bytes());
        text.extend(bytes);
        text.push(b'\n');
    }
    let mut git = Command::new("git")
        .args(["-c", "fastimport.unpackLimit=100000"])
        .args(["-c", "core.ignorecase=false"])
        .args(["fast-import", "--quiet", "--force"])
        .current_dir(clone)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .stdin(Stdio::piped())
        .spawn()
        .expect("git");
    let mut input = git.stdin.take().expect("stdin");
    input.write_all(&text).expect("the commit");
    drop(input);
    assert!(git.wait().expect("git").success(), "fast-import");
    let id = gout(clone, &["rev-parse", REF]);
    gout(clone, &["update-ref", "-d", REF]);
    id
}

/// Puts the commit `made` where the task's own one stands: in every chat's records, and as the copy's branch when that one is its tip.
pub fn instead(home: &Path, clone: &Path, own: &str, made: &str) {
    let chats = std::fs::read_dir(home.join("chats")).expect("chats");
    for chat in chats.flatten() {
        for name in ["messages.jsonl", "tasks.jsonl"] {
            let path = chat.path().join(name);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            std::fs::write(&path, text.replace(own, made)).expect("the records");
        }
    }
    if tip(clone) == own {
        gout(clone, &["update-ref", &branch_ref(clone), made]);
    }
}

/// The commits of a chat's finished tasks, oldest first, as (task, commit).
pub fn closed_tasks(l: &L) -> Vec<(String, String)> {
    l.trecs("finished")
        .iter()
        .map(|r| (word(&r["taskId"]), word(&r["commit"])))
        .collect()
}

/// One window that asks about one chat.
pub struct Ask {
    pub c: Client,
    pub chat: String,
}

impl Ask {
    pub async fn new(l: &L) -> Self {
        Self {
            c: l.g.d.client().await,
            chat: l.id().to_owned(),
        }
    }

    pub async fn list(&mut self, task: &str, from: Value) -> Value {
        let params = json!({ "chatId": self.chat, "taskId": task, "from": from });
        self.c.call("task.changes", params).await
    }

    /// The first hundred, which must be there.
    pub async fn files(&mut self, task: &str) -> Value {
        let r = self.list(task, json!(0)).await;
        assert!(r.get("result").is_some(), "task.changes: {r}");
        r["result"].clone()
    }

    /// The first hundred as short lines.
    pub async fn rows(&mut self, task: &str) -> Vec<String> {
        rows(&self.files(task).await)
    }

    pub async fn diff_as(&mut self, task: &str, path: &str, reveal: Option<Value>) -> Value {
        let mut params = json!({ "chatId": self.chat, "taskId": task, "path": path });
        if let Some(reveal) = reveal {
            params["reveal"] = reveal;
        }
        self.c.call("task.diff", params).await
    }

    /// The diff, which must be there.
    pub async fn diff(&mut self, task: &str, path: &str) -> Value {
        let r = self.diff_as(task, path, None).await;
        assert!(r.get("result").is_some(), "{path}: {r}");
        r["result"].clone()
    }

    pub async fn review(&mut self, card: &str, path: &str, reveal: Option<Value>) -> Value {
        let mut params = json!({ "chatId": self.chat, "cardId": card, "path": path });
        if let Some(reveal) = reveal {
            params["reveal"] = reveal;
        }
        self.c.call("review.diff", params).await
    }
}

/// Each file of an answer as `status path +added -removed hidden`, what isn't there left out.
pub fn rows(answer: &Value) -> Vec<String> {
    let files = answer["files"].as_array().expect("files");
    files
        .iter()
        .map(|file| {
            let mut row = format!("{} {}", word(&file["status"]), word(&file["path"]));
            assert_eq!(
                file.get("added").is_some(),
                file.get("removed").is_some(),
                "{file}"
            );
            if let (Some(added), Some(removed)) = (file["added"].as_u64(), file["removed"].as_u64())
            {
                row = format!("{row} +{added} -{removed}");
            }
            if let Some(why) = file["hidden"].as_str() {
                row = format!("{row} {why}");
            }
            row
        })
        .collect()
}

pub fn paths(answer: &Value) -> Vec<String> {
    let files = answer["files"].as_array().expect("files");
    files.iter().map(|file| word(&file["path"])).collect()
}

/// An answer's text from its first `@@` on.
#[track_caller]
pub fn hunks(diff: &Value) -> String {
    let text = diff["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text: {diff}"));
    assert_eq!(text.matches("diff --git ").count(), 1, "one file: {text}");
    text.find("\n@@")
        .map_or_else(String::new, |at| text[at + 1..].to_owned())
}

/// Refused as -32602 with this reason, and with nothing of a file in the answer.
#[track_caller]
pub fn refused(r: &Value, why: &str) {
    assert_eq!((code(r), reason(r)), (Some(-32602), Some(why)), "{r}");
    assert!(!r.to_string().contains(MARK), "{r}");
}

/// A failed read: an internal error that holds nothing of a file.
#[track_caller]
pub fn unread(r: &Value) {
    assert_eq!((code(r), reason(r)), (Some(-32603), None), "{r}");
    assert!(!r.to_string().contains(MARK), "{r}");
}

/// DM3: the process's log names both methods' failures and holds no mark.
pub fn no_mark_logged() {
    let text = std::fs::read_to_string(diagnostics()).expect("the log");
    assert!(
        text.contains("a task's change could not be read"),
        "the log is on"
    );
    let marked = text.lines().find(|line| line.contains(MARK));
    assert_eq!(marked, None, "a path or a text is in the log");
}
