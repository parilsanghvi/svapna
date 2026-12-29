//! The daemon side of P2.2: background clones and `chat.workspace` (W1, S1, S2, PR1), `chat.delete` (X1 to X3) and the start-up recovery (Y9): T-P2.2-01, 02, 18, 40, 41, 62, 92, 93, 97 to 99, 109.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, ProjectId, Store};

use crate::h::{Lab, put};
use crate::support::*;

const LONG: Duration = Duration::from_secs(120);

/// Every `chat.workspace` note for `chat` on `c` until one in a final state (not `preparing`).
async fn workspace_notes(c: &mut Client, chat: &str, wait: Duration) -> Vec<Value> {
    let deadline = Instant::now() + wait;
    let mut out = Vec::new();
    let mut kept = std::collections::VecDeque::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(v) = c.next_note(left).await else {
            break;
        };
        if v["method"] == "chat.workspace" && v["params"]["chatId"] == chat {
            let done = v["params"]["state"] != "preparing";
            out.push(v["params"].clone());
            if done {
                break;
            }
        } else {
            kept.push_back(v);
        }
    }
    for v in kept.into_iter().rev() {
        c.notes.push_front(v);
    }
    out
}

/// Waits for the chat's record to leave `preparing`.
async fn wait_prepared(d: &D, chat: &str) -> svapna_store::WorkspaceRecord {
    let store = d.daemon.store();
    let id = ChatId::parse(chat).expect("chat id");
    let deadline = Instant::now() + LONG;
    loop {
        if let Ok(Some(r)) = store.read_workspace(&id)
            && r.state != WorkspaceState::Preparing
        {
            return r;
        }
        assert!(
            Instant::now() < deadline,
            "the workspace never left preparing"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn r1_with_u(label: &str) -> Lab {
    let lab = Lab::new(label);
    let _ = lab.r1();
    lab.u();
    lab
}

/// T-P2.2-01: `chat.create` answers at once; every connection gets `preparing`, then `ready` with the report (W1, S1, S2, PR1, A12).
#[tokio::test]
async fn t01_background_clone() {
    let lab = r1_with_u("d01");
    let d = D::with(
        "p22t01",
        Setup {
            excludes: Some(lab.excludes.clone()),
            ..Setup::default()
        },
    );
    let mut a = d.client().await;
    let mut b = d.client().await;
    let start = Instant::now();
    let chat = d.create(&mut a, &lab.repo).await;
    assert!(
        start.elapsed() < Duration::from_secs(15),
        "chat.create waited for the clone"
    );
    let list = a.call("chat.list", json!({})).await;
    let state = list["result"]["chats"][0]["workspaceState"].clone();
    assert!(state == "preparing" || state == "ready", "{state}");
    for c in [&mut a, &mut b] {
        let notes = workspace_notes(c, &chat, LONG).await;
        assert!(notes.len() >= 2, "{notes:?}");
        assert_eq!(notes[0]["state"], "preparing");
        assert_eq!(notes[0]["kind"], "clone");
        assert!(notes[0].get("report").is_none());
        let last = notes.last().expect("ready");
        assert_eq!(last["state"], "ready", "{notes:?}");
        assert!(
            notes[..notes.len() - 1]
                .iter()
                .all(|n| n["state"] == "preparing")
        );
        let short = &chat[chat.len() - 8..];
        assert_eq!(last["branch"], format!("svapna/{short}"));
        assert!(
            last["path"].as_str().is_some_and(|p| p.ends_with(short)),
            "{last}"
        );
        assert_eq!(last["startFolder"], "");
        assert_eq!(last["sourceBranch"], "main");
        assert_eq!(last["report"]["copied"], 6);
        assert_eq!(last["report"]["deleted"], 2);
    }
    let list = a.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["workspaceState"], "ready");
}

/// T-P2.2-02: a run started while `preparing` waits: `ready` arrives before the run's first event (W1, A12, Y14 on Q31).
#[tokio::test]
async fn t02_run_waits_for_clone() {
    let lab = r1_with_u("d02");
    let d = D::start("p22t02");
    let mut a = d.ready().await;
    d.tt.push(say("ok"));
    let chat = d.create(&mut a, &lab.repo).await;
    let r = a
        .call(
            "chat.send",
            json!({ "chatId": chat, "message": [{ "text": "hi", "origin": "typed" }] }),
        )
        .await;
    assert!(r.get("result").is_some(), "chat.send waited or failed: {r}");
    let deadline = Instant::now() + LONG;
    let mut ready_at = None;
    let mut first_event_at = None;
    let mut n = 0_usize;
    while first_event_at.is_none() {
        let left = deadline.saturating_duration_since(Instant::now());
        let v = a.next_note(left).await.expect("notes");
        n += 1;
        if v["method"] == "chat.workspace" && v["params"]["state"] == "ready" {
            ready_at = Some(n);
        }
        if v["method"] == "chat.event" && v["params"]["event"]["type"] == "messageStarted" {
            first_event_at = Some(n);
        }
    }
    assert!(
        ready_at.is_some_and(|r| Some(r) < first_event_at),
        "the run did not wait for the clone"
    );
    assert_eq!(d.tt.model_requests().len(), 1);
}

/// T-P2.2-18: a chat from before this package has no workspace state, then gets its clone at its next run (W1, A12, Y14 on Q46).
#[tokio::test]
async fn t18_pre_package_chat() {
    let lab = r1_with_u("d18");
    let home = crate::fixture::Root::new("p22t18-home");
    let store = Store::open(&home.path);
    let project = ProjectId::parse("0193a1b2-c3d4-7e5f-8a9b-0123456789ab").expect("project");
    let chat = store
        .create_chat(&project, &lab.repo.display().to_string())
        .expect("create")
        .chat_id;
    drop(store);
    let d = D::with(
        "p22t18",
        Setup {
            home: Some(home.path.clone()),
            ..Setup::default()
        },
    );
    let mut c = d.ready().await;
    let list = c.call("chat.list", json!({})).await;
    let info = &list["result"]["chats"][0];
    assert_eq!(info["chatId"], chat.as_str());
    assert!(info.get("workspaceState").is_none(), "{info}");
    assert!(
        !home.path.join("svwt").exists(),
        "a clone was made at start"
    );
    d.tt.push(say("ok"));
    let _ = d.send(&mut c, chat.as_str(), "go").await;
    let rec = wait_prepared(&d, chat.as_str()).await;
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert_eq!(
        rec.base_commit,
        Some(lab.hg(&lab.repo, &["rev-parse", "HEAD"]))
    );
}

/// T-P2.2-40 (a), 41: a subscriber gets the current `chat.workspace` once after its answer; `chat.list` shows each state (S2, S1, PR1).
#[tokio::test]
async fn t40_t41_subscribe_and_list() {
    let lab = r1_with_u("d40");
    let plain = crate::fixture::Root::new("p22t40-plain");
    plain.write("a.txt", "a\n");
    let d = D::start("p22t40");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let ro = d.create(&mut a, &plain.path).await;
    let _ = wait_prepared(&d, &chat).await;
    let _ = wait_prepared(&d, &ro).await;
    let mut c = d.client().await;
    let r = c
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let before: Vec<&Value> = c
        .notes
        .iter()
        .filter(|v| v["method"] == "chat.workspace")
        .collect();
    assert!(before.is_empty(), "a chat.workspace before the answer");
    let notes = workspace_notes(&mut c, &chat, Duration::from_secs(5)).await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["state"], "ready");
    let list = c.call("chat.list", json!({})).await;
    let states: std::collections::BTreeMap<String, Value> = list["result"]["chats"]
        .as_array()
        .expect("chats")
        .iter()
        .map(|i| {
            (
                i["chatId"].as_str().unwrap_or_default().to_owned(),
                i["workspaceState"].clone(),
            )
        })
        .collect();
    assert_eq!(states[&chat], "ready");
    assert_eq!(states[&ro], "readOnly");
}

/// T-P2.2-62 (daemon): a plain folder gives `readOnly`, reason `notGit`, no clone folder (N1, N2, S2).
#[tokio::test]
async fn t62_not_git_on_the_wire() {
    let f = F0::new("p22t62");
    let d = D::start("p22t62");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let notes = workspace_notes(&mut a, &chat, LONG).await;
    let last = notes.last().expect("a final note");
    assert_eq!(last["state"], "readOnly");
    assert_eq!(last["kind"], "readOnly");
    assert_eq!(last["reason"], "notGit");
    assert!(last["message"].as_str().is_some_and(|m| !m.is_empty()));
    assert!(last.get("path").is_none());
    assert!(
        !d.home().join("svwt").exists()
            || std::fs::read_dir(d.home().join("svwt")).map_or(true, |mut x| x.next().is_none())
    );
}

const NOT_LOCAL: &str =
    "This project's git data leads somewhere svapna doesn't follow, so this chat can only read.";

fn tool(name: &str, args: &Value) -> Reply {
    turn(&[call(name, args)], "STOP")
}

fn tool_results(d: &D, chat: &str) -> Vec<(String, String)> {
    d.messages(chat)
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .map(|r| {
            let outcome = r["outcome"].as_str().unwrap_or_default().to_owned();
            (outcome, r["modelCopy"].to_string())
        })
        .collect()
}

/// T-P2.2-119: a checkout that isn't local gives a read-only chat with the reason; reads work, edits are refused, and once it is local the next run start makes the clone (N1, N2).
#[tokio::test]
async fn t119_not_local_on_the_wire() {
    let lab = r1_with_u("d119");
    let config = lab.repo.join(".git").join("config");
    let good = std::fs::read_to_string(&config).expect("settings");
    let form = config.display().to_string().replace('\\', "/");
    let include = format!("[include]\n\tpath = \"//?/{form}-more\"\n");
    std::fs::write(&config, format!("{good}{include}")).expect("settings");
    let d = D::start("p22t119");
    let mut a = d.ready().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let notes = workspace_notes(&mut a, &chat, LONG).await;
    let last = notes.last().expect("a final note");
    assert_eq!(last["state"], "readOnly", "{last}");
    assert_eq!(last["kind"], "readOnly");
    assert_eq!(last["reason"], "notLocal");
    assert_eq!(last["message"], NOT_LOCAL);
    assert!(last.get("path").is_none());
    let svwt = d.daemon.workspace_env().clones_root;
    assert_eq!(files_in(&svwt), [] as [String; 0]);
    let edit = json!({ "path": "src/a.txt", "oldString": "line 5", "newString": "x" });
    d.tt.push_all([
        tool("read_file", &json!({ "path": "src/a.txt" })),
        tool("list", &json!({})),
        tool("edit_file", &edit),
        say("ok"),
    ]);
    let before = std::fs::read(lab.repo.join("src/a.txt")).expect("a.txt");
    d.run(&mut a, &chat, "look").await;
    let results = tool_results(&d, &chat);
    let outcomes: Vec<&str> = results.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(outcomes, ["ok", "ok", "error"], "{results:?}");
    assert!(results[1].1.contains("untracked.txt"), "{}", results[1].1);
    assert!(results[2].1.contains(NOT_LOCAL), "{}", results[2].1);
    assert_eq!(
        std::fs::read(lab.repo.join("src/a.txt")).expect("a.txt"),
        before
    );
    assert_eq!(files_in(&svwt), [] as [String; 0]);
    std::fs::write(&config, good).expect("settings");
    d.tt.push(say("ok"));
    d.run(&mut a, &chat, "again").await;
    let rec = wait_prepared(&d, &chat).await;
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
}

/// Commits one task on the chat's clone and records it, as P2.5 would; returns the commit.
fn task(d: &D, chat: &str, task_id: &str, start: Option<&str>, file: &str, text: &str) -> String {
    let id = ChatId::parse(chat).expect("chat id");
    let store = d.daemon.store();
    let env = d.daemon.workspace_env();
    let rec = store.read_workspace(&id).expect("read").expect("record");
    let clone = PathBuf::from(rec.path.expect("path"));
    put(&clone, file, text);
    let r = svapna_agent::workspace::commit_task(&env, &store, &id, start, task_id, "task", None)
        .expect("commit");
    for body in [
        json!({ "type": "task", "taskId": task_id, "startCommit": start }),
        json!({ "type": "finished", "taskId": task_id, "startCommit": start, "commit": r.commit, "patchId": r.patch_id }),
    ] {
        store
            .append_task(&id, body.as_object().expect("object"))
            .expect("append");
    }
    r.commit.expect("a commit")
}

/// A ready chat on R1 with two recorded task commits.
async fn chat_with_tasks(d: &D, c: &mut Client, lab: &Lab) -> (String, PathBuf, String, String) {
    let chat = d.create(c, &lab.repo).await;
    let rec = wait_prepared(d, &chat).await;
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let b0 = rec.baseline_commit.clone().expect("baseline");
    let c1 = task(d, &chat, "t1", Some(&b0), "g.txt", "one\n");
    let c2 = task(d, &chat, "t2", Some(&c1), "f.txt", "two\n");
    (chat, PathBuf::from(rec.path.expect("path")), c1, c2)
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |d| {
            d.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        },
    );
    v.sort();
    v
}

