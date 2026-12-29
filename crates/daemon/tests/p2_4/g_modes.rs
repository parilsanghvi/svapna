//! Modes (M1 to M4): T-P2.4-76 to 79.

use serde_json::{Value, json};

use crate::h::*;

fn info(list: &Value, chat: &str) -> Value {
    list["result"]["chats"]
        .as_array()
        .expect("chats")
        .iter()
        .find(|x| x["chatId"] == chat)
        .cloned()
        .expect("chat")
}

/// T-P2.4-76: a new chat starts in Ask; `chat.setMode` stores `modeChanged` with its own seq, sent, replayed and returned by `chat.get`; the mode survives a restart; the coder stores a record for the same mode again (Q38's default stored none) (M1, M2, P2.4-A14, P1.5 M3).
#[tokio::test]
async fn t76_mode_stored() {
    let w = World::new("t76");
    let d = start(&w, "t76", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(info(&list, &chat)["mode"], "ask", "M1");
    let mut b = d.client().await;
    let r = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "Q38");
    let ev = until(&mut b, &chat, "modeChanged").await;
    assert_eq!(ev.last().expect("e")["mode"], "acceptEdits");
    let rec = d
        .messages(&chat)
        .into_iter()
        .find(|m| m["type"] == "modeChanged")
        .expect("stored");
    assert!(rec["seq"].as_u64().is_some());
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(info(&list, &chat)["mode"], "acceptEdits");
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    assert_eq!(got["result"]["mode"], "acceptEdits");
    let d = restart(&w, d, &Opts::default()).await;
    let mut c = d.client().await;
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(
        info(&list, &chat)["mode"],
        "acceptEdits",
        "from the records after a restart"
    );
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    let n = d
        .messages(&chat)
        .iter()
        .filter(|m| m["type"] == "modeChanged")
        .count();
    assert_eq!(
        n, 2,
        "coder's reading of Q38: the same mode is stored again"
    );
}

/// T-P2.4-77: `chat.setMode` refuses an unknown chat, a malformed id and any mode but `ask` and `acceptEdits`, storing nothing; it works on idle, running, stopped and waiting chats (M2, P2.1 T4).
#[tokio::test]
async fn t77_set_mode_refusals() {
    let w = World::new("t77");
    let d = start(&w, "t77", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": "0193a1b2-c3d4-7e5f-8a9b-0123456789ff", "mode": "ask" }),
        )
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let r = c
        .call("chat.setMode", json!({ "chatId": "x", "mode": "ask" }))
        .await;
    assert_eq!((code(&r), reason(&r)), (Some(-32602), None));
    let r = c
        .call("chat.setMode", json!({ "chatId": chat, "mode": "auto" }))
        .await;
    assert_eq!(
        (code(&r), reason(&r)),
        (Some(-32602), Some("noticeNotAcknowledged")),
        "A3 M7: auto is a mode now, refused until the notice is acknowledged"
    );
    for mode in [json!("plan"), json!("Ask"), json!(""), Value::Null] {
        let r = c
            .call("chat.setMode", json!({ "chatId": chat, "mode": mode }))
            .await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{mode}");
    }
    let r = c.call("chat.setMode", json!({ "chatId": chat })).await;
    assert_eq!(code(&r), Some(-32602));
    assert!(!d.messages(&chat).iter().any(|m| m["type"] == "modeChanged"));
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some(), "while waiting: {r}");
    let r = answer(&mut c, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    let r = c
        .call("chat.setMode", json!({ "chatId": chat, "mode": "ask" }))
        .await;
    assert!(r.get("result").is_some(), "idle: {r}");
}

/// T-P2.4-78: a mode change mid-run applies to the next verdict; a waiting prompt is not judged again until it is answered, then with the mode current then (M2, M4, A3, P2.4-A14).
#[tokio::test]
async fn t78_mode_change_mid_run() {
    let w = World::new("t78");
    let d = start(&w, "t78", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        turn(
            &[
                call(
                    "edit_file",
                    &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
                ),
                call(
                    "edit_file",
                    &json!({ "path": "src/b.txt", "oldString": "b1", "newString": "B1" }),
                ),
            ],
            "STOP",
        ),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let before = verdicts(&d, &chat).len();
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(
        verdicts(&d, &chat).len(),
        before,
        "M4: not judged again on the mode change"
    );
    assert_eq!(
        std::fs::read_to_string(clone.join("src/a.txt")).expect("a"),
        "a1\na2\na3\n",
        "not run by itself"
    );
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some());
    let ev = d.collect(&mut c, &chat).await;
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "the second edit runs with no prompt"
    );
    let v = verdicts(&d, &chat);
    assert_eq!(
        v[before]["decision"], "allow",
        "the answer's re-judge in Accept edits: {}",
        v[before]
    );
    assert!(
        v[before]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == "acceptEdits")
    );
    assert_eq!(
        std::fs::read_to_string(clone.join("src/b.txt")).expect("b"),
        "B1\nb2\n"
    );
}

