//! Answer-only tasks (AO1 to AO3, AO7), from p2.5-answer-only-tests.md: T-AO-01 to 14, 17 to 22.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use crate::b_finish::mid_merge;
use crate::c_close::{bulk, stopped_task};
use crate::h::*;

const ANSWER: &str = "A crate is a unit of compilation.";
const AS_AGENT: &str = "git -c user.name=t -c user.email=t@example.invalid";

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

fn closes_of(d: &D, chat: &str, task: &str) -> Vec<Value> {
    recs(d, chat, "taskFinished")
        .into_iter()
        .filter(|r| r["taskId"] == task)
        .collect()
}

/// SILENT(t); answers the `finished` record.
fn silent_with(d: &D, chat: &str, clone: Option<&Path>, task: &str, flags: &Value) -> Value {
    let found = closes_of(d, chat, task);
    assert_eq!(found.len(), 1, "one close: {:#?}", d.messages(chat));
    let ended = &found[0];
    let seq = ended["seq"].as_u64().expect("seq");
    let parts = [
        &ended["by"],
        &ended["closedAs"],
        &ended["filesChanged"],
        &ended["checks"],
        &ended["flags"],
    ];
    assert_eq!(
        json!(parts),
        json!(["harness", "done", 0, "noneRan", flags])
    );
    assert!(
        ended["commit"].is_null() && ended["gate"].is_null(),
        "{ended}"
    );
    let before = d.messages(chat);
    let late_stop = |r: &Value| r["type"] == "cancelRequested" && *flags != json!([]);
    let before = before
        .iter()
        .filter(|r| r["seq"].as_u64() < Some(seq) && r["type"] != "reviewCard")
        .rfind(|r| !late_stop(r))
        .expect("the answer");
    assert_eq!(before["type"], "messageEnded", "right after the answer");
    let after: Vec<Value> = d
        .messages(chat)
        .into_iter()
        .filter(|r| r["seq"].as_u64() > Some(seq))
        .take_while(|r| r["type"] != "userMessage")
        .collect();
    assert_eq!(after.len(), 1, "only the state: {after:#?}");
    assert_eq!(after[0]["type"], "taskState");
    assert_eq!(after[0]["state"], "finished");
    assert_eq!(after[0]["taskId"], task);
    let records: Vec<Value> = trecs(d, chat, "finished")
        .into_iter()
        .filter(|r| r["taskId"] == task)
        .collect();
    assert_eq!(records.len(), 1, "{records:#?}");
    let rec = records[0].clone();
    assert_eq!(rec["by"], "harness");
    assert_eq!(rec["closedAs"], "done");
    assert_eq!(rec["files"], json!([]));
    assert_eq!(rec["flags"], *flags);
    for key in ["summary", "commit", "patchId"] {
        assert!(rec.get(key).is_none_or(Value::is_null), "{key}: {rec}");
    }
    assert_eq!((&rec["seq"], &rec["lastSeq"]), (&json!(seq), &json!(seq)));
    if let Some(clone) = clone {
        let start = start_of(d, chat, task).expect("a start commit");
        assert_eq!(rec["startCommit"], start);
        assert_eq!(json!(tip(clone)), start, "no commit");
        assert_eq!(gout(clone, &["status", "--porcelain"]), "", "the work tree");
    }
    rec
}

fn silent(d: &D, chat: &str, clone: Option<&Path>, task: &str) -> Value {
    silent_with(d, chat, clone, task, &json!([]))
}

/// WAITS(t), but for the next message, which each case sends itself.
async fn waits(d: &D, c: &mut Client, chat: &str, task: &str, what: &str) {
    let closes = closes_of(d, chat, task);
    assert_eq!(closes, Vec::<Value>::new(), "{what}");
    assert_eq!(recs(d, chat, "error"), Vec::<Value>::new(), "{what}");
    let states = recs(d, chat, "taskState");
    assert_eq!(
        states.last().expect("a state")["state"],
        "waiting",
        "{what}"
    );
    assert_eq!(info(c, chat).await["openTask"], true, "{what}");
}

fn reminders(d: &D, chat: &str) -> usize {
    let notes = recs(d, chat, "harnessNote");
    notes.iter().filter(|n| n["kind"] == "reminder").count()
}

/// Passes the chat's events by, allowing each prompt, until the model has been asked `n` times.
async fn until_asked(d: &D, c: &mut Client, chat: &str, n: usize) {
    while d.tt.model_requests().len() < n {
        if let Some(n) = c.chat_event(chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(c, chat, &n["event"], "allowOnce").await;
        }
    }
}

