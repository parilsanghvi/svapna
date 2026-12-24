//! Layer 2 (L1 to L6, T7, A7): T-P2.4-29 to 35 and 38.

use serde_json::{Value, json};

use crate::h::*;

/// T-P2.4-29: one `permission` record per verdict, before its `toolCall` record, with reasons, rule ids and `fullyParsed`; an answered ask has a second record for its re-judge; a user deny has none (L3, A15, Q12).
#[tokio::test]
async fn t29_every_verdict_logged() {
    let w = World::new("t29");
    let d = start(&w, "t29", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "allow", &["echo", "t"])),
    );
    d.tt.push_all([
        one("read_file", &json!({ "path": "src/a.txt" })),
        one(
            "write_file",
            &json!({ "path": "src/x.txt", "content": "x" }),
        ),
        one("run_shell", &json!({ "command": "cat .env" })),
        one("run_shell", &json!({ "command": "rm x" })),
        one("run_shell", &json!({ "command": "echo t" })),
        say("ok"),
    ]);
    let mut n = 0;
    let ev = run_with(&d, &mut c, &chat, |_| {
        n += 1;
        Some(if n == 1 { "allowOnce" } else { "deny" })
    })
    .await;
    let ids: Vec<String> = of_type(&ev, "toolCall")
        .iter()
        .map(|t| t["callId"].as_str().expect("id").to_owned())
        .collect();
    let log = d.log(&chat);
    let records = |id: &str| -> Vec<(usize, Value)> {
        log.iter()
            .enumerate()
            .filter(|(_, r)| r["type"] == "permission" && r["callId"] == id)
            .map(|(i, r)| (i, r.clone()))
            .collect()
    };
    let tool_at = |id: &str| {
        log.iter()
            .position(|r| r["type"] == "toolCall" && r["callId"] == id)
            .expect("toolCall record")
    };
    let counts: Vec<usize> = ids.iter().map(|i| records(i).len()).collect();
    assert_eq!(
        counts,
        [1, 2, 1, 1, 1],
        "Q12: the answered ask is judged again"
    );
    for id in &ids {
        for (at, r) in records(id) {
            assert!(at < tool_at(id), "before the toolCall record");
            assert!(r["taskId"].is_string(), "{r}");
            assert!(r["reasons"].is_array() && r["ruleIds"].is_array());
        }
    }
    let first = |i: usize| records(&ids[i])[0].1.clone();
    assert_eq!(first(0)["decision"], "allow");
    assert_eq!(first(0)["fullyParsed"], Value::Null, "a file action");
    assert_eq!(first(1)["decision"], "ask");
    assert_eq!(
        records(&ids[1])[1].1["decision"],
        "ask",
        "the re-judge, still ask before the answer runs it"
    );
    assert_eq!(first(2)["decision"], "deny");
    assert_eq!(first(2)["fullyParsed"], true);
    assert!(
        first(2)["ruleIds"]
            .as_array()
            .expect("ids")
            .iter()
            .any(|i| i.as_str().is_some_and(|s| s.starts_with("builtin:"))),
        "W11: built-in ids: {}",
        first(2)
    );
    assert_eq!(first(3)["decision"], "ask");
    assert_eq!(first(4)["decision"], "allow");
    assert_eq!(first(4)["ruleIds"], json!([rid(1)]), "the user rule's id");
    assert!(
        log.iter()
            .all(|r| r["type"] != "permission" || r.get("summary").is_none())
    );
}