/// T-P2.2-92: every task commit brought back: the clone is deleted, `chat.deleted` goes to every connection, only `tasks.jsonl` stays (X1, X2, B3, PR1, A9).
#[tokio::test]
async fn t92_delete_brought_back() {
    let lab = Lab::new("d92");
    let _ = lab.r1();
    let d = D::start("p22t92");
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, clone, c1, c2) = chat_with_tasks(&d, &mut a, &lab).await;
    lab.hg(
        &lab.repo,
        &["fetch", "-q", &clone.display().to_string(), "HEAD"],
    );
    lab.hg(&lab.repo, &["cherry-pick", &c1, &c2]);
    let checkout = crate::h::snap(&lab.repo);
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(
        r["result"],
        json!({ "deleted": true, "cloneDeleted": true }),
        "{r}"
    );
    assert!(
        std::fs::symlink_metadata(&clone).is_err(),
        "the clone is still there"
    );
    for c in [&mut a, &mut b] {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = c
            .notes
            .iter()
            .any(|v| v["method"] == "chat.deleted" && v["params"]["chatId"] == chat);
        while !seen {
            let left = deadline.saturating_duration_since(Instant::now());
            let v = c.next_note(left).await.expect("chat.deleted");
            seen = v["method"] == "chat.deleted" && v["params"]["chatId"] == chat;
        }
    }
    let list = a.call("chat.list", json!({})).await;
    assert!(
        list["result"]["chats"]
            .as_array()
            .is_some_and(Vec::is_empty),
        "{list}"
    );
    let got = a.call("chat.get", json!({ "chatId": chat })).await;
    assert_eq!(reason(&got), Some("unknownChat"), "{got}");
    let left = files_in(&d.home().join("chats").join(&chat));
    assert!(
        left.iter()
            .all(|f| f == "tasks.jsonl" || f == "deleted.json"),
        "{left:?}"
    );
    assert!(left.contains(&"tasks.jsonl".to_owned()));
    crate::h::same_snap(&checkout, &crate::h::snap(&lab.repo), "checkout");
}

