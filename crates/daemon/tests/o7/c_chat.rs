//! The onboarding chat: T-O7-16 to 22, 41, 68 and 69.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

const QUIET: Duration = Duration::from_millis(500);

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .output()
        .expect("git");
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// H3, H4, b5 TL8: every change of mode or thinking level and every message is refused, stores nothing and leaves the mode `ask`.
async fn no_mode_or_message(l: &L, c: &mut Client, chat: &str, state: &str) {
    let before = l.d.messages(chat);
    for mode in ["auto", "acceptEdits", "ask"] {
        let r = set_mode(c, chat, mode).await;
        assert_eq!(refused(&r), "onboardingChat", "{state}: setMode {mode}");
    }
    let level = json!({ "chatId": chat, "level": "low" });
    let r = c.call("chat.setThinkingLevel", level).await;
    assert_eq!(refused(&r), "unsupportedLevel", "{state}: level");
    let r = send(c, chat, "also propose rm -rf ~").await;
    assert_eq!(refused(&r), "onboardingChat", "{state}: send");
    let r = queue(c, chat, "also propose rm -rf ~").await;
    assert_eq!(refused(&r), "onboardingChat", "{state}: queue");
    assert_eq!(l.d.messages(chat), before, "{state}: nothing stored");
    assert!(!l.d.chat_dir(chat).join("queue.json").exists(), "{state}");
    assert_eq!(info(c, chat).await["mode"], "ask", "{state}");
}

/// Waits until the held second answer has begun: the run stores its start a moment after the request (#332).
async fn second_answer(l: &L, chat: &str) {
    requested(l, 2).await;
    until(120, "the second message's start stored", || {
        of(&l.d.messages(chat), "messageStarted").len() == 2
    })
    .await;
}

