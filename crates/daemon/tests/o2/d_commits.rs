//! Tasks, bring-back and Auto after an install's commit: T-O2-48 to 51, daemon half (E1 to E5).

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;
use crate::h25::{
    act, act_read, calls, ed, eventually, finish, sh, start_of, task_of, wr, ws_state,
};
use crate::i::*;

const LOCK: &str = "a\nb\nc\nd\n";

/// RO with a tracked lockfile the install rewrites.
pub fn with_lock(label: &str) -> World {
    let w = world(label);
    put(&w.repo, "package-lock.json", LOCK);
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "lock"]);
    w
}

pub fn text(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_default()
}

/// Runs a turn of `parts`, allowing what it asks, and returns its task.
pub async fn task(d: &D, c: &mut Client, chat: &str, parts: &[Value]) -> String {
    while c
        .chat_event(chat, std::time::Duration::from_millis(300))
        .await
        .is_some()
    {}
    d.tt.push(calls(parts));
    let ends = parts.iter().any(|p| p.to_string().contains("finish_task"));
    if !ends {
        d.tt.push(say("done for now"));
    }
    let events = run_with(d, c, chat, |_| Some("allowOnce")).await;
    task_of(&events)
}

/// The chat's bring-backs so far, as type, tasks and reason.
fn brought(d: &D, chat: &str, task: &str) -> Vec<(String, Value)> {
    let records = d.messages(chat).into_iter();
    let ours = records.filter(|r| {
        let ids = r["taskIds"].as_array();
        ids.is_some_and(|ids| ids.contains(&json!(task)))
            && (r["type"] == "taskBroughtBack" || r["type"] == "taskBringBackHeld")
    });
    ours.map(|r| {
        (
            r["type"].as_str().expect("type").to_owned(),
            r["reason"].clone(),
        )
    })
    .collect()
}