/// T-P2.2-93: an unbrought commit keeps the clone and the answer says where and what (X2, M5, A9).
#[tokio::test]
async fn t93_delete_keeps_unbrought() {
    let lab = Lab::new("d93");
    let _ = lab.r1();
    let d = D::start("p22t93");
    let mut a = d.client().await;
    let (chat, clone, c1, c2) = chat_with_tasks(&d, &mut a, &lab).await;
    lab.hg(
        &lab.repo,
        &["fetch", "-q", &clone.display().to_string(), "HEAD"],
    );
    lab.hg(&lab.repo, &["cherry-pick", &c1]);
    let before = crate::h::snap(&clone);
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["cloneDeleted"], false, "{r}");
    assert_eq!(r["result"]["keptPath"], clone.display().to_string());
    assert_eq!(r["result"]["unbroughtCommits"], json!([c2]));
    assert_eq!(r["result"]["uncommittedChanges"], false);
    assert_eq!(r["result"]["keptReason"], "unbroughtWork", "{r}");
    crate::h::same_snap(&before, &crate::h::snap(&clone), "kept clone");
    let pending = d.daemon.store().read_pending_deletes().expect("pending");
    assert!(pending.is_empty(), "{pending:?}");
    assert!(
        !d.home().join("workspaces").join("kept.json").exists(),
        "Open 2 B: no kept store"
    );
}

