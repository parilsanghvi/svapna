//! What the agent can and can't do to the config, and chats in every mode (W1, Y3, N1, N6, P3, R1, R3): T-O1-04, 43, 64, 84, 89 and 91.

use serde_json::{Value, json};

use crate::h::*;

/// T-O1-43 (W1, P2.4 C1, C2, N1): a process in the agent's job that tries to `set` the config is refused before anything is read.
#[tokio::test]
async fn t43_agent_process_cannot_set() {
    let l = L::new("t43");
    let mut c = l.d.client().await;
    let (chat, p, _) = clone_chat(&l.d, &mut c, &l.w).await;
    l.acked(&mut c, &p, SMALL).await;
    settle(&mut c, &p, &l.hash(&p)).await;
    let before = l.files(&p);
    let set = json!({
        "jsonrpc": "2.0", "id": 2, "method": "projectConfig.set",
        "params": { "projectId": p, "baseHash": l.hash(&p), "config": values(&full()) },
    });
    let probe = Probe::new(&l.w, &l.d, "set", &[hello_frame(), set]);
    l.d.tt.push_all([
        one("run_shell", &json!({ "command": probe.command() })),
        say("ok"),
    ]);
    let _ = run_with(&l.d, &mut c, &chat, |_| Some("allowOnce")).await;
    let out = probe.output();
    let first = out
        .lines()
        .find_map(|line| line.strip_prefix("FIRST "))
        .unwrap_or_else(|| panic!("the probe never connected: {out}"));
    let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(first["error"]["code"], -32004, "{out}");
    assert!(first["id"].is_null(), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    assert_eq!(l.files(&p), before);
    assert_eq!(statuses(&mut c, &p, 0).await, Vec::<Value>::new());
}

/// T-O1-43 (W1): outside tests, only the `projectConfig.set` handler calls the config's writer, and only the book names the two files.
#[test]
fn t43_one_writer() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut callers = Vec::new();
    let mut paths = Vec::new();
    let mut stack: Vec<std::path::PathBuf> = std::fs::read_dir(&crates)
        .expect("crates")
        .flatten()
        .map(|e| e.path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("read").flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let name = path
                .strip_prefix(&crates)
                .expect("below crates")
                .to_string_lossy()
                .replace('\\', "/");
            if text.contains("book.set(") || text.contains("project_configs.set(") {
                callers.push(name.clone());
            }
            if text.contains("project_config_path(") || text.contains("project_config_state_path(")
            {
                paths.push(name);
            }
        }
    }
    paths.sort();
    assert_eq!(callers, ["daemon/src/project_config.rs"]);
    assert_eq!(
        paths,
        ["agent/src/project_config.rs", "store/src/layout.rs"]
    );
}

/// T-O1-84 (Y3, S2, H4, N1): a write the user allowed, by a file tool or a command that doesn't name the file, is held until acknowledged.
#[tokio::test]
async fn t84_allowed_write_is_held() {
    let l = L::new("t84");
    let mut c = l.d.client().await;
    let (chat, p, clone) = clone_chat(&l.d, &mut c, &l.w).await;
    let nine = SMALL.replace("gateRetries = 3", "gateRetries = 9");
    let target = l.cfg(&p).display().to_string();
    std::fs::write(clone.join("new.toml"), &nine).expect("new.toml");
    std::fs::write(clone.join("p.txt"), posix(&l.cfg(&p))).expect("p.txt");
    for call in [
        one("write_file", &json!({ "path": target, "content": nine })),
        one(
            "run_shell",
            &json!({ "command": "cp new.toml \"$(cat p.txt)\"" }),
        ),
    ] {
        l.acked(&mut c, &p, SMALL).await;
        settle(&mut c, &p, &l.hash(&p)).await;
        l.d.tt.push_all([call, say("ok")]);
        let ask = send_to_prompt(&l.d, &mut c, &chat, "permissionAsked").await;
        assert_eq!(std::fs::read(l.cfg(&p)).expect("config"), SMALL.as_bytes());
        let r = answer(&mut c, &chat, &ask, "allowOnce").await;
        assert!(r.get("result").is_some(), "{r}");
        let events = l.d.collect(&mut c, &chat).await;
        assert_eq!(
            std::fs::read_to_string(l.cfg(&p)).expect("config"),
            nine,
            "{events:#?}"
        );
        let got = get(&mut c, &p).await["status"].clone();
        assert_eq!(got["state"], "changedOutside");
        assert_eq!(
            got["changes"],
            json!([{ "field": "gateRetries", "change": "changed", "before": "3", "after": "9" }])
        );
        let told = statuses(&mut c, &p, 1).await;
        assert_eq!(told[0], got);
        let r = set(&mut c, &p, &l.hash(&p), &values(&small())).await;
        refused(&r, &json!({ "reason": "configHeld" }));
        ack_ok(&mut c, &p, &l.hash(&p)).await;
        let r = set(&mut c, &p, &l.hash(&p), &values(&small())).await;
        assert!(r.get("result").is_some(), "{r}");
        l.d.wait_idle(&chat).await;
    }
}