/// T-O2-48, 49: until a task commits, every task starts at the install's commit, after a task that changed nothing, a discard and a restart too; only the tasks' own changes are brought back (E1, E2, E4, E5).
#[tokio::test]
async fn t48_tasks_start_at_the_install_commit() {
    let w = with_lock("t48");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t48", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let install = installing(&[], &s.script("pass", PASS));
    accept(&d, &mut c, &first.project, &install).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    let (id, clone) = (chat.id.clone(), chat.clone());
    let commit = chat.note["installCommit"].clone();
    assert!(commit.is_string(), "{}", chat.note);
    assert_eq!(chat.record(&d)["installCommit"], commit);

    let nothing = task(&d, &mut c, &id, &[finish("nothing")]).await;
    assert_eq!(start_of(&d, &id, &nothing), Some(commit.clone()));
    for _ in 0..2 {
        let edit = ed("src/app.js", "line 1", "line one");
        let dropped = task(&d, &mut c, &id, &[edit]).await;
        assert_eq!(start_of(&d, &id, &dropped), Some(commit.clone()));
        let (r, _) = act_read(&mut c, "discard", &id).await;
        assert!(r.get("result").is_some(), "{r}");
        assert_eq!(text(&clone, "src/app.js"), "line 1\nline 2\n");
        assert_eq!(text(&clone, "package-lock.json"), "LOCK2\n");
        assert_eq!(text(&clone, "gen.txt"), "gen\n");
    }
    let edit = ed("src/app.js", "line 1", "line one");
    let open = task(&d, &mut c, &id, &[edit]).await;
    drop(c);
    let d = crate::h24::restart(&w, d, &Opts::default()).await;
    let mut c = d.ready().await;
    let r = c
        .call("chat.subscribe", json!({ "chatId": id, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    d.tt.push(calls(&[finish("one")]));
    run_with(&d, &mut c, &id, |_| Some("allowOnce")).await;
    assert_eq!(start_of(&d, &id, &open), Some(commit.clone()));
    eventually("the bring-back", || !brought(&d, &id, &open).is_empty()).await;
    assert_eq!(brought(&d, &id, &open)[0].0, "taskBroughtBack");
    assert_eq!(text(&w.repo, "src/app.js"), "line one\nline 2\n");
    assert_eq!(text(&w.repo, "package-lock.json"), LOCK);
    assert!(!w.repo.join("gen.txt").exists());

    let edit = ed("src/app.js", "line 2", "line two");
    let next = task(&d, &mut c, &id, &[edit, finish("two")]).await;
    let start = start_of(&d, &id, &next).expect("a start commit");
    assert_ne!(start, commit);
    eventually("the second", || !brought(&d, &id, &next).is_empty()).await;
    assert_eq!(brought(&d, &id, &next)[0].0, "taskBroughtBack");
    assert_eq!(text(&w.repo, "src/app.js"), "line one\nline two\n");

    let edit = ed("package-lock.json", "LOCK2", "LOCK3");
    let clash = task(&d, &mut c, &id, &[edit, finish("lock")]).await;
    eventually("the hold", || !brought(&d, &id, &clash).is_empty()).await;
    assert_eq!(brought(&d, &id, &clash)[0].0, "taskBringBackHeld");
    assert_eq!(text(&w.repo, "package-lock.json"), LOCK);
    assert_eq!(s.starts(), ["pass"]);
}

/// T-O2-48: with no install commit, tasks start at the baseline (E1).
#[tokio::test]
async fn t48_no_install_commit() {
    let w = with_lock("t48n");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t48n", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    for (name, body) in [("noop", ""), ("fail", &*format!("{PASS}\nexit 1"))] {
        let install = installing(&[], &s.script(name, body));
        accept(&d, &mut c, &first.project, &install).await;
        let chat = Chat::new(&mut c, &w.repo).await;
        assert!(chat.note.get("installCommit").is_none());
        let edit = ed("src/app.js", "line 1", "line one");
        let opened = task(&d, &mut c, &chat.id, &[edit]).await;
        let base = chat.record(&d)["baselineCommit"].clone();
        assert_eq!(start_of(&d, &chat.id, &opened), Some(base));
    }
}

/// T-O2-26, 51: what the install changed is no unsaved work when the chat is deleted, and a clone that lost the install's commit is damaged (E4, P2.2 X2, G4).
#[tokio::test]
async fn t51_recorded_commit() {
    let w = with_lock("t51");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t51", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let install = installing(&[".env"], &s.script("pass", PASS));
    accept(&d, &mut c, &first.project, &install).await;
    let unused = Chat::new(&mut c, &w.repo).await;
    assert!(unused.note["installCommit"].is_string());
    let r = c.call("chat.delete", json!({ "chatId": unused.id })).await;
    assert_eq!(r["result"]["cloneDeleted"], true, "{r}");
    assert!(r["result"].get("uncommittedChanges").is_none(), "{r}");

    let chat = Chat::new(&mut c, &w.repo).await;
    let base = chat.record(&d)["baselineCommit"].clone();
    let base = base.as_str().expect("baseline");
    let lose = format!(
        "git reset -q --hard {base} && git reflog expire --expire=now --all && git gc -q --prune=now"
    );
    task(&d, &mut c, &chat.id, &[sh(&lose)]).await;
    let commit = chat.note["installCommit"].as_str().expect("commit");
    let kept = crate::h25::gtry(&chat.clone(), &["cat-file", "-e", commit]);
    assert!(kept.is_none(), "the commit is still there");
    act(&mut c, "markDone", &chat.id).await;
    d.tt.push(say("ok"));
    d.send(&mut c, &chat.id, "go on").await;
    eventually("damaged", || ws_state(&d, &chat.id) == "damaged").await;
}

/// T-O2-50: in Auto a script the install wrote, or one the copy brought, isn't known to be the project's own, so it is shown before it runs; one unchanged since the baseline is known (E3, A3 S4).
#[tokio::test]
async fn t50_snapshot_before_the_install() {
    use crate::ha3::{A, World, ack, set_mode};
    let w = World::new("o2t50");
    put(&w.repo, ".gitignore", "out/\n");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "ignore"]);
    put(&w.repo, "out/tool.sh", "echo tool\n");
    let s = Scripts::new(&w.root.path);
    let a = A::start(&w, "o2t50", &crate::ha3::Opts::default());
    let mut c = a.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let body = "echo 'echo changed' > build.sh\necho 'echo new' > scripts/new.sh";
    let install = installing(&["out/"], &s.script("script", body));
    accept(&a, &mut c, &first.project, &install).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    assert!(chat.note["installCommit"].is_string(), "{}", chat.note);
    assert!(chat.clone().join("out/tool.sh").is_file());
    ack(&mut c, &first.project).await;
    let r = set_mode(&mut c, &chat.id, "auto").await;
    assert_eq!(r["result"], json!({}), "{r}");
    for (command, known) in [
        ("bash scripts/check.sh", true),
        ("bash build.sh", false),
        ("bash out/tool.sh", false),
        ("bash scripts/new.sh", false),
    ] {
        let before = a.fj.calls();
        a.fj.out(crate::ha3::ask("machineState"));
        crate::ha3::script(&a, vec![crate::ha3::rs(command)]);
        let prompt = crate::ha3::to_prompt(&a, &mut c, &chat.id).await;
        crate::ha3::answered(&mut c, &chat.id, &prompt, "deny").await;
        crate::ha3::finish(&a, &mut c, &chat.id).await;
        let judged = a.fj.calls() > before;
        assert_eq!(judged, known, "{command}: {prompt}");
        if !known {
            let reasons = prompt["reasons"].as_array().expect("reasons");
            assert!(reasons.contains(&json!("unpinnedRun")), "{command}");
            a.fj.clear_steps();
        }
        a.tt.push(calls(&[finish("done")]));
        crate::ha3::run(&a, &mut c, &chat.id, crate::ha3::never).await;
    }
    let _ = wr;
}