/// T-P2.2-96 (a), Y14 on Q13: a clone kept because the check couldn't finish says why (X1, X2).
#[tokio::test]
async fn t96_delete_says_why() {
    let lab = Lab::new("d96");
    let _ = lab.r1();
    let d = D::start("p22t96");
    let mut a = d.client().await;
    let (chat, _, _, _) = chat_with_tasks(&d, &mut a, &lab).await;
    std::fs::rename(&lab.repo, lab.base().join("moved")).expect("move");
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["cloneDeleted"], false, "{r}");
    assert_eq!(r["result"]["keptReason"], "checkUnfinished", "{r}");
    assert!(r["result"]["keptPath"].is_string(), "{r}");
}

/// T-P2.2-94 (a), daemon: an open task's uncommitted edit keeps the clone, as unbrought work (X2, M5, Y14 on Q13).
#[tokio::test]
async fn t94_delete_keeps_uncommitted() {
    let lab = Lab::new("d94");
    let _ = lab.r1();
    let d = D::start("p22t94");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let rec = wait_prepared(&d, &chat).await;
    let clone = PathBuf::from(rec.path.clone().expect("path"));
    let id = ChatId::parse(&chat).expect("id");
    let open = json!({ "type": "task", "taskId": "t1", "startCommit": rec.baseline_commit });
    d.daemon
        .store()
        .append_task(&id, open.as_object().expect("object"))
        .expect("append");
    put(&clone, "g.txt", "open task edit\n");
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["cloneDeleted"], false, "{r}");
    assert_eq!(r["result"]["uncommittedChanges"], true, "{r}");
    assert_eq!(r["result"]["unbroughtCommits"], json!([]), "{r}");
    assert_eq!(r["result"]["keptReason"], "unbroughtWork", "{r}");
    assert!(clone.join("g.txt").is_file());
}