/// T-P2.4-30: each edit and write is logged with its final path, bytes written and the SHA-256 before and after; a refused one logs none (T7, A15, Q11).
#[tokio::test]
async fn t30_edit_and_write_logged() {
    let w = World::new("t30");
    let d = start(&w, "t30", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
        ),
        one(
            "write_file",
            &json!({ "path": "src/new.txt", "content": "new\n" }),
        ),
        one(
            "write_file",
            &json!({ "path": "src/b.txt", "content": "B\n" }),
        ),
        one(
            "edit_file",
            &json!({ "path": "src/b.txt", "oldString": "nope", "newString": "x" }),
        ),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &chat, always("deny")).await;
    let calls: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|r| r["type"] == "toolCall")
        .collect();
    let sha = |b: &[u8]| svapna_agent::rules::sha256_hex(b);
    let rows: [(&str, Option<&[u8]>, &[u8]); 3] = [
        ("src/a.txt", Some(b"a1\na2\na3\n"), b"A1\na2\na3\n"),
        ("src/new.txt", None, b"new\n"),
        ("src/b.txt", Some(b"b1\nb2\n"), b"B\n"),
    ];
    for (i, (rel, before, after)) in rows.iter().enumerate() {
        let r = &calls[i];
        assert!(
            same(
                std::path::Path::new(r["path"].as_str().expect("path")),
                &clone.join(rel)
            ),
            "{r}"
        );
        assert_eq!(r["bytesWritten"], after.len(), "{rel}");
        assert_eq!(r["sha256After"], sha(after), "{rel}");
        assert_eq!(
            r["sha256Before"],
            before.map_or(Value::Null, |b| json!(sha(b))),
            "{rel}"
        );
    }
    assert!(
        calls[3].get("sha256After").is_none(),
        "refused: no write fields"
    );
}

/// T-P2.4-31: no permission, mode or init record, ask id or rule id reaches a model request; the model sees only results (A7, A15).
#[tokio::test]
async fn t31_records_stay_out_of_the_model() {
    let w = World::new("t31");
    let d = start(&w, "t31", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo one" })),
        one("run_shell", &json!({ "command": "echo two" })),
        one("run_shell", &json!({ "command": "echo three" })),
        say("ok"),
    ]);
    let answers = ["allowOnce", "deny", "alwaysAllow"];
    let mut n = 0;
    let ev = run_with(&d, &mut c, &chat, |_| {
        n += 1;
        answers.get(n - 1).copied()
    })
    .await;
    let asks: Vec<String> = of_type(&ev, "permissionAsked")
        .iter()
        .map(|a| a["askId"].as_str().expect("ask").to_owned())
        .collect();
    let rule = of_type(&ev, "permissionAnswered")
        .iter()
        .find_map(|a| a["ruleId"].as_str().map(str::to_owned))
        .expect("a rule was written");
    let r = c
        .call(
            "rules.remove",
            json!({ "projectId": project, "ruleId": rule, "chatId": chat, "askId": asks[2] }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    d.tt.push_all([one("run_shell", &json!({ "command": "echo four" }))]);
    let _ = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    d.tt.push_all([say("continued")]);
    let _ = d.run(&mut c, &chat, "go on").await;
    let (plain, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &plain).await;
    d.tt.push_all([
        one("write_file", &json!({ "path": "x.txt", "content": "x" })),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &plain, always("deny")).await;
    let mut words: Vec<String> = asks.clone();
    words.push(rule);
    for kind in [
        "permissionAsked",
        "permissionAnswered",
        "permissionCancelled",
        "permissionRuleUndone",
        "initGitOffered",
        "modeChanged",
        "alwaysAllow",
    ] {
        words.push(kind.to_owned());
    }
    for (i, req) in d.tt.model_requests().iter().enumerate() {
        let raw = String::from_utf8_lossy(&req.raw).into_owned();
        for w in &words {
            assert!(!raw.contains(w.as_str()), "request {i} holds {w}");
        }
    }
    let all: String =
        d.tt.model_requests()
            .iter()
            .map(|r| String::from_utf8_lossy(&r.raw).into_owned())
            .collect();
    assert!(
        all.contains("The user denied this action."),
        "the model sees the deny as a result"
    );
}

/// T-P2.4-32: `npm test && rm -rf x` asks with no Always allow; `cat .env` is denied with an error the model sees; `bash -c '…'` asks as not fully parsed (P2.4-A1, L1, L2).
#[tokio::test]
async fn t32_verdicts_end_to_end() {
    let w = World::new("t32");
    let d = start(&w, "t32", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "npm test && rm -rf x" })),
        one("run_shell", &json!({ "command": "cat .env" })),
        one("run_shell", &json!({ "command": "bash -c 'ls'" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0]["summary"], "npm test && rm -rf x");
    assert_eq!(asked[0]["alwaysAllow"], Value::Null);
    assert_eq!(asked[1]["summary"], "bash -c 'ls'");
    assert!(
        asked[1]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == "notFullyParsed")
    );
    assert_eq!(asked[1]["alwaysAllow"], Value::Null);
    let texts = result_texts(&d, &chat);
    assert_eq!(
        texts[1],
        (
            "error".to_owned(),
            "denied: svapna doesn't run commands that read secret files such as .env.".to_owned()
        )
    );
    let reqs = d.tt.model_requests();
    assert!(
        String::from_utf8_lossy(&reqs[2].raw).contains("secret files such as .env"),
        "L2: the model sees it"
    );
    assert_eq!(reqs.len(), 4, "the loop went on after each");
}