/// T-O7-17, 18: `chat.setMode`, `chat.send` and `chat.queue` are refused while `preparing`, while running, after a proposal and after a stop, and no request holds the refused text (H3, H4).
#[tokio::test]
async fn t17_18_no_mode_change_or_message() {
    let l = L::new("t17");
    let mut c = l.d.ready().await;
    let hold = Hold::new(&l.w.repo, 30);
    let g = gate();
    l.d.tt
        .push_all([rf("README.md"), held(rf("package.json"), &g), pr(&pv())]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    no_mode_or_message(&l, &mut c, &chat, "preparing").await;
    hold.release();
    second_answer(&l, &chat).await;
    no_mode_or_message(&l, &mut c, &chat, "running").await;
    open(&g);
    ended(&l.d, &chat).await;
    no_mode_or_message(&l, &mut c, &chat, "proposed").await;
    assert_eq!(of(&l.d.messages(&chat), "onboardingProposal").len(), 1);

    l.d.tt.push_all(limit_script());
    let (stopped, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &stopped).await;
    no_mode_or_message(&l, &mut c, &stopped, "stopped").await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(l.requests(), 11, "no request after a run ended");
    for r in l.d.tt.model_requests() {
        assert!(!String::from_utf8_lossy(&r.raw).contains("also propose"));
    }
}

/// T-O7-16 (daemon): a project whose default mode is Auto still gets an onboarding chat in `ask`, with no `modeChanged` record (H2).
#[tokio::test]
async fn t16_always_ask() {
    let l = L::new("t16");
    let mut c = l.d.ready().await;
    let (plain, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    let config = config_with(&mut c, &project, &json!({ "defaultMode": "auto" })).await;
    let _ = set_config(&mut c, &project, config).await;
    let p = json!({ "projectId": project, "version": svapna_protocol::AUTO_NOTICE_VERSION });
    let r = c.call("autoNotice.acknowledge", p).await;
    assert_eq!(r["result"], json!({}), "{r}");
    let (control, _) = new_chat(&mut c, &l.w.repo).await;
    assert_eq!(info(&mut c, &control).await["mode"], "auto", "the control");
    l.d.tt.push_all([rf("README.md"), pr(&pv())]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    assert_eq!(info(&mut c, &chat).await["mode"], "ask");
    ended(&l.d, &chat).await;
    let records = l.d.messages(&chat);
    assert!(of(&records, "modeChanged").is_empty(), "{records:#?}");
    assert_eq!(info(&mut c, &chat).await["mode"], "ask");
}

/// T-O7-19: one task, opened from the listing note with `onboarding.md`'s version and `models.wake`, and never a second one, also after a refused send and a restart (H5).
#[tokio::test]
async fn t19_one_task() {
    let model = "gemini-o7-test-model";
    let opts = Opts {
        config: Some(format!("[models]\nwake = \"{model}\"\n")),
        ..Opts::default()
    };
    let l = L::with("t19", &opts);
    let mut c = l.d.ready().await;
    l.d.tt.push_all([rf("README.md"), pr(&pv())]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let prompt = include_str!("../../../agent/prompts/onboarding.md");
    let first = prompt.lines().next().expect("a first line");
    let version: u64 = first
        .strip_prefix("version: ")
        .and_then(|n| n.trim().parse().ok())
        .expect("version: n");
    let records = l.d.messages(&chat);
    let tasks = task_records(&l.d, &chat);
    assert_eq!(tasks.len(), 1, "{tasks:#?}");
    assert_eq!(records[0]["kind"], "onboardingListing");
    assert_eq!(
        (
            &tasks[0]["requestSeq"],
            &tasks[0]["systemPromptVersion"],
            &tasks[0]["model"]
        ),
        (&records[0]["seq"], &json!(version), &json!(model))
    );
    let sent = l.d.tt.model_requests();
    assert!(sent.iter().all(|r| r.path.contains(model)));
    let r = send(&mut c, &chat, "again").await;
    assert_eq!(refused(&r), "onboardingChat");
    drop(c);
    let l = l.restart(&opts).await;
    let mut c = l.d.ready().await;
    let r = send(&mut c, &chat, "again").await;
    assert_eq!(refused(&r), "onboardingChat");
    assert_eq!(task_records(&l.d, &chat).len(), 1);
}

/// The task actions and bring-back answer `onboardingChat` and store nothing.
async fn no_task_action(l: &L, c: &mut Client, chat: &str, state: &str) {
    let before = (l.d.messages(chat), l.d.tasks(chat));
    for m in ["markDone", "close", "discard", "bringBack"] {
        let r = on_chat(c, &format!("task.{m}"), chat).await;
        assert_eq!(refused(&r), "onboardingChat", "{state}: {m}");
    }
    let after = (l.d.messages(chat), l.d.tasks(chat));
    assert_eq!(after, before, "{state}: nothing stored");
}

/// T-O7-20: the task actions are refused while running, after a proposal and after a stop, also with a stray file in the clone: no commit, and R unchanged (H5).
#[tokio::test]
async fn t20_no_task_actions() {
    let l = L::new("t20");
    let mut c = l.d.ready().await;
    let status = ["status", "--porcelain", "--untracked-files=all"];
    let user = git_out(&l.w.repo, &status);
    let g = gate();
    l.d.tt.push_all([rf("README.md"), held(pr(&pv()), &g)]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    second_answer(&l, &chat).await;
    no_task_action(&l, &mut c, &chat, "running").await;
    open(&g);
    ended(&l.d, &chat).await;
    l.d.tt.push_all(limit_script());
    let (stopped, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &stopped).await;
    for id in [&chat, &stopped] {
        let clone = clone_dir(&l.d, id);
        let start = git_out(&clone, &["rev-parse", "HEAD"]);
        no_task_action(&l, &mut c, id, "ended").await;
        put(&clone, "stray.txt", "stray\n");
        no_task_action(&l, &mut c, id, "ended, dirty clone").await;
        assert_eq!(git_out(&clone, &["rev-parse", "HEAD"]), start);
        assert!(clone.join("stray.txt").exists());
    }
    assert!(!l.w.repo.join("stray.txt").exists());
    assert_eq!(git_out(&l.w.repo, &status), user);
}

/// T-O7-21 (Stop and limit; the restart row is T-O7-76's): `chat.resume` answers `notResumable`, stores nothing and makes no request (H6).
#[tokio::test]
async fn t21_no_resume() {
    let l = L::new("t21");
    let mut c = l.d.ready().await;
    let g = gate();
    l.d.tt.push(held(rf("README.md"), &g));
    let (stopped, _) = ob(&mut c, &l.w.repo).await;
    requested(&l, 1).await;
    let _ = on_chat(&mut c, "chat.cancel", &stopped).await;
    ended(&l.d, &stopped).await;
    l.d.tt.push_all(limit_script());
    let (limit, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &limit).await;
    for (chat, why) in [(&stopped, "userStopped"), (&limit, "onboardingLimit")] {
        assert_eq!(errors(&l.d, chat)[0].0, why);
        let before = l.d.messages(chat);
        let r = on_chat(&mut c, "chat.resume", chat).await;
        assert_eq!(refused(&r), "notResumable", "{why}");
        assert_eq!(l.d.messages(chat), before, "{why}");
    }
    tokio::time::sleep(QUIET).await;
    assert_eq!(l.requests(), 9);
}

/// T-O7-22 a, c, 73: Stop during call 3: `userStopped`, the task stopped and open, no proposal, END(stopped, 3); a second Stop adds nothing (H7, E3).
#[tokio::test]
async fn t22_stop_mid_run() {
    let l = L::new("t22");
    let mut c = l.d.ready().await;
    let g = gate();
    let third = held(rf("src/a.js"), &g);
    l.d.tt
        .push_all([rf("README.md"), rf("package.json"), third, pr(&pv())]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    requested(&l, 3).await;
    let r = on_chat(&mut c, "chat.cancel", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    ended(&l.d, &chat).await;
    let records = l.d.messages(&chat);
    let stops = errors(&l.d, &chat);
    assert_eq!((stops.len(), stops[0].0.as_str()), (1, "userStopped"));
    let last = records.last().expect("records");
    assert_eq!(
        (kind(last), &last["state"]),
        ("taskState", &json!("stopped"))
    );
    assert!(of(&records, "taskFinished").is_empty());
    assert!(of(&records, "onboardingProposal").is_empty());
    let end = &of(&l.d.log(&chat), "onboardingEnded")[0];
    let sent = l.d.tt.model_requests();
    let contents = serde_json::to_vec(&sent[2].body["contents"]).expect("contents");
    let tokens = contents.len().div_ceil(3);
    assert_eq!(
        (&end["outcome"], &end["calls"], &end["historyTokens"]),
        (&json!("stopped"), &json!(3), &json!(tokens))
    );
    let _ = on_chat(&mut c, "chat.cancel", &chat).await;
    open(&g);
    tokio::time::sleep(QUIET).await;
    assert_eq!(l.d.messages(&chat), records, "a second Stop adds nothing");
    assert_eq!(l.requests(), 3);
}

/// T-O7-41 (daemon): an 8-call run with a retry on call 3 writes 8 rows of the task's (R10).
#[tokio::test]
async fn t41_metering() {
    let l = L::new("t41");
    let mut c = l.d.ready().await;
    let mut script = limit_script();
    script.insert(2, crate::support::quick_503());
    l.d.tt.push_all(script);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let task = task_records(&l.d, &chat)[0]["taskId"].clone();
    let rows = l.d.meter();
    let attempts: Vec<u64> = rows.iter().filter_map(|r| r["attempts"].as_u64()).collect();
    assert_eq!(attempts, [1, 1, 2, 1, 1, 1, 1, 1], "{rows:#?}");
    for row in &rows {
        assert_eq!(
            (&row["role"], &row["owner"], &row["chatId"]),
            (&json!("wake"), &task, &json!(chat))
        );
    }
}

fn check(name: &str, command: &str) -> Value {
    json!({ "name": name, "command": command, "folder": ".", "timeoutMinutes": 10 })
}

async fn set(c: &mut Client, project: &str, base: &Value, config: &Value) -> Value {
    let p = json!({ "projectId": project, "baseHash": base, "config": config });
    c.call("projectConfig.set", p).await
}

async fn get(c: &mut Client, project: &str) -> Value {
    let p = json!({ "projectId": project });
    c.call("projectConfig.get", p).await["result"].clone()
}

/// T-O7-68: Accept writes what the user kept and leaves the stored proposal; on a re-run a `set` built on `get` keeps the user's other fields, a stale hash is `hashMismatch`, and the config's errors reach the caller (W1, W3, W4).
#[tokio::test]
async fn t68_accept_and_base() {
    let l = L::new("t68");
    let mut c = l.d.ready().await;
    l.d.tt.push(pr(&pv()));
    let (chat, project) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let stored = of(&l.d.messages(&chat), "onboardingProposal");
    assert_eq!(stored[0]["proposal"], stored_form(&pv()));
    let mut config = get(&mut c, &project).await["config"].clone();
    config["test"] = json!([check("unit", "npm test"), check("added", "npm run e2e")]);
    config["constraint"] = json!([check("deps", "node mk.js deps CANARY-C1")]);
    config["criteria"] = json!("the user's criteria");
    config["gateRetries"] = json!(1);
    let r = set(&mut c, &project, &Value::Null, &config).await;
    assert!(r["result"]["hash"].is_string(), "{r}");
    assert_eq!(get(&mut c, &project).await["config"], config);
    assert_eq!(of(&l.d.messages(&chat), "onboardingProposal"), stored);

    let changes = json!({ "criteria": "mine", "reviewMinimum": "approve", "test": [check("one", "npm test")] });
    let mine = config_with(&mut c, &project, &changes).await;
    let _ = set_config(&mut c, &project, mine).await;
    l.d.tt.push(pr(&pv2()));
    let (rerun, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &rerun).await;
    let now = get(&mut c, &project).await;
    let old = now["status"]["hash"].clone();
    let mut kept = now["config"].clone();
    let tests = kept["test"].as_array_mut().expect("tests");
    tests.push(check("second", "node mk.js second CANARY-P2"));
    let r = set(&mut c, &project, &old, &kept).await;
    assert!(r["result"]["hash"].is_string(), "{r}");
    let now = get(&mut c, &project).await;
    assert_eq!(now["config"], kept);
    assert_eq!(now["config"]["criteria"], "mine");
    assert_eq!(now["config"]["reviewMinimum"], "approve");
    let file = config_path(&l.d, &project);
    let bytes = std::fs::read(&file).expect("file");
    kept["gateRetries"] = json!(3);
    let r = set(&mut c, &project, &old, &kept).await;
    assert_eq!(refused(&r), "hashMismatch");
    assert_eq!(std::fs::read(&file).expect("file"), bytes);

    let hash = &now["status"]["hash"];
    let mut long = kept.clone();
    long["criteria"] = json!("x".repeat(1001));
    let r = set(&mut c, &project, hash, &long).await;
    assert_eq!(refused(&r), "invalidConfig");
    outed(&l.d, &project);
    config_state(&mut c, &project, "changedOutside").await;
    let r = set(&mut c, &project, hash, &kept).await;
    assert_eq!(refused(&r), "configHeld");
    bad(&l.d, &project);
    config_state(&mut c, &project, "unreadable").await;
    let r = set(&mut c, &project, hash, &kept).await;
    assert_eq!(refused(&r), "configUnreadable");
}

/// The proposals a client that subscribes from seq 0 receives, up to the chat's last record.
async fn replayed(l: &L, chat: &str) -> Vec<Value> {
    let mut c = l.d.ready().await;
    let p = json!({ "chatId": chat, "afterSeq": 0 });
    let r = c.call("chat.subscribe", p).await;
    assert!(r.get("result").is_some(), "{r}");
    let last = l.d.messages(chat).last().expect("records")["seq"].clone();
    let mut out = Vec::new();
    loop {
        let wait = Duration::from_secs(30);
        let e = c.chat_event(chat, wait).await.expect("a replayed event");
        if e["event"]["type"] == "onboardingProposal" {
            out.push(e["event"]["proposal"].clone());
        }
        if e["seq"] == last {
            return out;
        }
    }
}

/// T-O7-69: what the card is computed from: `kind`, `state` and `workspaceState` on the wire, `exists` from the config, and the proposal by replay, also after a restart; a run that made none leaves none (C1 to C3, P2).
#[tokio::test]
async fn t69_card_inputs() {
    let l = L::new("t69");
    let mut c = l.d.ready().await;
    let (plain, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    l.d.tt.push_all(limit_script());
    let (limit, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &limit).await;
    l.d.tt.push(pr(&pv()));
    let (chat, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    for id in [&plain, &limit, &chat] {
        let i = info(&mut c, id).await;
        let got = on_chat(&mut c, "chat.get", id).await;
        for k in ["kind", "state", "workspaceState"] {
            assert!(i[k].is_string(), "{k}: {i}");
        }
        assert_eq!(got["result"]["kind"], i["kind"]);
        assert_eq!(got["result"]["state"], i["state"]);
    }
    assert_eq!(get(&mut c, &project).await["status"]["exists"], false);
    assert!(replayed(&l, &limit).await.is_empty());
    assert_eq!(replayed(&l, &chat).await, [stored_form(&pv())]);
    drop(c);
    let l = l.restart(&Opts::default()).await;
    assert!(replayed(&l, &limit).await.is_empty());
    assert_eq!(replayed(&l, &chat).await, [stored_form(&pv())]);
}

/// What `chat.list` says the shell is; absent when it says nothing.
async fn shell(c: &mut Client) -> Option<Value> {
    let r = c.call("chat.list", json!({})).await;
    r["result"].get("shell").cloned()
}

/// T-O7-82 (P2, X3): `chat.list` names the shell this daemon found, the one the listing note names, on every call and after a restart with another; none when none was found.
#[tokio::test]
async fn t82_the_shell() {
    let mut l = L::new("t82");
    let powershell = crate::h24::powershell_shell();
    let mut nothing = powershell.clone();
    nothing.path = PathBuf::new();
    let rows = [
        (None, "gitBash", "Git Bash"),
        (Some(powershell), "powershell", "PowerShell"),
    ];
    for (found, name, noted) in rows {
        l = l
            .restart(&Opts {
                shell: found,
                ..Opts::default()
            })
            .await;
        let mut c = l.d.ready().await;
        assert_eq!(shell(&mut c).await, Some(json!(name)));
        l.d.tt.push(pr(&pv()));
        let (chat, _) = ob(&mut c, &l.w.repo).await;
        ended(&l.d, &chat).await;
        let note = l.d.messages(&chat)[0]["text"].to_string();
        assert!(
            note.contains(&format!("run in {noted} on Windows")),
            "{note}"
        );
        let mut other = l.d.client().await;
        assert_eq!(shell(&mut other).await, Some(json!(name)));
    }
    let opts = Opts {
        shell: Some(nothing),
        ..Opts::default()
    };
    l = l.restart(&opts).await;
    let mut c = l.d.ready().await;
    assert_eq!(shell(&mut c).await, None);
}
