//! The daemon passes each project's accepted config into preparation, and nothing it copies leaves the clone: T-O2-03 to 08, 14, 25, 63, 66, daemon half.

use serde_json::{Value, json};

use crate::h::*;

const TRACKED: [&str; 2] = [".gitignore", "src/app.js"];

fn held() -> Value {
    json!({
        "copied": 0, "bytes": 0, "held": true, "timedOut": false, "listFailed": false,
        "skipped": [], "capSkipped": 0, "more": 0,
    })
}

/// T-O2-03, 05, 08, 63: no config copies nothing and adds nothing to the wire; an unaccepted or broken one is `held`; an accepted one copies, for its own project only, and the note, record and subscribe answer agree.
#[tokio::test]
async fn t05_accepted_configs_only() {
    let w = world("t05");
    let d = daemon(&w, "t05", &Opts::default());
    let mut c = d.ready().await;
    let none = Chat::new(&mut c, &w.repo).await;
    let p = none.project.clone();
    assert_eq!(none.record(&d)["v"], 1);
    for name in ["ignored", "copiedItems", "stage", "install"] {
        assert!(!none.note.to_string().contains(name), "{}", none.note);
        assert!(!none.record(&d).to_string().contains(name));
    }
    assert_eq!(copy_lines(&none.id).len(), 0);
    assert!(names(&none.clone()).iter().eq(TRACKED));

    edit(&d, &p, &copying(&[".env", "node_modules/"]));
    let waiting = Chat::new(&mut c, &w.repo).await;
    acknowledge(&d, &mut c, &p).await;
    let copied = Chat::new(&mut c, &w.repo).await;
    edit(&d, &p, &copying(&["**"]));
    let changed = Chat::new(&mut c, &w.repo).await;
    edit(&d, &p, "copyIgnored = [\".env\"");
    let broken = Chat::new(&mut c, &w.repo).await;
    for chat in [&waiting, &changed, &broken] {
        assert_eq!(*chat.ignored(), held());
        assert!(names(&chat.clone()).iter().eq(TRACKED));
        let record = chat.record(&d);
        assert_eq!(record["v"], 2);
        assert!(record.get("copiedItems").is_none());
        assert_eq!(copy_lines(&chat.id).len(), 1);
    }

    let items = [".env", "config/.env", "node_modules"];
    assert_eq!(copied.record(&d)["copiedItems"], json!(items));
    assert!(copied.note.get("copiedItems").is_none());
    let report = copied.ignored();
    assert_eq!(
        (&report["copied"], &report["held"]),
        (&json!(7), &json!(false))
    );
    let in_clone = names(&copied.clone());
    assert_eq!(in_clone.len(), TRACKED.len() + 7, "{in_clone:?}");
    assert!(!in_clone.contains("key.pem"));
    for name in &in_clone {
        let read = |dir: &std::path::Path| std::fs::read(dir.join(name)).expect("read");
        assert_eq!(read(&copied.clone()), read(&w.repo), "{name}");
    }
    let line = &copy_lines(&copied.id)[..];
    assert_eq!(line.len(), 1);
    let line = line[0].to_string();
    for part in ["\"files\":7", "\"timed_out\":false", "\"cap_skipped\":0"] {
        assert!(line.contains(part), "{part}: {line}");
    }
    let other = w.base.join("other");
    put(&other, ".gitignore", ".env\n");
    put(&other, ".env", "API=other\n");
    git(&other, &["init", "-q"]);
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "other"]);
    let elsewhere = Chat::new(&mut c, &other).await;
    assert_ne!(elsewhere.project, p);
    assert!(elsewhere.note["report"].get("ignored").is_none());
    assert!(names(&elsewhere.clone()).iter().eq([".gitignore"]));

    let mut late = d.client().await;
    let params = json!({ "chatId": copied.id, "afterSeq": 0 });
    let r = late.call("chat.subscribe", params).await;
    assert!(r.get("result").is_some(), "{r}");
    let again = notes(&mut late, &copied.id).await;
    assert_eq!(again, [copied.note]);
}

/// T-O2-06: a folder with no clone gets nothing; once the user makes it a repo, the next message makes the clone with the accepted list (F5, W7).
#[tokio::test]
async fn t06_read_only_then_a_repo() {
    let w = world("t06");
    let d = daemon(&w, "t06", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.plain).await;
    let text = copying(&[".env", "node_modules/"]);
    accept(&d, &mut c, &first.project, &text).await;
    let plain = Chat::new(&mut c, &w.plain).await;
    assert_eq!(plain.project, first.project);
    assert_eq!(plain.note["state"], "readOnly", "{}", plain.note);
    assert!(plain.note.get("report").is_none());
    assert_eq!(plain.record(&d)["v"], 1);
    assert_eq!(clones(&w).len(), 0);
    fill_ignored(&w.plain);
    put(&w.plain, ".gitignore", "node_modules/\n.env\n*.pem\n");
    git(&w.plain, &["init", "-q"]);
    git(&w.plain, &["add", "-A"]);
    git(&w.plain, &["commit", "-q", "-m", "c1"]);
    d.tt.push(say("ok"));
    d.run(&mut c, &plain.id, "hi").await;
    let record = plain.record(&d);
    assert_eq!(record["state"], "ready", "{record}");
    let items = json!([".env", "config/.env", "node_modules"]);
    assert_eq!(record["copiedItems"], items);
}