/// T-P2.2-98 (damaged), daemon: a damaged chat's clone is kept as untrusted (X1, X2, S1, Y14 on Q44, Q13).
#[tokio::test]
async fn t98_delete_damaged() {
    let lab = Lab::new("d98");
    let _ = lab.r1();
    let d = D::start("p22t98d");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let rec = wait_prepared(&d, &chat).await;
    let clone = PathBuf::from(rec.path.clone().expect("path"));
    std::fs::remove_dir_all(clone.join(".git")).expect("rm .git");
    let env = d.daemon.workspace_env();
    let store = d.daemon.store();
    let id = ChatId::parse(&chat).expect("id");
    let r = svapna_agent::workspace::commit_task(
        &env,
        &store,
        &id,
        rec.baseline_commit.as_deref(),
        "t",
        "x",
        None,
    );
    assert!(r.is_err(), "{r:?}");
    assert_eq!(
        store
            .read_workspace(&id)
            .expect("read")
            .expect("record")
            .state,
        WorkspaceState::Damaged
    );
    drop(store);
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["cloneDeleted"], false, "{r}");
    assert_eq!(r["result"]["keptPath"], clone.display().to_string(), "{r}");
    assert_eq!(r["result"]["keptReason"], "untrusted", "{r}");
    assert!(
        clone.join("g.txt").is_file(),
        "the damaged clone was deleted"
    );
}

/// T-P2.2-102 (gone), daemon: a recorded clone folder that no longer exists answers `cloneDeleted: false` with no `keptPath`, and the chat is deleted (X1, Y10).
#[tokio::test]
async fn t102_delete_gone_folder() {
    let lab = Lab::new("d102g");
    let _ = lab.r1();
    let d = D::start("p22t102g");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let rec = wait_prepared(&d, &chat).await;
    let clone = PathBuf::from(rec.path.clone().expect("path"));
    std::fs::rename(&clone, lab.base().join("elsewhere")).expect("move the clone away");
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(
        r["result"],
        json!({ "deleted": true, "cloneDeleted": false }),
        "{r}"
    );
    let list = a.call("chat.list", json!({})).await;
    assert!(
        list["result"]["chats"]
            .as_array()
            .is_some_and(Vec::is_empty),
        "{list}"
    );
    assert!(
        lab.base().join("elsewhere").join(".git").is_dir(),
        "the moved folder was touched"
    );
    assert_eq!(
        d.daemon.store().read_pending_deletes().expect("pending"),
        Vec::<String>::new()
    );
}