/// T-P2.4-33: the verdict uses the `HOME` the child sees, the mount table, svapna home and the clone as the workspace; modes don't change shell verdicts (L1, P2.3 B3, P2.1 I3, I4, W8).
#[tokio::test]
async fn t33_context_is_the_child_s() {
    let w = World::new("t33");
    let bash_home = w.base.join("bashhome");
    std::fs::create_dir_all(&bash_home).expect("home");
    let d = start(
        &w,
        "t33",
        &Opts {
            shell: Some(shell_with_home(Some(&bash_home))),
            ..Opts::default()
        },
    );
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let home = long(d.home());
    let cmds = [
        "cat ~/notes.txt".to_owned(),
        format!("cat {}", posix(&w.victim.join("v.txt"))),
        format!("cat '{}'", home.join("config.toml").display()),
        format!("cat '{}'", w.repo.join("src").join("a.txt").display()),
    ];
    for cmd in &cmds {
        d.tt.push(one("run_shell", &json!({ "command": cmd })));
    }
    d.tt.push(say("ok"));
    let _ = run_with(&d, &mut c, &chat, always("deny")).await;
    let v = verdicts(&d, &chat);
    let has = |i: usize, k: &str| {
        v[i]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == k)
    };
    assert!(
        has(0, "outsideWorkspace"),
        "a: ~ is the child's HOME: {}",
        v[0]
    );
    assert!(has(1, "outsideWorkspace"), "c: /c/ mounts: {}", v[1]);
    assert!(has(2, "alwaysAsk"), "d: svapna home: {}", v[2]);
    assert!(
        has(3, "outsideWorkspace"),
        "e: the checkout is outside the clone: {}",
        v[3]
    );
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo x > src/a.txt" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(of_type(&ev, "permissionAsked").len(), 1, "f: W8");
    let w2 = World::new("t33b");
    let d2 = start(
        &w2,
        "t33b",
        &Opts {
            shell: Some(shell_with_home(None)),
            ..Opts::default()
        },
    );
    let mut c2 = d2.client().await;
    let (chat2, _, _) = clone_chat(&d2, &mut c2, &w2).await;
    d2.tt.push_all([
        one("run_shell", &json!({ "command": "cat $HOME/notes.txt" })),
        say("ok"),
    ]);
    let _ = run_with(&d2, &mut c2, &chat2, always("deny")).await;
    let v2 = verdicts(&d2, &chat2);
    assert!(
        v2[0]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == "notFullyParsed"),
        "b: HOME unknown: {}",
        v2[0]
    );
}