/// The agent's commit and its revert; the old time makes R1's reminder certain, since git sees no change in a file written again within the same second.
fn commit_and_revert() -> [Value; 2] {
    let old = "touch -d 2001-01-01 src/a.txt";
    [
        sh(&format!("echo x >> src/a.txt; {AS_AGENT} commit -qam one")),
        sh(&format!("{AS_AGENT} revert --no-edit HEAD && {old}")),
    ]
}

async fn queue(c: &mut Client, chat: &str, words: &str) -> Value {
    let spans = json!([{ "text": words, "origin": "typed" }]);
    let r = c
        .call("chat.queue", json!({ "chatId": chat, "spans": spans }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    r["result"]["delivered"].clone()
}

/// T-AO-01, 21: a plain answer closes the task without a word; no task action finds a task; the next message opens a new one on the same start commit.
#[tokio::test]
async fn ao01_a_plain_answer() {
    let w = world("ao01");
    let d = start(&w, "p25-ao01", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say(ANSWER));
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    assert_eq!(
        types(&ev)[types(&ev).len() - 2..],
        ["taskFinished", "taskState"]
    );
    silent(&d, &chat, Some(&clone), &t);
    d.wait_idle(&chat).await;
    assert_eq!(info(&mut c, &chat).await["openTask"], false);
    assert_eq!(d.meta(&chat)["state"], "idle");
    assert_eq!(d.tt.model_requests().len(), 1);
    let before = (d.messages(&chat), d.tasks(&chat));
    for method in ["markDone", "close", "discard"] {
        let r = act(&mut c, method, &chat).await;
        assert_eq!(reason(&r), Some("noOpenTask"), "{method}: {r}");
    }
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), Some("notResumable"), "{r}");
    assert_eq!((d.messages(&chat), d.tasks(&chat)), before);
    d.tt.push(say("And more."));
    let next = task_of(&go(&d, &mut c, &chat).await);
    assert_ne!(next, t);
    assert_eq!(start_of(&d, &chat, &next), start_of(&d, &chat, &t));
    silent(&d, &chat, Some(&clone), &next);
    assert_eq!(trecs(&d, &chat, "continued"), Vec::<Value>::new());
}