/// T-O1-04, 89, 91 (C1, N6, R1, R3): config files in the repo are never read, the repo and the clone stay as they were, the chat gains only O3 W3's edit facts for its open task, and only the two files per project are new under svapna home.
#[tokio::test]
async fn t89_nothing_else_is_written() {
    let l = L::new("t89");
    let mut c = l.d.client().await;
    let (chat, p, clone) = clone_chat(&l.d, &mut c, &l.w).await;
    l.d.tt.push(crate::support::cut_off("hello"));
    let _ = l.d.run(&mut c, &chat, "hi").await;
    l.d.wait_idle(&chat).await;
    let p2 = l.project();
    let home = |l: &L| -> Vec<_> {
        snap(l.d.still_home())
            .into_iter()
            .filter(|(path, _)| {
                let rel = path.strip_prefix(l.d.home()).expect("below home");
                !rel.starts_with("daemon") && !rel.starts_with("logs")
            })
            .filter(|(path, _)| !path.to_string_lossy().contains(".config."))
            .filter(|(path, _)| !path.ends_with("tasks.jsonl"))
            .collect()
    };
    let tasks = l.d.tasks(&chat);
    let before = (snap(&l.w.repo), snap(&clone), home(&l));
    assert_eq!(get(&mut c, &p).await["config"]["gateRetries"], 2);
    let r = set(&mut c, &p, &Value::Null, &values(&small())).await;
    assert!(r.get("result").is_some(), "{r}");
    l.put(&p, FULL);
    assert_eq!(get(&mut c, &p).await["config"]["gateRetries"], 2);
    ack_ok(&mut c, &p, &l.hash(&p)).await;
    std::fs::remove_file(l.cfg(&p)).expect("delete");
    ack_ok(&mut c, &p, &Value::Null).await;
    for id in [&p, &p2] {
        let r = set(&mut c, id, &Value::Null, &values(&small())).await;
        assert!(r.get("result").is_some(), "{r}");
    }
    let after = (snap(&l.w.repo), snap(&clone), home(&l));
    assert_eq!(after.0, before.0, "the repo");
    assert_eq!(after.1, before.1, "the clone");
    assert_eq!(after.2, before.2, "svapna home");
    let facts = l.d.tasks(&chat);
    assert_eq!(facts[..tasks.len()], tasks);
    let mut facts: Vec<_> = facts[tasks.len()..]
        .iter()
        .map(|r| (r["type"].clone(), r["taskId"].clone(), r["edit"].clone()))
        .collect();
    // W3 may store each outside edit or only the first: both tell the guard the same.
    facts.dedup();
    let fact = |edit: &str| {
        (
            json!("configEdited"),
            tasks[0]["taskId"].clone(),
            json!(edit),
        )
    };
    let want = ["inApp", "outside", "inApp"].map(fact);
    assert_eq!(facts, want, "O3 W3");
    let mut configs: Vec<String> = std::fs::read_dir(l.projects())
        .expect("projects")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".config."))
        .collect();
    configs.sort();
    let mut want: Vec<String> = [&p, &p2]
        .into_iter()
        .flat_map(|id| {
            [
                format!("{id}.config.state.json"),
                format!("{id}.config.toml"),
            ]
        })
        .collect();
    want.sort();
    assert_eq!(configs, want);
}

/// T-O1-64 (P3): an acknowledge works in every mode, also while a tool call waits for the user.
#[tokio::test]
async fn t64_acknowledge_in_any_mode() {
    let l = L::new("t64");
    let mut c = l.d.client().await;
    let (chat, p, _) = clone_chat(&l.d, &mut c, &l.w).await;
    let r = c
        .call(
            "autoNotice.acknowledge",
            json!({ "projectId": p, "version": svapna_protocol::AUTO_NOTICE_VERSION }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "{r}");
    for (i, mode) in ["auto", "acceptEdits", "ask"].into_iter().enumerate() {
        let r = c
            .call("chat.setMode", json!({ "chatId": chat, "mode": mode }))
            .await;
        assert_eq!(r["result"], json!({}), "{mode}: {r}");
        l.put(&p, format!("{FULL}# {i}\n"));
        ack_ok(&mut c, &p, &l.hash(&p)).await;
        assert_eq!(get(&mut c, &p).await["status"]["state"], "ok", "{mode}");
    }
    l.d.tt
        .push_all([one("run_shell", &json!({ "command": "echo x" })), say("ok")]);
    let ask = send_to_prompt(&l.d, &mut c, &chat, "permissionAsked").await;
    l.put(&p, SMALL);
    ack_ok(&mut c, &p, &l.hash(&p)).await;
    assert_eq!(get(&mut c, &p).await["status"]["state"], "ok");
    let r = answer(&mut c, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = l.d.collect(&mut c, &chat).await;
}