/// T-P2.4-34: calls run one at a time and each is judged right before it runs, so an Always allow answered for the first covers the second; a deny is not remembered (L1, AU2, P1.4 L2).
#[tokio::test]
async fn t34_judged_one_at_a_time() {
    let w = World::new("t34");
    let d = start(&w, "t34", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let turn3 = || {
        turn(
            &[
                call("run_shell", &json!({ "command": "echo hi" })),
                call("run_shell", &json!({ "command": "echo hi" })),
                call(
                    "write_file",
                    &json!({ "path": "src/x.txt", "content": "x" }),
                ),
            ],
            "STOP",
        )
    };
    d.tt.push_all([turn3(), say("ok")]);
    let mut n = 0;
    let ev = run_with(&d, &mut c, &chat, |_| {
        n += 1;
        Some(if n == 1 { "alwaysAllow" } else { "allowOnce" })
    })
    .await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked.len(), 2, "calls 1 and 3");
    assert_eq!(asked[1]["tool"], "write_file");
    let rule = of_type(&ev, "permissionAnswered")[0]["ruleId"].clone();
    let v = verdicts(&d, &chat);
    let second = of_type(&ev, "toolCall")[1]["callId"].clone();
    let r = v
        .iter()
        .find(|r| r["callId"] == second)
        .expect("second verdict");
    assert_eq!(r["decision"], "allow");
    assert_eq!(r["ruleIds"], json!([rule]));
    let t = types(&ev);
    let mut open = 0;
    for x in &t {
        if x == "permissionAsked" {
            open += 1;
            assert_eq!(open, 1, "never two prompts at once");
        }
        if x == "permissionAnswered" {
            open -= 1;
        }
    }
    let (chat2, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        turn(
            &[
                call("run_shell", &json!({ "command": "echo bye" })),
                call("run_shell", &json!({ "command": "echo bye" })),
            ],
            "STOP",
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat2, always("deny")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        2,
        "b: a deny isn't remembered"
    );
}

/// T-P2.4-35: a deny names its reason in plain words, nothing runs, and the loop goes on (L2, Q14: the coder's copy reads "denied: <copy>.").
#[tokio::test]
async fn t35_deny_copy() {
    let w = World::new("t35");
    let d = start(&w, "t35", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "deny", &["git", "push"])),
    );
    std::fs::hard_link(clone.join("src/b.txt"), w.base.join("b-link.txt")).expect("hard link");
    let home = long(d.home());
    std::fs::write(home.join("config.toml"), "").expect("config");
    let rows: Vec<(&str, Value, &str, &str)> = vec![
        (
            "run_shell",
            json!({ "command": "cat .env" }),
            "secretFile",
            "secret files",
        ),
        (
            "run_shell",
            json!({ "command": format!("cat '{}'", home.join("daemon").join("token").display()) }),
            "token",
            "access token",
        ),
        (
            "read_file",
            json!({ "path": home.join("config.toml").display().to_string() }),
            "svapnaHome",
            "its own data folder",
        ),
        (
            "write_file",
            json!({ "path": ".git/hooks/pre-commit", "content": "x" }),
            "gitFolder",
            ".git folder",
        ),
        (
            "edit_file",
            json!({ "path": "src/b.txt", "oldString": "b1", "newString": "x" }),
            "hardLink",
            "hard link",
        ),
        (
            "write_file",
            json!({ "path": r"src\a.txt:ads", "content": "x" }),
            "refusedPath",
            "stream paths",
        ),
        (
            "run_shell",
            json!({ "command": "git --no-pager push" }),
            "userDeny",
            "permission rules deny this command",
        ),
    ];
    for (name, args, _, _) in &rows {
        d.tt.push(one(name, args));
    }
    d.tt.push(say("ok"));
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert!(of_type(&ev, "permissionAsked").is_empty());
    let v = verdicts(&d, &chat);
    let texts = result_texts(&d, &chat);
    for (i, (_, args, kind, words)) in rows.iter().enumerate() {
        assert_eq!(v[i]["decision"], "deny", "{args}");
        assert!(
            v[i]["reasons"]
                .as_array()
                .expect("r")
                .iter()
                .any(|r| r == kind),
            "{args}: {}",
            v[i]
        );
        assert!(
            texts[i].1.starts_with("denied: ") && texts[i].1.contains(words),
            "{args}: {}",
            texts[i].1
        );
    }
    assert!(!clone.join(".git/hooks/pre-commit").exists());
    assert_eq!(
        d.tt.model_requests().len(),
        rows.len() + 1,
        "the loop went on"
    );
}

/// T-P2.4-38: three identical denied calls in a row stop the run, whether layer 2 or the user denied them; another result between resets the count (L6, P1.4 K2, G4).
#[tokio::test]
async fn t38_denied_calls_count_for_the_breaker() {
    let w = World::new("t38");
    let d = start(&w, "t38", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let env = || one("run_shell", &json!({ "command": "cat .env" }));
    d.tt.push_all([env(), env(), env()]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let last = &ev.last().expect("end").1;
    assert_eq!(last["reason"], "repeatedToolFailure", "a: {last}");
    let rm = || one("run_shell", &json!({ "command": "rm -rf build" }));
    d.tt.push_all([rm(), rm(), rm()]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        ev.last().expect("end").1["reason"],
        "repeatedToolFailure",
        "b: user denies"
    );
    assert_eq!(of_type(&ev, "permissionAsked").len(), 3);
    let (chat2, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        env(),
        env(),
        one("read_file", &json!({ "path": "src/a.txt" })),
        env(),
        say("done"),
    ]);
    let ev = run_with(&d, &mut c, &chat2, always("deny")).await;
    assert_eq!(
        ev.last().expect("end").1["state"],
        "finished",
        "d: reset by an ok result"
    );
}