/// T-AO-02: reads before the answer, one of them failing, change nothing.
#[tokio::test]
async fn ao02_after_reading() {
    let w = world("ao02");
    let d = start(&w, "p25-ao02", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        turn(&[text("I'll look."), rd("src/a.txt")], "STOP"),
        calls(&[call("list", &json!({ "path": "src" })), rd("missing.txt")]),
        say(ANSWER),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    silent(&d, &chat, Some(&clone), &t);
    assert_eq!(d.tt.model_requests().len(), 3);
}

/// T-AO-03, 04: an answer that was cut off, or that says nothing the user can see, closes nothing.
#[tokio::test]
async fn ao03_ao04_no_whole_answer() {
    let w = world("ao03");
    let d = start(&w, "p25-ao03", &Opts::default());
    let mut c = d.client().await;
    let thought = json!({ "text": "Thinking.", "thought": true });
    let rows = [
        ("length", turn(&[text("A crate is")], "MAX_TOKENS")),
        ("safety", turn(&[text("A crate is")], "SAFETY")),
        ("another reason", turn(&[text("A crate is")], "OTHER")),
        (
            "no finish",
            Reply::sse(&[chunk(&[text("A crate is")], None)]),
        ),
        ("nothing", turn(&[], "STOP")),
        ("a thought", turn(&[thought], "STOP")),
        ("an empty part", turn(&[text("")], "STOP")),
        ("only blanks", turn(&[text(" \n\n\t ")], "STOP")),
    ];
    for (what, reply) in rows {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(reply);
        let t = task_of(&go(&d, &mut c, &chat).await);
        d.wait_idle(&chat).await;
        assert_eq!(closes_of(&d, &chat, &t), Vec::<Value>::new(), "{what}");
        assert_eq!(info(&mut c, &chat).await["openTask"], true, "{what}");
        assert_eq!(d.tt.remaining(), 0, "{what}: a reply was not used");
    }
}

/// T-AO-05: a change, made by an edit or only through the shell, gives the reminder and leaves the task open.
#[tokio::test]
async fn ao05_any_change() {
    let w = world("ao05");
    let d = start(&w, "p25-ao05", &Opts::default());
    let mut c = d.client().await;
    let rows = [
        ed("src/a.txt", "a2", "A2"),
        wr("new.txt", "new\n"),
        sh("echo more >> src/a.txt"),
        sh("echo new > made.txt"),
        sh("rm src/b.txt"),
    ];
    for change in rows {
        let what = change.to_string();
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all([calls(&[change]), say("Changed it."), say("All done.")]);
        let ev = go(&d, &mut c, &chat).await;
        let t = task_of(&ev);
        waits(&d, &mut c, &chat, &t, &what).await;
        assert_eq!(reminders(&d, &chat), 1, "{what}");
        let ends = of_type(&ev, "taskState");
        assert_eq!(ends.len(), 2, "{what}: running, then waiting");
        d.tt.push(fin("done"));
        assert_eq!(task_of(&go(&d, &mut c, &chat).await), t, "{what}");
    }
}

/// T-AO-06, 07: the tree decides: an ignored file, and a change undone or written again the same, count as nothing.
#[tokio::test]
async fn ao06_ao07_nothing_in_the_tree() {
    let w = world("ao06");
    let d = start(&w, "p25-ao06", &Opts::default());
    let mut c = d.client().await;
    let rows: [(&str, Vec<Value>); 4] = [
        ("ignored", vec![wr("build/o", "o"), wr("x.log", "l")]),
        (
            "edited back",
            vec![ed("src/a.txt", "a2", "A2"), ed("src/a.txt", "A2", "a2")],
        ),
        ("made and removed", vec![wr("t.txt", "t"), sh("rm t.txt")]),
        (
            "the same bytes, another time",
            vec![sh("cp src/a.txt x.log; touch -d 2001-01-01 src/a.txt")],
        ),
    ];
    for (what, steps) in rows {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all(steps.iter().map(|s| calls(std::slice::from_ref(s))));
        d.tt.push(say(ANSWER));
        d.tt.route(|body| {
            let last = body["contents"].as_array()?.last()?.to_string();
            last.contains("haven't called finish_task")
                .then(|| say(ANSWER))
        });
        let t = task_of(&go(&d, &mut c, &chat).await);
        assert!(reminders(&d, &chat) <= 1, "{what}");
        if reminders(&d, &chat) == 0 {
            silent(&d, &chat, Some(&clone), &t);
        } else {
            assert_eq!(closes_of(&d, &chat, &t)[0]["by"], "harness", "{what}");
        }
        assert_eq!(clone.join("build/o").exists(), what == "ignored");
        assert_eq!(d.tt.remaining(), 0, "{what}");
    }
}

/// T-AO-07, last row: an edit from a turn that ended `waiting`, undone after the next message.
#[tokio::test]
async fn ao07_undone_after_the_next_message() {
    let w = world("ao07");
    let d = start(&w, "p25-ao07", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[wr("t.txt", "t")]),
        say("Shall I keep it?"),
        say("Shall I keep it?"),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    waits(&d, &mut c, &chat, &t, "the question").await;
    d.tt.push_all([calls(&[sh("rm t.txt")]), say("It's gone.")]);
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    assert_eq!(reminders(&d, &chat), 1);
    silent(&d, &chat, Some(&clone), &t);
}

/// T-AO-08: the agent's own commits: netting to nothing they are folded away and the flag says so; with a change the task stays open.
#[tokio::test]
async fn ao08_agent_commits() {
    let w = world("ao08");
    let d = start(&w, "p25-ao08", &Opts::default());
    let mut c = d.client().await;
    let [commit, revert] = commit_and_revert();
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(std::slice::from_ref(&commit)),
        calls(&[revert]),
        say(ANSWER),
        say(ANSWER),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    assert_eq!(reminders(&d, &chat), 1, "R1 trusts stat data");
    silent_with(&d, &chat, Some(&clone), &t, &json!(["agentCommitsFolded"]));
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[commit]), say("Did it."), say("Did it.")]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    waits(&d, &mut c, &chat, &t, "a commit").await;
    assert_eq!(reminders(&d, &chat), 1);
}

