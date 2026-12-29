//! The install through the daemon: T-O2-27, 29, 31, 32, 34 to 36, 52, 53, 55 to 59, 66, 67, daemon half (J, P1, P5, R, U).

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;
use crate::h25::sh;
use crate::i::*;

fn outcome(note: &Value) -> (&str, Option<&str>) {
    let install = &note["install"];
    let outcome = install["outcome"].as_str().expect("an outcome");
    (outcome, install["reason"].as_str())
}

fn stages(notes: &[Value]) -> Vec<Option<&str>> {
    let mut stages: Vec<_> = notes.iter().map(|n| n["stage"].as_str()).collect();
    stages.dedup();
    stages
}

/// What the model was given first, with this chat's ids and paths taken out.
fn first_request(d: &D, chat: &Chat, at: usize) -> String {
    let body = d.tt.model_requests()[at].body.to_string();
    let path = json!(chat.clone()).to_string();
    let body = body.replace(path.trim_matches('"'), "CLONE");
    body.replace(&chat.id, "CHAT")
        .replace(short(&chat.id), "SHORT")
}

/// T-O2-27, 31, 36, 56, 63, 64, 66: a message waits for the install, whose stage every client sees; the shell settings' limits don't cut it; the model is told nothing of it; and neither a later task, a restart nor a new config runs it again (J1, J5, J9, P1, R4).
#[tokio::test]
async fn t27_waits_and_runs_once() {
    let w = world("t27");
    let s = Scripts::new(&w.base);
    let opts = Opts {
        config: Some("[shell]\ntimeout_seconds = 2\nmax_timeout_seconds = 2\n".to_owned()),
        ..Opts::default()
    };
    let d = daemon(&w, "t27", &opts);
    let mut c = d.ready().await;
    let plain = Chat::new(&mut c, &w.repo).await;
    d.tt.push(say("ok"));
    d.run(&mut c, &plain.id, "hi").await;
    let p = plain.project.clone();
    let command = s.script("wait", WAIT);
    accept(&d, &mut c, &p, &installing(&[], &command)).await;

    let (id, _) = new_chat(&mut c, &w.repo).await;
    s.reached("started").await;
    let began = Instant::now();
    d.tt.push(say("ok"));
    let r = d.send(&mut c, &id, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    let mut late = d.client().await;
    let r = late
        .call("chat.subscribe", json!({ "chatId": id, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    tokio::time::sleep(Duration::from_millis(3_000).saturating_sub(began.elapsed())).await;
    assert_eq!(d.tt.model_requests().len(), 1, "the message didn't wait");
    s.go();
    let seen = notes(&mut c, &id).await;
    assert_eq!(stages(&seen), [None, Some("installing"), None]);
    let seen_late = notes(&mut late, &id).await;
    assert_eq!(stages(&seen_late), [Some("installing"), None]);
    assert_eq!(seen_late.last(), seen.last());
    let note = seen.last().expect("a note").clone();
    assert_eq!(
        (&note["state"], outcome(&note).0),
        (&json!("ready"), "passed")
    );
    assert!(note.get("installCommit").is_none(), "{note}");
    let lines = copy_lines(&id);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = lines[0].to_string();
    assert!(line.contains("Passed") && !line.contains(CANARY), "{line}");
    d.collect(&mut c, &id).await;
    let chat = Chat {
        id: id.clone(),
        project: p.clone(),
        note,
    };
    assert_eq!(d.tt.model_requests().len(), 2);
    assert_eq!(first_request(&d, &chat, 1), first_request(&d, &plain, 0));

    accept(&d, &mut c, &p, &installing(&[], &s.script("other", ""))).await;
    d.tt.push(say("ok"));
    d.run(&mut c, &id, "again").await;
    drop((c, late));
    let d = crate::h24::restart(&w, d, &opts).await;
    let mut c = d.ready().await;
    d.tt.push(say("ok"));
    d.run(&mut c, &id, "and again").await;
    assert_eq!(s.starts(), ["wait"]);
    assert_eq!(install_log(&d.log(&id)).len(), 1);
    nothing_leaked(d.still_home());
}

/// T-O2-32, 34, 35, 67: the install is asked of no one though a rule denies its command to the agent; after a failure the agent runs the same thing as its own work; the checkout isn't touched (J6, J9, J11, N11).
#[tokio::test]
async fn t32_no_prompt_no_rules() {
    let w = world("t32");
    put(&w.repo, "package-lock.json", "LOCK1\n");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "lock"]);
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t32", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let p = first.project.clone();
    let denied = s.script("pass", PASS);
    let script = posix(&s.file("pass"));
    let rules = [
        crate::h24::shell_rule(1, "deny", &["bash", &script]),
        crate::h24::shell_rule(2, "ask", &["bash"]),
    ];
    crate::h24::write_rules(d.home(), &p, &format!("v = 1\n\n{}", rules.concat()));
    crate::h24::acknowledge(&d, &mut c, &p).await;
    accept(&d, &mut c, &p, &installing(&[], &denied)).await;
    let before = all_files(&w.repo);

    let passed = Chat::new(&mut c, &w.repo).await;
    assert_eq!(outcome(&passed.note), ("passed", None));
    assert_eq!(crate::h24::verdicts(&d, &passed.id).len(), 0);
    let none = d.messages(&passed.id);
    assert!(none.iter().all(|r| r["type"] != "permissionAsked"));
    d.tt.push_all([crate::h25::calls(&[sh(&denied)]), say("ok")]);
    run_with(&d, &mut c, &passed.id, |_| Some("allowOnce")).await;
    let results = crate::h24::result_texts(&d, &passed.id);
    assert_eq!(results.len(), 1);
    assert_ne!(results[0].0, "ok", "{results:?}");
    assert_eq!(s.starts(), ["pass"]);

    let fail = s.script("fail", &format!("{PASS}\nexit 3"));
    accept(&d, &mut c, &p, &installing(&[], &fail)).await;
    let failed = Chat::new(&mut c, &w.repo).await;
    assert_eq!(outcome(&failed.note), ("failed", None));
    assert_eq!(failed.note["install"]["exitCode"], 3);
    let clone = failed.clone();
    let lock = || std::fs::read_to_string(clone.join("package-lock.json")).expect("lock");
    assert_eq!(lock(), "LOCK1\n");
    let own = s.script("own", PASS);
    d.tt.push_all([crate::h25::calls(&[sh(&own)]), say("ok")]);
    let events = run_with(&d, &mut c, &failed.id, |_| Some("allowOnce")).await;
    assert_eq!(of_type(&events, "permissionAsked").len(), 1);
    assert_eq!(lock(), "LOCK2\n");
    assert_eq!(s.starts(), ["pass", "fail", "own"]);
    for request in d.tt.model_requests() {
        let body = request.body.to_string();
        assert!(!body.contains("\"failed\"") && !body.contains("exitCode"));
    }
    let same = all_files(&w.repo) == before;
    assert!(same, "the checkout changed");
}

/// T-O2-29: a process the install starts is refused by svapna's pipe before any method runs, so it can't accept a config or answer for the user (N5, P2.4 C1).
#[tokio::test]
async fn t29_pipe_refused() {
    let w = world("t29");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t29", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let p = first.project.clone();
    let set = json!({
        "jsonrpc": "2.0", "id": 2, "method": "projectConfig.acknowledge",
        "params": { "projectId": p, "hash": "0".repeat(64) },
    });
    let frames = [crate::h24::hello_frame(), set];
    let probe = crate::h24::Probe::new(&w, &d, "install", &frames);
    let nested = crate::h24::Probe::new(&w, &d, "nested", &frames);
    let body = format!("{}\nbash -c \"{}\"", probe.command(), nested.command());
    let text = installing(&[], &s.script("pipe", &body));
    accept(&d, &mut c, &p, &text).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    assert_eq!(outcome(&chat.note), ("passed", None));
    for out in [probe.output(), nested.output()] {
        let first = out.lines().find_map(|l| l.strip_prefix("FIRST "));
        let first = first.unwrap_or_else(|| panic!("no answer: {out}"));
        let refusal: Value = serde_json::from_str(first).expect("json");
        assert_eq!(refusal["error"]["code"], -32004, "{out}");
        assert!(!out.contains("\"result\""), "{out}");
    }
    let kept = std::fs::read_to_string(config_path(&d, &p)).expect("config");
    assert_eq!(kept, text);
}

/// T-O2-52, 53, 45: Stop with a message waiting stops both, a second Stop is fine, and the clone is put back with no lock left; Stop with no message stops the install alone; later there is nothing to stop (R1, P5, C3, C6).
#[tokio::test]
async fn t52_stop() {
    let w = world("t52");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t52", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let body =
        format!("echo half > src/app.js\necho > .git/index.lock\necho > .git/HEAD.lock\n{WAIT}");
    let text = installing(&[], &s.script("wait", &body));
    accept(&d, &mut c, &first.project, &text).await;
    for waiting in [true, false] {
        let asked = d.tt.model_requests().len();
        s.clear();
        let (id, project) = new_chat(&mut c, &w.repo).await;
        let install = s.reached("started").await;
        if waiting {
            let r = d.send(&mut c, &id, "hi").await;
            assert!(r.get("result").is_some(), "{r}");
        }
        for _ in 0..2 {
            let r = c.call("chat.cancel", json!({ "chatId": id })).await;
            assert_eq!(r["result"], json!({}), "{r}");
        }
        let note = notes(&mut c, &id).await.pop().expect("a note");
        assert_eq!(outcome(&note), ("stopped", None), "{note}");
        install.gone().await;
        assert_eq!(note["install"]["reset"][0]["path"], "src/app.js");
        let chat = Chat { id, project, note };
        let clone = chat.clone();
        let app = std::fs::read_to_string(clone.join("src/app.js")).expect("app");
        assert_eq!(app, "line 1\nline 2\n");
        for lock in ["index.lock", "HEAD.lock"] {
            assert!(!clone.join(".git").join(lock).exists(), "{lock}");
        }
        assert_eq!(d.tt.model_requests().len(), asked);
        if waiting {
            let events = d.collect(&mut c, &chat.id).await;
            let last = of_type(&events, "taskState").pop().expect("a state");
            assert_eq!(last["state"], "stopped", "{events:?}");
        }
        let r = c.call("chat.cancel", json!({ "chatId": chat.id })).await;
        assert_eq!(reason(&r), Some("notRunning"), "{r}");
        let log = install_log(&d.log(&chat.id));
        assert_eq!((log.len(), &log[0]["stopped"]), (1, &json!(true)));
        d.tt.push(say("ok"));
        d.run(&mut c, &chat.id, "go on").await;
        assert_eq!(d.tt.model_requests().len(), asked + 1);
    }
    assert_eq!(s.starts(), ["wait", "wait"]);
}

/// T-O2-54, 55: a delete during the install ends its process and leaves no clone; Quit doesn't wait for it, and the next start puts the clone back and goes on as `cutOff` (R2, R3).
#[tokio::test]
async fn t55_delete_and_quit() {
    let w = world("t55");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t55", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let body = format!("echo half > src/app.js\n{WAIT}");
    let text = installing(&[".env"], &s.script("wait", &body));
    accept(&d, &mut c, &first.project, &text).await;

    let (id, _) = new_chat(&mut c, &w.repo).await;
    let install = s.reached("started").await;
    let r = c.call("chat.delete", json!({ "chatId": id })).await;
    assert!(r.get("result").is_some(), "{r}");
    install.gone().await;
    assert!(clones(&w).iter().eq([short(&first.id)]), "{:?}", clones(&w));
    assert!(!d.chat_dir(&id).exists());

    s.clear();
    let (id, project) = new_chat(&mut c, &w.repo).await;
    let install = s.reached("started").await;
    drop(c);
    let began = Instant::now();
    let d = crate::h24::restart(&w, d, &Opts::default()).await;
    assert!(began.elapsed() < Duration::from_secs(30), "Quit waited");
    install.gone().await;
    let mut c = d.ready().await;
    d.tt.push(say("ok"));
    d.run(&mut c, &id, "hi").await;
    let chat = Chat {
        id,
        project,
        note: json!({}),
    };
    let record = chat.record(&d);
    assert_eq!(record["state"], "ready");
    assert_eq!(outcome(&record), ("cutOff", None));
    assert_eq!(record["attempts"], 0);
    assert_eq!(record["install"]["reset"][0]["path"], "src/app.js");
    assert_eq!(record["copiedItems"], json!([".env", "config/.env"]));
    let log = install_log(&d.log(&chat.id));
    let outcomes: Vec<_> = log.iter().map(|r| r["outcome"].as_str()).collect();
    assert_eq!(outcomes, [Some("cutOff")]);
    assert_eq!(s.starts(), ["wait", "wait"]);
    nothing_leaked(d.still_home());
}

/// T-O2-05, 57 to 59: an unaccepted config runs nothing, then or once accepted, in a chat that starts in Auto too; an accepted one runs in either mode, with git's login off only when the chat is in Auto as the install starts (F2, U1, U3).
#[tokio::test]
async fn t57_held_and_auto() {
    let w = world("t57");
    put(&w.repo, "t-a/1", "1\n");
    put(&w.repo, "t-a/2", "2\n");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t57", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let p = first.project.clone();
    let r = crate::ha3::ack(&mut c, &p).await;
    assert_eq!(r["result"], json!({}), "{r}");
    let command = s.script("env", LOGIN);
    edit(&d, &p, &in_auto(&installing(&["t-a/"], &command)));
    let held = Chat::new(&mut c, &w.repo).await;
    assert_eq!(outcome(&held.note), ("notRun", Some("configHeld")));
    acknowledge(&d, &mut c, &p).await;
    d.tt.push(say("ok"));
    d.run(&mut c, &held.id, "hi").await;
    assert_eq!(s.starts().len(), 0);
    assert_eq!(install_log(&d.log(&held.id)).len(), 0);

    for (modes, login) in [
        (&[][..], LOGIN_OFF),
        (&["ask"], ""),
        (&["ask", "auto"], LOGIN_OFF),
    ] {
        let lock = crate::b_stop::lock(&w.repo.join("t-a/2"));
        let (id, _) = new_chat(&mut c, &w.repo).await;
        let (chat, _) = crate::ha3::info(&mut c, &id).await;
        assert_eq!(chat["mode"], "auto", "O8's first mode");
        crate::b_stop::copying_now(&w, &id).await;
        for mode in modes {
            let r = crate::ha3::set_mode(&mut c, &id, mode).await;
            assert_eq!(r["result"], json!({}), "{r}");
        }
        drop(lock);
        let note = notes(&mut c, &id).await.pop().expect("a note");
        assert_eq!(note["state"], "ready");
        assert_eq!(outcome(&note), ("passed", None), "{modes:?}");
        assert_eq!(install_log(&d.log(&id)).len(), 1);
        assert_eq!(s.login(), login, "{modes:?}");
    }
    assert_eq!(s.starts(), ["env"; 3]);
}

/// T-O2-58: in Auto, degraded or not, the install runs with git's login off, a switch to Ask while it runs changes nothing, and neither the engine nor the judge is asked; so too for a clone made at an Auto chat's next message (U1 to U3, N5).
#[tokio::test]
async fn t58_auto_without_the_judge() {
    use crate::ha3::{A, World, ack, info, set_mode};
    for elevated in [false, true] {
        let label = if elevated { "o2t58e" } else { "o2t58" };
        let w = World::new(label);
        let s = Scripts::new(&w.root.path);
        let opts = crate::ha3::Opts {
            elevated: Some(elevated),
            ..crate::ha3::Opts::default()
        };
        let a = A::start(&w, label, &opts);
        let mut c = a.ready().await;
        let old = Chat::new(&mut c, &w.repo).await;
        ack(&mut c, &old.project).await;
        let command = s.script("env", &format!("{WAIT}\n{LOGIN}"));
        let config = in_auto(&installing(&[], &command));
        accept(&a, &mut c, &old.project, &config).await;

        let (id, _) = new_chat(&mut c, &w.repo).await;
        s.reached("started").await;
        let (chat, _) = info(&mut c, &id).await;
        assert_eq!(chat["mode"], "auto");
        let r = set_mode(&mut c, &id, "ask").await;
        assert_eq!(r["result"], json!({}), "{r}");
        s.go();
        let note = notes(&mut c, &id).await.pop().expect("a note");
        assert_eq!(outcome(&note), ("passed", None));
        assert_eq!(s.login(), LOGIN_OFF);

        std::fs::remove_dir_all(old.clone()).expect("remove the clone");
        std::fs::remove_file(a.chat_dir(&old.id).join("workspace.json")).expect("the record");
        std::fs::remove_file(s.sig("login")).expect("the last one");
        let r = set_mode(&mut c, &old.id, "auto").await;
        assert_eq!(r["result"], json!({}), "{r}");
        a.tt.push(say("ok"));
        a.run(&mut c, &old.id, "hi").await;
        assert_eq!(old.record(&a)["install"]["outcome"], "passed");
        let (chat, _) = info(&mut c, &old.id).await;
        let causes = if elevated {
            json!(["elevated"])
        } else {
            json!([])
        };
        assert_eq!(
            (&chat["mode"], &chat["autoDegraded"]),
            (&json!("auto"), &causes)
        );
        assert_eq!(s.login(), LOGIN_OFF);

        assert_eq!((a.fj.calls(), a.engine_calls().len()), (0, 0));
        for chat in [&id, &old.id] {
            let kept = [a.log(chat), a.messages(chat)].concat();
            assert!(kept.iter().all(|r| r["type"] != "autoVerdict"), "{kept:?}");
        }
        assert_eq!(s.starts(), ["env", "env"]);
    }
}