/// T-P2.4-79: what Accept edits allows: edits and writes inside the workspace only; svapna home, a user ask rule, shell commands, redirects, outside paths still ask; denies stay (M3, P2.4-A6, P2.1 E3, W8).
#[tokio::test]
async fn t79_accept_edits_matrix() {
    let w = World::new("t79");
    let d = start(&w, "t79", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", path_rule(1, "write", "ask", "src/locked/**")),
    );
    std::fs::create_dir_all(clone.join("src/locked")).expect("locked");
    std::fs::write(clone.join("src/locked/x.txt"), "x1\n").expect("x");
    std::fs::write(w.base.join("hl-src.txt"), "h1\n").expect("h");
    std::fs::hard_link(w.base.join("hl-src.txt"), clone.join("hl.txt")).expect("hard link");
    let home_file = long(d.home()).join("notes.txt").display().to_string();
    let rows: Vec<(&str, Value, &str, &str)> = vec![
        (
            "edit_file",
            json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
            "ask",
            "allow",
        ),
        (
            "write_file",
            json!({ "path": "src/new.txt", "content": "n" }),
            "ask",
            "allow",
        ),
        (
            "write_file",
            json!({ "path": home_file, "content": "n" }),
            "ask",
            "ask",
        ),
        (
            "edit_file",
            json!({ "path": "src/locked/x.txt", "oldString": "x1", "newString": "X" }),
            "ask",
            "ask",
        ),
        ("run_shell", json!({ "command": "npm test" }), "ask", "ask"),
        (
            "run_shell",
            json!({ "command": "echo x > src/a.txt" }),
            "ask",
            "ask",
        ),
        (
            "write_file",
            json!({ "path": w.victim.join("x.txt").display().to_string(), "content": "n" }),
            "ask",
            "ask",
        ),
        (
            "write_file",
            json!({ "path": ".git/config", "content": "n" }),
            "deny",
            "deny",
        ),
        (
            "write_file",
            json!({ "path": ".env", "content": "n" }),
            "deny",
            "deny",
        ),
        (
            "edit_file",
            json!({ "path": "hl.txt", "oldString": "h1", "newString": "x" }),
            "deny",
            "deny",
        ),
        (
            "read_file",
            json!({ "path": w.victim.join("v.txt").display().to_string() }),
            "ask",
            "ask",
        ),
        (
            "read_file",
            json!({ "path": "src/b.txt" }),
            "allow",
            "allow",
        ),
    ];
    for mode in ["ask", "acceptEdits"] {
        let (chat, _, _) = if mode == "ask" {
            (chat.clone(), project.clone(), clone.clone())
        } else {
            let made = clone_chat(&d, &mut c, &w).await;
            let r = c
                .call(
                    "chat.setMode",
                    json!({ "chatId": made.0, "mode": "acceptEdits" }),
                )
                .await;
            assert!(r.get("result").is_some());
            std::fs::create_dir_all(made.2.join("src/locked")).expect("locked");
            std::fs::write(made.2.join("src/locked/x.txt"), "x1\n").expect("x");
            std::fs::hard_link(w.base.join("hl-src.txt"), made.2.join("hl.txt"))
                .expect("hard link");
            made
        };
        for (name, args, _, _) in &rows {
            d.tt.push(one(name, args));
        }
        d.tt.push(say("ok"));
        let _ = run_with(&d, &mut c, &chat, always("deny")).await;
        let v = verdicts(&d, &chat);
        for (i, (_, args, in_ask, in_accept)) in rows.iter().enumerate() {
            let want = if mode == "ask" { in_ask } else { in_accept };
            assert_eq!(v[i]["decision"], *want, "{mode}: {args}: {}", v[i]);
        }
    }
}