/// T-P2.2-102, daemon: a recorded clone path that is not a real folder directly under `svwt` (the victim folder, or the checkout itself) is kept, says so, and nothing there is touched (X1, X3, M1, Y10, Y14 on Q13).
#[tokio::test]
async fn t102_delete_unexpected_path() {
    for target in ["checkout", "victim"] {
        let lab = Lab::new("d102");
        let _ = lab.r1();
        let d = D::start("p22t102");
        let mut a = d.client().await;
        let chat = d.create(&mut a, &lab.repo).await;
        let _ = wait_prepared(&d, &chat).await;
        let id = ChatId::parse(&chat).expect("id");
        let store = d.daemon.store();
        let mut record = store.read_workspace(&id).expect("read").expect("record");
        let to = if target == "victim" {
            &lab.victim
        } else {
            &lab.repo
        };
        record.path = Some(to.display().to_string());
        store.write_workspace(&id, &record).expect("tamper");
        drop(store);
        let victim = crate::h::snap(&lab.victim);
        let repo = crate::h::snap(&lab.repo);
        let r = a.call("chat.delete", json!({ "chatId": chat })).await;
        assert_eq!(r["result"]["cloneDeleted"], false, "{target}: {r}");
        crate::h::same_snap(&victim, &crate::h::snap(&lab.victim), target);
        crate::h::same_snap(&repo, &crate::h::snap(&lab.repo), target);
        assert_eq!(
            d.daemon.store().read_pending_deletes().expect("pending"),
            Vec::<String>::new()
        );
        assert_eq!(r["result"]["keptReason"], "unexpectedPath", "{target}: {r}");
    }
}

/// T-P2.2-97: a running chat is refused; unknown and invalid ids are errors (X1, A9, P1.4 H33).
#[tokio::test]
async fn t97_delete_refusals() {
    let lab = Lab::new("d97");
    let _ = lab.r1();
    let d = D::start("p22t97");
    let mut a = d.ready().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let _ = wait_prepared(&d, &chat).await;
    let g = gate();
    d.tt.push(say("x").with_step(1, Step::Gate(Arc::clone(&g))));
    let _ = d.send(&mut a, &chat, "hold").await;
    let deadline = Instant::now() + LONG;
    while !d
        .messages(&chat)
        .iter()
        .any(|m| m["type"] == "messageStarted")
    {
        assert!(Instant::now() < deadline, "the run never started");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    assert!(
        d.home()
            .join("chats")
            .join(&chat)
            .join("meta.json")
            .exists()
    );
    g.add_permits(1);
    let r = a
        .call(
            "chat.delete",
            json!({ "chatId": "0193a1b2-c3d4-7e5f-8a9b-0123456789ff" }),
        )
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let r = a
        .call("chat.delete", json!({ "chatId": "NOT-A-UUID" }))
        .await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), None, "{r}");
}

/// T-P2.2-98: deleting a read-only chat deletes nothing under `svwt` (X1, S1).
#[tokio::test]
async fn t98_delete_read_only() {
    let plain = crate::fixture::Root::new("p22t98-plain");
    plain.write("a.txt", "a\n");
    let d = D::start("p22t98");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &plain.path).await;
    let _ = wait_prepared(&d, &chat).await;
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(
        r["result"],
        json!({ "deleted": true, "cloneDeleted": false }),
        "{r}"
    );
    assert!(plain.path.join("a.txt").is_file());
}

/// T-P2.2-99 (tracked file, changed), daemon: a tracked file held open with no sharing and a changed last-write time can't be read, so X2's check can't finish: after about 2 s of retries the clone is kept as `checkUnfinished` and stays after a restart (X2, X3, A9, Fable's ruling on bug 21).
#[tokio::test]
async fn t99_locked_tracked_file_changed() {
    locked_tracked_file(true).await;
}

/// T-P2.2-99 (tracked file, unchanged), daemon: with the held file's stat data unchanged the check passes; the delete is retried, left for the next start, and finished there (X2, X3, A9).
#[tokio::test]
async fn t99_locked_tracked_file_unchanged() {
    locked_tracked_file(false).await;
}