/// T-O2-07: a chat from before the package, with no workspace record, gets its clone and the copy at its next message.
#[tokio::test]
async fn t07_chat_without_a_record() {
    let w = world("t07");
    let d = daemon(&w, "t07", &Opts::default());
    let mut c = d.ready().await;
    let old = Chat::new(&mut c, &w.repo).await;
    accept(&d, &mut c, &old.project, &copying(&[".env"])).await;
    std::fs::remove_dir_all(old.clone()).expect("remove the clone");
    let file = d.chat_dir(&old.id).join("workspace.json");
    std::fs::remove_file(file).expect("remove the record");
    d.tt.push(say("ok"));
    d.run(&mut c, &old.id, "hi").await;
    let record = old.record(&d);
    assert_eq!(record["copiedItems"], json!([".env", "config/.env"]));
    assert!(names(&old.clone()).contains("config/.env"));
}

/// T-AO-08c (P2.5 AO1, I12): a copied file that git no longer ignores keeps an answered task open.
#[tokio::test]
async fn ao08c_a_copied_file_not_ignored() {
    let w = world("ao08c");
    let d = daemon(&w, "ao08c", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    accept(&d, &mut c, &first.project, &copying(&[".env"])).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    d.tt.push(say("Like this."));
    run_with(&d, &mut c, &chat.id, |_| Some("allowOnce")).await;
    let ends = |d: &D| -> Vec<Value> {
        let all = d.messages(&chat.id);
        let states = all.iter().filter(|r| r["type"] == "taskState");
        let ends = states.filter(|r| r["state"] != "running");
        ends.map(|r| r["state"].clone()).collect()
    };
    assert_eq!(ends(&d), ["finished"], "copied and ignored");
    let ignore = json!({ "path": ".gitignore", "content": "t-*/\n" });
    d.tt.push_all([
        one("write_file", &ignore),
        one("finish_task", &json!({ "summary": "done" })),
    ]);
    run_with(&d, &mut c, &chat.id, |_| Some("allowOnce")).await;
    d.tt.push(say("Like that."));
    run_with(&d, &mut c, &chat.id, |_| Some("allowOnce")).await;
    assert_eq!(ends(&d), ["finished", "finished", "waiting"]);
}

/// T-O2-14, 25, 66: the agent can't read a copied secret or put one in its task's commit, and no secret reaches a request, record, log or commit; the copy report is in no request (I5, I7, I12, N3).
#[tokio::test]
async fn t14_secrets_stay_in_the_clone() {
    let w = world("t14");
    let d = daemon(&w, "t14", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let text = copying(&[".env", "*.pem", "node_modules/"]);
    accept(&d, &mut c, &first.project, &text).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    let clone = chat.clone();
    d.tt.push_all([
        turn(
            &[
                call("read_file", &json!({ "path": ".env" })),
                call("read_file", &json!({ "path": "key.pem" })),
                call("search", &json!({ "pattern": "SECRET-(ENV|PEM)" })),
                call("list", &json!({ "path": "." })),
            ],
            "STOP",
        ),
        turn(
            &[
                call(
                    "write_file",
                    &json!({ "path": ".gitignore", "content": "t-*/\n" }),
                ),
                call(
                    "write_file",
                    &json!({ "path": "node_modules/new.js", "content": "new\n" }),
                ),
                call(
                    "write_file",
                    &json!({ "path": "env.example", "content": "API=\n" }),
                ),
            ],
            "STOP",
        ),
        one("finish_task", &json!({ "summary": "done" })),
        say("done"),
    ]);
    let events = run_with(&d, &mut c, &chat.id, |_| Some("allowOnce")).await;
    let results = of_type(&events, "toolResult");
    assert!(results.len() >= 7, "{results:#?}");
    for result in &results[..2] {
        assert_ne!(result["outcome"], "ok", "{result}");
    }
    let tasks = d.tasks(&chat.id);
    let finished = tasks.iter().find(|t| t["type"] == "finished");
    let finished = finished.unwrap_or_else(|| panic!("{tasks:#?}"));
    let flags = finished["flags"].to_string();
    assert!(flags.contains("copiedPathLeftOut"), "{finished}");
    let commit = finished["commit"].as_str().expect("a commit");
    let args = ["show", "--format=", "--name-only", commit];
    let shown = git_text(&clone, &args);
    let shown: Vec<&str> = shown.lines().collect();
    assert_eq!(shown, [".gitignore", "env.example"]);
    let objects = git_text(&clone, &["cat-file", "--batch-all-objects", "--batch"]);
    assert!(!objects.contains(SECRET));
    for request in d.tt.requests() {
        let body = request.body.to_string();
        assert!(!body.contains("SECRET-ENV") && !body.contains("SECRET-PEM"));
        for name in ["copiedItems", "capSkipped", "listFailed"] {
            assert!(!body.contains(name), "{name} is in a request");
        }
    }
    for (path, bytes) in all_files(d.still_home()) {
        let text = String::from_utf8_lossy(&bytes);
        let found = text.contains("SECRET-ENV") || text.contains("SECRET-PEM");
        assert!(!found, "a secret is in {}", path.display());
    }
    assert!(logged("SECRET-ENV").is_empty() && logged("SECRET-PEM").is_empty());
    for line in copy_lines(&chat.id) {
        let line = line.to_string();
        for name in [".env", ".pem", "node_modules"] {
            assert!(!line.contains(name), "{line}");
        }
    }
}

fn git_text(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}