/// T-AO-08b: what no commit takes keeps the task open until it is discarded; a switched branch alone doesn't.
#[tokio::test]
async fn ao08b_what_no_commit_takes() {
    let w = world("ao08b");
    let d = start(&w, "p25-ao08b", &Opts::default());
    let mut c = d.client().await;
    let outside = w.base.join("outside");
    std::fs::create_dir_all(&outside).expect("outside");
    std::fs::write(outside.join("o.txt"), "outside").expect("o");
    let nested = "git init -q sub; echo x > sub/f.txt";
    let hard = "mkdir -p build; echo h > build/h.o; ln build/h.o hard.txt";
    for (what, made, command) in [
        ("a nested repo", "sub", Some(nested)),
        ("a hard link", "hard.txt", Some(hard)),
        ("a junction", "jn", None),
    ] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let path = clone.join(made);
        let g = gate();
        let held = say(ANSWER).with_step(0, Step::Gate(g.clone()));
        let n = d.tt.model_requests().len() + 2;
        d.tt.push_all([calls(&[command.map_or_else(|| rd("src/a.txt"), sh)]), held]);
        let r = d.send(&mut c, &chat, "go").await;
        let t = r["result"]["taskId"].as_str().expect("task").to_owned();
        until_asked(&d, &mut c, &chat, n).await;
        if command.is_none() {
            let link = path.display().to_string();
            let to = outside.display().to_string();
            let out = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J", &link, &to])
                .output()
                .expect("mklink");
            assert!(out.status.success(), "{out:?}");
        }
        assert!(std::fs::symlink_metadata(&path).is_ok(), "{what}: made");
        g.add_permits(1);
        d.wait_idle(&chat).await;
        waits(&d, &mut c, &chat, &t, what).await;
        assert_eq!(reminders(&d, &chat), 0, "{what}");
        let r = c.call("task.discard", json!({ "chatId": chat })).await;
        assert!(r.get("result").is_some(), "{what}: {r}");
        let gone = recs(&d, &chat, "taskDiscarded");
        assert_eq!((gone.len(), &gone[0]["taskId"]), (1, &json!(t)), "{what}");
        assert!(std::fs::symlink_metadata(&path).is_err(), "{what}: left");
        let kept = std::fs::read_to_string(outside.join("o.txt"));
        assert_eq!(kept.expect("the outside file"), "outside");
        d.tt.push(say(ANSWER));
        let r = d.send(&mut c, &chat, "And now?").await;
        let t = r["result"]["taskId"].as_str().expect("task").to_owned();
        eventually("the next answer closes its task", || {
            !closes_of(&d, &chat, &t).is_empty()
        })
        .await;
        d.wait_idle(&chat).await;
        silent(&d, &chat, Some(&clone), &t);
    }
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[sh("git checkout -q -b mine")]), say(ANSWER)]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    silent_with(&d, &chat, Some(&clone), &t, &json!(["branchSwitched"]));
}

/// T-AO-09: a read-only chat's answer closes with no commit, its folder untouched.
#[tokio::test]
async fn ao09_read_only() {
    let w = world("ao09");
    let d = start(&w, "p25-ao09", &Opts::default());
    let mut c = d.client().await;
    let mid = mid_merge(&w);
    let head = gout(&mid, &["rev-parse", "HEAD"]);
    for (folder, file) in [(&w.plain, "a.txt"), (&mid, "f.txt")] {
        let (chat, _) = new_chat(&mut c, folder).await;
        assert!(clone_of(&d, &chat).await.is_none());
        let bytes = std::fs::read(folder.join(file)).expect("file");
        d.tt.push_all([calls(&[rd(file)]), say(ANSWER)]);
        let t = task_of(&go(&d, &mut c, &chat).await);
        silent(&d, &chat, None, &t);
        assert_eq!(std::fs::read(folder.join(file)).expect("file"), bytes);
    }
    assert_eq!(gout(&mid, &["rev-parse", "HEAD"]), head);
    assert!(mid.join(".git").join("MERGE_HEAD").exists());
    assert!(!w.plain.join(".git").exists());
}

fn force_state(d: &D, chat: &str, state: WorkspaceState) {
    let store = d.daemon.store();
    let id = ChatId::parse(chat).expect("id");
    let mut record = store.read_workspace(&id).expect("read").expect("record");
    record.state = state;
    if state == WorkspaceState::Failed {
        record.attempts = svapna_agent::workspace::MAX_ATTEMPTS;
    }
    store.write_workspace(&id, &record).expect("write");
}