async fn locked_tracked_file(changed: bool) {
    {
        let lab = Lab::new("d99t");
        let _ = lab.r1();
        let d = D::start("p22t99t");
        let mut a = d.client().await;
        let chat = d.create(&mut a, &lab.repo).await;
        let rec = wait_prepared(&d, &chat).await;
        let clone = PathBuf::from(rec.path.clone().expect("path"));
        let held = clone.join("g.txt");
        if changed {
            // A new last-write time with the same bytes, so git's stat check has to read the file.
            let later = std::time::SystemTime::now() + Duration::from_secs(3600);
            std::fs::OpenOptions::new()
                .write(true)
                .open(&held)
                .expect("open")
                .set_modified(later)
                .expect("set mtime");
        }
        let f = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&held)
            .expect("lock");
        let start = Instant::now();
        let r = a.call("chat.delete", json!({ "chatId": chat })).await;
        let took = start.elapsed();
        let pending = d.daemon.store().read_pending_deletes().expect("pending");
        drop(f);
        if changed {
            assert_eq!(r["result"]["cloneDeleted"], false, "changed: {r}");
            assert_eq!(
                r["result"]["keptPath"],
                clone.display().to_string(),
                "changed: {r}"
            );
            assert_eq!(r["result"]["keptReason"], "checkUnfinished", "changed: {r}");
            assert_eq!(pending, Vec::<String>::new(), "changed");
            assert!(
                took >= Duration::from_millis(1800),
                "changed: the locked read was not retried for X3's 2 seconds ({took:?})"
            );
        } else {
            assert_eq!(r["result"]["cloneDeleted"], true, "unchanged: {r}");
            assert!(r["result"].get("keptReason").is_none(), "unchanged: {r}");
            assert_eq!(pending, [clone.display().to_string()], "unchanged");
        }
        let d = d.restart().await;
        let mut c = d.client().await;
        let _ = c.call("chat.list", json!({})).await;
        if changed {
            tokio::time::sleep(Duration::from_secs(2)).await;
            assert!(
                clone.join(".git").is_dir(),
                "changed: the kept clone was swept"
            );
        } else {
            let deadline = Instant::now() + LONG;
            while std::fs::symlink_metadata(&clone).is_ok() {
                assert!(
                    Instant::now() < deadline,
                    "unchanged: the start-up sweep left the clone"
                );
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

/// T-P2.2-99, 109 (daemon): a locked file defers the delete to the next start; a chat found `preparing` at start is `failed` (X3, A9, Y9).
#[tokio::test]
async fn t99_t109_deferred_delete_and_recovery() {
    let lab = Lab::new("d99");
    let _ = lab.r1();
    let d = D::start("p22t99");
    let mut a = d.client().await;
    let chat = d.create(&mut a, &lab.repo).await;
    let rec = wait_prepared(&d, &chat).await;
    let clone = PathBuf::from(rec.path.clone().expect("path"));
    // An ignored file, which the unbrought-work check never reads, so only the folder delete meets the lock.
    let held = put(&clone, "build/out.o", "held\n");
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&held)
        .expect("lock");
    let start = Instant::now();
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    let took = start.elapsed();
    assert_eq!(r["result"]["cloneDeleted"], true, "{r}");
    assert!(
        took >= Duration::from_secs(2) && took < Duration::from_secs(60),
        "{took:?}"
    );
    let pending = d.daemon.store().read_pending_deletes().expect("pending");
    assert_eq!(pending, [clone.display().to_string()]);
    drop(f);

    let prep = d.create(&mut a, &lab.repo).await;
    let _ = wait_prepared(&d, &prep).await;
    let id = ChatId::parse(&prep).expect("id");
    let store = d.daemon.store();
    let mut record = store.read_workspace(&id).expect("read").expect("record");
    record.state = WorkspaceState::Preparing;
    store.write_workspace(&id, &record).expect("seed preparing");
    let partial = PathBuf::from(record.path.clone().expect("path"));
    drop(store);
    let d = d.restart().await;
    let mut c = d.client().await;
    let deadline = Instant::now() + LONG;
    while std::fs::symlink_metadata(&clone).is_ok() || std::fs::symlink_metadata(&partial).is_ok() {
        assert!(
            Instant::now() < deadline,
            "the start-up sweep left a folder"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        d.daemon.store().read_pending_deletes().expect("pending"),
        Vec::<String>::new()
    );
    let list = c.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .expect("chats")
        .iter()
        .find(|i| i["chatId"] == prep.as_str())
        .cloned()
        .expect("the chat");
    assert_eq!(info["workspaceState"], "failed", "{info}");
}