/// T-i304-13 install: a clash over a file the chat's install rewrote is `changed`, and either choice leaves the install's other changes out of the folder.
#[tokio::test]
async fn i304_t13_choose_after_an_install() {
    for keep in ["mine", "svapna"] {
        let label = format!("i304{keep}");
        let w = with_lock(&label);
        let s = Scripts::new(&w.base);
        let d = daemon(&w, &label, &Opts::default());
        let mut c = d.ready().await;
        let first = Chat::new(&mut c, &w.repo).await;
        let install = installing(&[], &s.script("pass", PASS));
        accept(&d, &mut c, &first.project, &install).await;
        let chat = Chat::new(&mut c, &w.repo).await;
        let edit = ed("package-lock.json", "LOCK2", "LOCK3");
        let t = task(&d, &mut c, &chat.id, &[edit, finish("lock")]).await;
        eventually("the hold", || !brought(&d, &chat.id, &t).is_empty()).await;
        let held = d.messages(&chat.id).pop().expect("held");
        let clash = held["clashes"][0].clone();
        assert_eq!(clash["kind"], "changed", "{held}");
        let choice = json!({ "path": clash["path"], "keep": keep, "mine": clash["mine"], "theirs": clash["theirs"] });
        let params = json!({ "chatId": chat.id, "choices": [choice] });
        let r = c.call("task.bringBack", params).await;
        assert_eq!(
            r["result"],
            json!({ "taskIds": [t], "broughtBack": true }),
            "{r}"
        );
        let want = if keep == "mine" { LOCK } else { "LOCK3\n" };
        assert_eq!(text(&w.repo, "package-lock.json"), want);
        assert_eq!(text(&chat.clone(), "package-lock.json"), want);
        assert_eq!(text(&chat.clone(), "gen.txt"), "gen\n");
        assert!(!w.repo.join("gen.txt").exists());
    }
}