/// T-AO-10: while the clone is `preparing` the task stays open; once it is ready the next answer closes it.
#[tokio::test]
async fn ao10_preparing() {
    let w = world("ao10");
    let d = start(&w, "p25-ao10", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    force_state(&d, &chat, WorkspaceState::Preparing);
    d.tt.push(say(ANSWER));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let closed_early = closes_of(&d, &chat, &t);
    assert_eq!(closed_early, Vec::<Value>::new(), "still preparing");
    waits(&d, &mut c, &chat, &t, "preparing").await;
    force_state(&d, &chat, WorkspaceState::Ready);
    d.tt.push(say(ANSWER));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    silent(&d, &chat, Some(&clone), &t);
}

/// T-AO-10b: a clone that failed or is damaged says nothing about changes, so the task stays open.
#[tokio::test]
async fn ao10b_failed_or_damaged() {
    let w = world("ao10b");
    let d = start(&w, "p25-ao10b", &Opts::default());
    let mut c = d.client().await;
    for state in [WorkspaceState::Failed, WorkspaceState::Damaged] {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        force_state(&d, &chat, state);
        d.tt.push(say(ANSWER));
        let t = task_of(&go(&d, &mut c, &chat).await);
        waits(&d, &mut c, &chat, &t, &format!("{state:?}")).await;
    }
}

/// T-AO-11: a tree that can't be taken leaves the task open with no error; the next answer closes it.
#[tokio::test]
async fn ao11_no_tree() {
    let w = world("ao11");
    let d = start(&w, "p25-ao11", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let lock = index_lock(&d, &chat);
    std::fs::write(&lock, "").expect("lock");
    d.tt.push(say(ANSWER));
    let t = task_of(&go(&d, &mut c, &chat).await);
    waits(&d, &mut c, &chat, &t, "the index is locked").await;
    std::fs::remove_file(&lock).expect("unlock");
    d.tt.push(say(ANSWER));
    d.tt.route(|body| {
        let last = body["contents"].as_array()?.last()?.to_string();
        last.contains("haven't called finish_task")
            .then(|| say(ANSWER))
    });
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    silent(&d, &chat, Some(&clone), &t);
    assert_eq!(reminders(&d, &chat), 0, "R1: nothing was ever changed");
}

/// T-AO-11, damaged: a task that changed a file in a clone that is then damaged isn't closed as if it had changed nothing.
#[tokio::test]
async fn ao11_damaged_after_a_change() {
    let w = world("ao11d");
    let d = start(&w, "p25-ao11d", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[wr("one.txt", "1")]),
        say("Wrote it."),
        say("Wrote it."),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    waits(&d, &mut c, &chat, &t, "the change").await;
    force_state(&d, &chat, WorkspaceState::Damaged);
    d.tt.push(say(ANSWER));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    waits(&d, &mut c, &chat, &t, "damaged").await;
}

/// T-AO-11c, a store failure: the run ends with no close and no `waiting`, and once the file can be read the chat works again.
#[tokio::test]
async fn ao11c_store_failure() {
    let w = world("ao11c");
    let d = start(&w, "p25-ao11c", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    d.tt.push(say(ANSWER).with_step(1, Step::Gate(g.clone())));
    let r = d.send(&mut c, &chat, "What is a crate?").await;
    let t = r["result"]["taskId"].as_str().expect("task").to_owned();
    until_asked(&d, &mut c, &chat, 1).await;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(d.home().join("chats").join(&chat).join("workspace.json"))
        .expect("lock the record");
    g.add_permits(1);
    eventually("the run ends", || d.daemon.running_tasks() == 0).await;
    drop(lock);
    assert_eq!(closes_of(&d, &chat, &t), Vec::<Value>::new());
    let states = recs(&d, &chat, "taskState");
    let states: Vec<&Value> = states.iter().map(|s| &s["state"]).collect();
    assert_eq!(states, ["running"], "no end is stored");
    d.tt.push(say(ANSWER));
    let r = d.send(&mut c, &chat, "Again?").await;
    assert_eq!(r["result"]["taskId"], t.as_str(), "{r}");
    eventually("the next answer closes it", || {
        !closes_of(&d, &chat, &t).is_empty()
    })
    .await;
}

/// T-AO-11c, damage found by the step: the task stays open, the workspace is `damaged` and a client is told.
#[tokio::test]
async fn ao11c_damage_is_announced() {
    let w = world("ao11e");
    let d = start(&w, "p25-ao11e", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    d.tt.push(say(ANSWER).with_step(1, Step::Gate(g.clone())));
    let r = d.send(&mut c, &chat, "What is a crate?").await;
    let t = r["result"]["taskId"].as_str().expect("task").to_owned();
    until_asked(&d, &mut c, &chat, 1).await;
    c.notes.clear();
    std::fs::write(clone.join(".git").join("commondir"), "../x\n").expect("plant");
    g.add_permits(1);
    let _ = d.collect(&mut c, &chat).await;
    waits(&d, &mut c, &chat, &t, "damaged").await;
    assert_eq!(ws_state(&d, &chat), "damaged");
    let _ = c.call("chat.list", json!({})).await;
    let told = |n: &Value| n["method"] == "chat.workspace" && n["params"]["state"] == "damaged";
    assert!(c.notes.iter().any(told), "nobody was told: {:#?}", c.notes);
}

/// T-AO-12: the commit step failing after the tree was taken leaves the task open with no error.
#[tokio::test]
async fn ao12_commit_step_fails() {
    let w = world("ao12");
    let d = start(&w, "p25-ao12", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let [commit, revert] = commit_and_revert();
    let g = gate();
    d.tt.push_all([
        calls(&[commit]),
        calls(&[revert]),
        say(ANSWER).with_step(0, Step::Gate(g.clone())),
        say(ANSWER),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    until_asked(&d, &mut c, &chat, 3).await;
    let lock = clone
        .join(".git")
        .join(format!("{}.lock", branch_ref(&clone)));
    std::fs::write(&lock, "").expect("lock the branch");
    g.add_permits(1);
    let _ = d.collect(&mut c, &chat).await;
    let t = r["result"]["taskId"].as_str().expect("task").to_owned();
    waits(&d, &mut c, &chat, &t, "the branch is locked").await;
    std::fs::remove_file(&lock).expect("unlock");
    d.tt.push(say(ANSWER));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    assert_eq!(closes_of(&d, &chat, &t)[0]["by"], "harness");
}

/// T-AO-13, first row: a message queued while the answer streams goes into the same task, which closes after that message's answer.
#[tokio::test]
async fn ao13_queued_while_it_streams() {
    let w = world("ao13");
    let d = start(&w, "p25-ao13", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    d.tt.push_all([
        say(ANSWER).with_step(1, Step::Gate(g.clone())),
        say("And a module is a namespace."),
    ]);
    let r = d.send(&mut c, &chat, "What is a crate?").await;
    let t = r["result"]["taskId"].as_str().expect("task").to_owned();
    until_asked(&d, &mut c, &chat, 1).await;
    assert_eq!(queue(&mut c, &chat, "And a module?").await, false);
    g.add_permits(1);
    eventually("the task closes", || !closes_of(&d, &chat, &t).is_empty()).await;
    d.wait_idle(&chat).await;
    silent(&d, &chat, Some(&clone), &t);
    assert_eq!(recs(&d, &chat, "taskFinished").len(), 1);
    assert_eq!(trecs(&d, &chat, "").len(), 1, "one task");
    let reqs = d.tt.model_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(last_user(&reqs[1]), "And a module?");
}

/// T-AO-13, 14, the other rows: a message or a Stop at any moment of the close is either before the commit point, and the task stays open for it, or after it, and the close is whole; never a mix and nothing lost.
#[tokio::test]
async fn ao13_ao14_during_the_close() {
    let w = world("ao14");
    let d = start(&w, "p25-ao14", &Opts::default());
    let mut c = d.client().await;
    let mut before = [0, 0];
    for attempt in 0..8 {
        let stop = attempt % 2 == 1;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        bulk(&clone, 600);
        gout(&clone, &["add", "-A"]);
        gout(&clone, &["commit", "-qm", "bulk"]);
        d.tt.push(fin("the bulk"));
        let _ = go(&d, &mut c, &chat).await;
        d.wait_idle(&chat).await;
        let n = d.tt.model_requests().len();
        d.tt.push(say(ANSWER));
        let r = d.send(&mut c, &chat, "What is a crate?").await;
        let t = r["result"]["taskId"].as_str().expect("task").to_owned();
        loop {
            let n = c.chat_event(&chat, Duration::from_secs(30)).await;
            if n.expect("an event")["event"]["type"] == "messageEnded" {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(attempt * 15)).await;
        if stop {
            let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
            let ok = r.get("result").is_some() || reason(&r) == Some("notRunning");
            assert!(ok, "{r}");
            d.wait_idle(&chat).await;
            let stopped = recs(&d, &chat, "error");
            if closes_of(&d, &chat, &t).is_empty() {
                before[1] += 1;
                assert_eq!(stopped.len(), 1, "{stopped:#?}");
                assert_eq!(stopped[0]["kind"], "userStopped");
                assert_eq!(info(&mut c, &chat).await["openTask"], true);
            } else {
                assert_eq!(stopped, Vec::<Value>::new());
                let at = closes_of(&d, &chat, &t)[0]["seq"].as_u64();
                let accepted = recs(&d, &chat, "cancelRequested");
                assert!(
                    accepted.iter().all(|r| r["seq"].as_u64() > at),
                    "AO2: a Stop accepted before the commit point was ignored"
                );
                silent(&d, &chat, Some(&clone), &t);
            }
            continue;
        }
        d.tt.push(say("And a module is a namespace."));
        let _ = queue(&mut c, &chat, "And a module?").await;
        eventually("the queued message's answer", || {
            d.tt.model_requests().len() == n + 2
        })
        .await;
        eventually("its task closes", || {
            recs(&d, &chat, "taskFinished").last().is_some_and(|r| {
                let asked = seq_of(&d, &chat, |m| {
                    m["type"] == "userMessage" && m.to_string().contains("And a module?")
                });
                r["seq"].as_u64() > Some(asked)
            })
        })
        .await;
        d.wait_idle(&chat).await;
        assert_eq!(last_user(&d.tt.model_requests()[n + 1]), "And a module?");
        assert_eq!(recs(&d, &chat, "error"), Vec::<Value>::new());
        let opened = trecs(&d, &chat, "").len();
        silent(&d, &chat, Some(&clone), &t);
        if opened == 2 {
            before[0] += 1;
        } else {
            assert_eq!(opened, 3, "the bulk's, the question's and its own");
        }
        assert_eq!(recs(&d, &chat, "taskFinished").len(), opened);
    }
    assert!(before[0] > 0, "no message came before the commit point");
    assert!(before[1] > 0, "no Stop came before the commit point");
}

/// T-AO-14b: once K1 has put a moved branch back, a Stop or a queued message can't undo the close: it is whole, with its flag, and nothing is lost.
#[tokio::test]
async fn ao14b_after_a_branch_is_put_back() {
    let w = world("ao14b");
    let d = start(&w, "p25-ao14b", &Opts::default());
    let mut c = d.client().await;
    let [commit, revert] = commit_and_revert();
    for (row, stop) in [
        ("folded", true),
        ("folded", false),
        ("switched", true),
        ("switched", false),
    ] {
        let mut in_time = false;
        for attempt in 0..6 {
            let what = format!("{row}, stop {stop}, {attempt}");
            let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
            let folded = row == "folded";
            let (before, answers, flag) = if folded {
                let turns = vec![
                    calls(std::slice::from_ref(&commit)),
                    calls(std::slice::from_ref(&revert)),
                ];
                (turns, 2, "agentCommitsFolded")
            } else {
                let away = sh("git checkout -q -b mine");
                (vec![calls(&[away])], 1, "branchSwitched")
            };
            let head = clone.join(".git").join("HEAD");
            let branch = clone.join(".git").join(branch_ref(&clone));
            let home = std::fs::read_to_string(&head).expect("HEAD");
            let start = tip(&clone);
            let n = d.tt.model_requests().len() + before.len() + answers;
            d.tt.push_all(before);
            for _ in 0..answers {
                d.tt.push(say(ANSWER));
            }
            let r = d.send(&mut c, &chat, "go").await;
            let t = r["result"]["taskId"].as_str().expect("task").to_owned();
            until_asked(&d, &mut c, &chat, n).await;
            let back = || {
                let at = std::fs::read_to_string(&branch).unwrap_or_default();
                let on = std::fs::read_to_string(&head).unwrap_or_default();
                at.trim() == start && on == home
            };
            let late = std::time::Instant::now() + Duration::from_secs(30);
            while !back() {
                assert!(std::time::Instant::now() < late, "{what}: never put back");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            if stop {
                let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
                in_time |= r.get("result").is_some();
            } else {
                d.tt.push(say("And a module is a namespace."));
                in_time |= queue(&mut c, &chat, "And a module?").await == false;
                eventually("both tasks close", || {
                    recs(&d, &chat, "taskFinished").len() == 2
                })
                .await;
            }
            d.wait_idle(&chat).await;
            assert_eq!(recs(&d, &chat, "error"), Vec::<Value>::new(), "{what}");
            silent_with(&d, &chat, Some(&clone), &t, &json!([flag]));
            if in_time {
                break;
            }
        }
        assert!(in_time, "{row}, stop {stop}: never before the close ended");
    }
}

/// T-AO-17: a run that was stopped or failed leaves its task open; the next message's plain answer closes it.
#[tokio::test]
async fn ao17_after_a_stop() {
    let w = world("ao17");
    let d = start(&w, "p25-ao17", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let t = stopped_task(&d, &mut c, &chat, &[]).await;
    assert_eq!(closes_of(&d, &chat, &t), Vec::<Value>::new());
    d.tt.push(say(ANSWER));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    silent(&d, &chat, Some(&clone), &t);
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(Reply::fixture("synthetic-400-api-key-invalid"));
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "stopped");
    let t = task_of(&ev);
    assert_eq!(closes_of(&d, &chat, &t), Vec::<Value>::new());
    d.tt.push(say(ANSWER));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t);
    silent(&d, &chat, Some(&clone), &t);
}

/// T-AO-18: a model that calls `finish_task` all the same closes the task as before.
#[tokio::test]
async fn ao18_finish_task_all_the_same() {
    let w = world("ao18");
    let d = start(&w, "p25-ao18", &Opts::default());
    let mut c = d.client().await;
    let rows = [
        vec![turn(&[text(ANSWER), finish("Explained crates.")], "STOP")],
        vec![
            turn(&[text(ANSWER), rd("src/a.txt")], "STOP"),
            fin("Explained crates."),
        ],
        vec![fin("Explained crates.")],
    ];
    for replies in rows {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all(replies);
        let t = task_of(&go(&d, &mut c, &chat).await);
        let (rec, _) = closed(&d, &chat, Some(&clone), &t, "agent", "done", &[]);
        assert_eq!(rec["summary"], "Explained crates.");
        assert_eq!(results_of(&d, &chat).last().expect("it").2, NOTHING_CHANGED);
    }
}

/// T-AO-19, 20: several questions and then a change: one commit, on the start they all share; every request holds the whole conversation with no harness note, long results shortened and short ones not.
#[tokio::test]
async fn ao19_ao20_in_a_row() {
    let w = world("ao19");
    std::fs::write(
        w.repo.join("long.txt"),
        "a long line of words\n".repeat(400),
    )
    .expect("long");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "long"]);
    let d = start(&w, "p25-ao19", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let base = tip(&clone);
    let mut tasks = Vec::new();
    for (i, path) in ["src/a.txt", "long.txt", "src/b.txt"].iter().enumerate() {
        d.tt.push_all([calls(&[rd(path)]), say(&format!("answer {i}"))]);
        let r = d.send(&mut c, &chat, &format!("question {i}")).await;
        assert!(r.get("result").is_some(), "{r}");
        let t = task_of(&d.collect(&mut c, &chat).await);
        silent(&d, &chat, Some(&clone), &t);
        tasks.push(t);
    }
    d.tt.push_all([calls(&[ed("src/a.txt", "a2", "A2")]), fin("Changed a.")]);
    let last = task_of(&go(&d, &mut c, &chat).await);
    let files = [("src/a.txt", "modified")];
    let (rec, commit) = closed(&d, &chat, Some(&clone), &last, "agent", "done", &files);
    assert_eq!(rec["startCommit"], json!(base));
    assert_eq!(commits_after(&clone, &base), [commit.expect("a commit")]);
    for t in &tasks {
        assert_eq!(start_of(&d, &chat, t), Some(json!(base)));
        assert_ne!(*t, last);
    }
    let reqs = d.tt.model_requests();
    let sent = contents(&reqs[6]);
    let said: Vec<&str> = sent.iter().map(|(_, what)| what.as_str()).collect();
    assert_eq!(
        said,
        [
            "question 0",
            "read_file",
            "response:read_file",
            "answer 0",
            "question 1",
            "read_file",
            "response:read_file",
            "answer 1",
            "question 2",
            "read_file",
            "response:read_file",
            "answer 2",
            "go",
        ]
    );
    for req in &reqs {
        assert!(!req.body["contents"].to_string().contains("harness note"));
    }
    let reads = response_text(&reqs[6], "read_file");
    assert!(
        reads[0].contains("a2"),
        "a short one as it was: {}",
        reads[0]
    );
    assert!(reads[1].contains("shortened by svapna"), "{}", reads[1]);
    prefix_rule(&reqs);
}

/// T-AO-22: a kill at each step of the close; the restart finishes what had passed the commit point and adds no note, then or later.
#[tokio::test]
async fn ao22_repair() {
    let w = world("ao22");
    let opts = Opts::default();
    let rows = [
        ("before the commit point", -1, false),
        ("no mirror record", 0, false),
        ("no state", 0, true),
        ("all stored", 1, true),
    ];
    for (i, (what, upto, mirror)) in rows.into_iter().enumerate() {
        let d = start(&w, &format!("p25-ao22{i}"), &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(say(ANSWER));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let point = seq_of(&d, &chat, |r| r["type"] == "taskFinished");
        let keep = point.checked_add_signed(upto).expect("a seq");
        drop(c);
        d.tt.push(say("Resumed."));
        let d = crash_at(&w, d, &opts, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(keep));
            if !mirror {
                keep_tasks(home, &chat, |r| r["type"] != "finished");
            }
        })
        .await;
        if upto < 0 {
            assert!(
                closes_of(&d, &chat, &t)
                    .iter()
                    .all(|r| r["seq"].as_u64() > Some(point)),
                "{what}: nothing closed by the repair itself"
            );
        } else {
            silent(&d, &chat, Some(&clone), &t);
            assert_eq!(d.tt.model_requests().len(), 1, "{what}: no resume");
        }
        d.wait_idle(&chat).await;
        assert_eq!(
            recs(&d, &chat, "harnessNote"),
            Vec::<Value>::new(),
            "{what}"
        );
        let stored = (d.messages(&chat), d.tasks(&chat));
        let d = restart(&w, d, &opts).await;
        let mut c = d.client().await;
        assert_eq!((d.messages(&chat), d.tasks(&chat)), stored, "{what}");
        let n = d.tt.model_requests().len();
        if d.tt.remaining() == 0 {
            d.tt.push(say("Next."));
        }
        let _ = go(&d, &mut c, &chat).await;
        let sent = d.tt.model_requests()[n].body["contents"].to_string();
        assert!(!sent.contains("harness note"), "{what}: {sent}");
    }
}
