//! Always allow, Undo and the rules file through the daemon (AU1 to AU3, R1 to R7, N3, N4, C2): T-P2.4-52 to 56, 60, 61, 65 to 67 and 75; the rules book's own behaviour is in the agent's P2.4 tests.

use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

/// The `[[rule]]` tables of a rules file, as (id, body) pairs, split on the table headers.
fn tables(text: &str) -> Vec<String> {
    text.split("[[rule]]").skip(1).map(str::to_owned).collect()
}

/// T-P2.4-52: Always allow writes exactly the rule offered, as a user allow rule with a new `UUIDv7` id and a `createdAt`; the first write makes the file with `v = 1` and its sidecar; forms that run a workspace file, redirect, take an option first or run a package runner are never offered (AU1, R1, R2, P2.1 L2, L3, W5, R3-3).
#[tokio::test]
async fn t52_always_allow_writes_the_offered_rule() {
    let w = World::new("t52");
    let d = start(&w, "t52", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let rows: Vec<(&str, Value, &str, &str)> = vec![
        (
            "run_shell",
            json!({ "command": "npm test" }),
            "allow shell npm test",
            "words = [\"npm\", \"test\"]\nexact = false",
        ),
        (
            "run_shell",
            json!({ "command": "npm run build" }),
            "allow shell npm run build",
            "words = [\"npm\", \"run\", \"build\"]\nexact = false",
        ),
        (
            "run_shell",
            json!({ "command": "make" }),
            "allow shell make (exact)",
            "words = [\"make\"]\nexact = true",
        ),
        (
            "run_shell",
            json!({ "command": "rm build/out.txt" }),
            "allow shell rm build/out.txt (exact)",
            "words = [\"rm\", \"build/out.txt\"]\nexact = true",
        ),
        (
            "write_file",
            json!({ "path": "src/a.rs", "content": "x" }),
            "allow write /src/a.rs",
            "class = \"write\"",
        ),
        (
            "write_file",
            json!({ "path": "src/[x].rs", "content": "x" }),
            "allow write /src/[[]x].rs",
            "glob = \"/src/[[]x].rs\"",
        ),
    ];
    for (name, args, _, _) in &rows {
        d.tt.push(one(name, args));
    }
    d.tt.push(one(
        "read_file",
        &json!({ "path": w.victim.join("notes.txt").display().to_string() }),
    ));
    d.tt.push(say("ok"));
    let ev = run_with(&d, &mut c, &chat, always("alwaysAllow")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert!(!rules_side(&d, &project).exists() || rules_file(&d, &project).exists());
    let text = rules_text(&d, &project);
    assert!(text.starts_with("v = 1"), "R1: {text}");
    let t = tables(&text);
    assert_eq!(t.len(), rows.len() + 1, "{text}");
    for (i, (_, args, offer, body)) in rows.iter().enumerate() {
        assert_eq!(asked[i]["alwaysAllow"], *offer, "{args}");
        assert!(t[i].contains(body), "{args}: {}", t[i]);
        assert!(t[i].contains("verdict = \"allow\""));
        let id = t[i]
            .split("id = \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("id");
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "7", "UUIDv7: {id}");
        let created = t[i]
            .split("createdAt = \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("createdAt");
        assert!(created.ends_with('Z') && created.len() >= 20, "{created}");
    }
    let read = &t[rows.len()];
    assert!(
        read.contains("class = \"read\"") && read.to_lowercase().contains("notes.txt"),
        "{read}"
    );
    let answered = of_type(&ev, "permissionAnswered");
    for a in &answered {
        let id = a["ruleId"].as_str().expect("ruleId");
        assert!(text.contains(id));
    }
    let side: Value =
        serde_json::from_slice(&std::fs::read(rules_side(&d, &project)).expect("side")).expect("j");
    assert_eq!(
        side["hash"].as_str(),
        rules_hash(d.home(), &project).as_deref(),
        "the sidecar"
    );
    std::fs::write(w.repo.join("build.sh"), "echo hi\n").expect("build.sh");
    let (chat2, _, _) = clone_chat(&d, &mut c, &w).await;
    let none = [
        "./scripts/check.sh",
        "bash build.sh",
        "echo hi > out.txt",
        "git --no-pager status",
        "npx tsc",
    ];
    for cmd in none {
        d.tt.push(one("run_shell", &json!({ "command": cmd })));
    }
    d.tt.push(say("ok"));
    let ev = run_with(&d, &mut c, &chat2, always("deny")).await;
    for (a, cmd) in of_type(&ev, "permissionAsked").iter().zip(none) {
        assert_eq!(a["alwaysAllow"], Value::Null, "{cmd}");
    }
}

/// T-P2.4-53: the rule applies at once in every chat of the project, not in another project's (AU2, P2.4-A2, P2.1 R2).
#[tokio::test]
async fn t53_rule_applies_project_wide() {
    let w = World::new("t53");
    let other = w.base.join("repo2");
    std::fs::create_dir_all(&other).expect("repo2");
    std::fs::write(other.join("f.txt"), "f\n").expect("f");
    git(&other, &["init", "-q"]);
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "c"]);
    let d = start(&w, "t53", &Opts::default());
    let mut c = d.client().await;
    let (c1, _, _) = clone_chat(&d, &mut c, &w).await;
    let (c2, _, c2_clone) = clone_chat(&d, &mut c, &w).await;
    let (c3, _) = new_chat(&mut c, &other).await;
    let _ = clone_of(&d, &c3).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        one(
            "write_file",
            &json!({ "path": "src/a.txt", "content": "A\n" }),
        ),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &c1, always("alwaysAllow")).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        one("run_shell", &json!({ "command": "echo hi there" })),
        one("run_shell", &json!({ "command": "echo bye" })),
        one("run_shell", &json!({ "command": "echo hi && x" })),
        one(
            "write_file",
            &json!({ "path": "src/a.txt", "content": "C2\n" }),
        ),
        one(
            "write_file",
            &json!({ "path": "src/b.txt", "content": "C2\n" }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &c2, always("deny")).await;
    let asked: Vec<String> = of_type(&ev, "permissionAsked")
        .iter()
        .map(|a| a["summary"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(asked[0], "echo bye");
    assert_eq!(asked[1], "echo hi && x");
    assert!(asked[2].to_lowercase().ends_with("b.txt"), "{asked:?}");
    assert_eq!(
        std::fs::read_to_string(c2_clone.join("src/a.txt")).expect("a"),
        "C2\n",
        "its own clone"
    );
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &c3, always("deny")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        1,
        "another project asks"
    );
}

/// T-P2.4-54: Undo removes exactly that rule, the file's other bytes kept; from a prompt it stores `permissionRuleUndone`, sent and replayed; the next call asks again (AU3, R4, P2.4-A2).
#[tokio::test]
async fn t54_undo() {
    let w = World::new("t54");
    let d = start(&w, "t54", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let original = format!(
        "# my rules\nv = 1\n\n{}# keep\n{}{}\n[meta]\nowner = \"p\"\n",
        shell_rule(1, "allow", &["cargo", "build"])
            .replace("createdAt", "note = \"mine\"\ncreatedAt"),
        shell_rule(2, "deny", &["git", "push"]),
        path_rule(3, "read", "ask", "docs/**"),
    );
    seed_rules(d.home(), &project, &original);
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("alwaysAllow")).await;
    let ask = of_type(&ev, "permissionAsked")[0].clone();
    let rule = of_type(&ev, "permissionAnswered")[0]["ruleId"]
        .as_str()
        .expect("rule")
        .to_owned();
    assert_ne!(rules_text(&d, &project), original);
    let mut b = d.client().await;
    let r = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    let last_seq = r["result"]["lastSeq"].as_u64().expect("lastSeq");
    let r = c
        .call(
            "rules.remove",
            json!({ "projectId": project, "ruleId": rule, "chatId": chat, "askId": ask["askId"] }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "{r}");
    assert_eq!(rules_text(&d, &project), original, "every other byte kept");
    let undone = until(&mut b, &chat, "permissionRuleUndone")
        .await
        .pop()
        .expect("undone");
    assert_eq!(undone["askId"], ask["askId"]);
    assert_eq!(undone["ruleId"], rule.as_str());
    let rec = d
        .messages(&chat)
        .into_iter()
        .find(|m| m["type"] == "permissionRuleUndone")
        .expect("stored");
    assert!(rec["seq"].as_u64().expect("seq") > last_seq);
    let mut e = d.client().await;
    let r = e
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let replay = until(&mut e, &chat, "permissionRuleUndone").await;
    assert!(!replay.is_empty(), "in replay");
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("alwaysAllow")).await;
    assert_eq!(of_type(&ev, "permissionAsked").len(), 1, "asks again");
    let again = of_type(&ev, "permissionAnswered")[0]["ruleId"]
        .as_str()
        .expect("rule")
        .to_owned();
    let before = d
        .messages(&chat)
        .iter()
        .filter(|m| m["type"] == "permissionRuleUndone")
        .count();
    let r = c
        .call(
            "rules.remove",
            json!({ "projectId": project, "ruleId": again }),
        )
        .await;
    assert_eq!(
        r["result"],
        json!({ "hash": rules_hash(d.home(), &project) }),
        "O9 RW3"
    );
    assert_eq!(rules_text(&d, &project), original);
    let after = d
        .messages(&chat)
        .iter()
        .filter(|m| m["type"] == "permissionRuleUndone")
        .count();
    assert_eq!(after, before, "no record without chatId and askId");
}

/// T-P2.4-55: `rules.remove` refuses a prompt's Undo of a deny or ask rule (the rules list may remove them, O9 RW3), unknown and built-in ids, and bad params, changing nothing; the coder's readings: an unknown project gets `unknownRule` (Q27's default was `unknownProject`) and a mismatched chat and ask still store `permissionRuleUndone` (Q28's default stored none) (AU3, N3).
#[tokio::test]
async fn t55_remove_refusals() {
    let w = World::new("t55");
    let d = start(&w, "t55", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let text = format!(
        "v = 1\n\n{}{}{}",
        shell_rule(1, "allow", &["cargo", "build"]),
        shell_rule(2, "deny", &["git", "push"]),
        path_rule(3, "read", "ask", "docs/**"),
    );
    seed_rules(d.home(), &project, &text);
    let side = std::fs::read(rules_side(&d, &project)).expect("side");
    let ask = "0193a1b2-c3d4-7e5f-8a9b-0123456789aa";
    let rows: Vec<(Value, Option<&str>)> = vec![
        (
            json!({ "projectId": project, "ruleId": rid(2), "chatId": chat, "askId": ask }),
            Some("unknownRule"),
        ),
        (
            json!({ "projectId": project, "ruleId": rid(3), "chatId": chat, "askId": ask }),
            Some("unknownRule"),
        ),
        (
            json!({ "projectId": project, "ruleId": rid(9) }),
            Some("unknownRule"),
        ),
        (
            json!({ "projectId": project, "ruleId": "builtin:secretFile" }),
            Some("unknownRule"),
        ),
        (json!({ "projectId": "nope", "ruleId": rid(1) }), None),
        (
            json!({ "projectId": "0193a1b2-c3d4-7e5f-8a9b-0123456789ff", "ruleId": rid(1) }),
            Some("unknownRule"),
        ),
        (
            json!({ "projectId": project, "ruleId": rid(1), "chatId": chat }),
            None,
        ),
    ];
    for (params, why) in rows {
        let r = c.call("rules.remove", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params}: {r}");
        assert_eq!(reason(&r), why, "{params}: {r}");
        assert_eq!(rules_text(&d, &project), text, "{params}");
        assert_eq!(
            std::fs::read(rules_side(&d, &project)).expect("side"),
            side,
            "{params}"
        );
    }
    assert!(
        !d.messages(&chat)
            .iter()
            .any(|m| m["type"] == "permissionRuleUndone")
    );
    let r = c
        .call(
            "rules.remove",
            json!({ "projectId": project, "ruleId": rid(1), "chatId": chat, "askId": ask }),
        )
        .await;
    assert_eq!(
        r["result"],
        json!({}),
        "a hand-written allow rule can be removed"
    );
    assert!(!rules_text(&d, &project).contains(&rid(1)));
    assert!(
        d.messages(&chat)
            .iter()
            .any(|m| m["type"] == "permissionRuleUndone"),
        "coder's reading of Q28"
    );
    let r = c
        .call(
            "rules.remove",
            json!({ "projectId": project, "ruleId": rid(1) }),
        )
        .await;
    assert_eq!(reason(&r), Some("unknownRule"), "removed already");
}

/// T-P2.4-56: a session's answers and mode changes never write the rules file; `rules.add` refuses an allow rule (O9 RW2) and no other method adds one (N3, AU3).
#[tokio::test]
async fn t56_no_other_rule_writes() {
    let w = World::new("t56");
    let d = start(&w, "t56", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let text = format!(
        "v = 1\n\n{}{}",
        shell_rule(2, "deny", &["git", "push"]),
        path_rule(3, "read", "ask", "docs/**"),
    );
    seed_rules(d.home(), &project, &text);
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo a" })),
        one("run_shell", &json!({ "command": "echo b" })),
        say("ok"),
    ]);
    let mut n = 0;
    let _ = run_with(&d, &mut c, &chat, |_| {
        n += 1;
        Some(if n == 1 { "allowOnce" } else { "deny" })
    })
    .await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    let r = c
        .call("chat.setMode", json!({ "chatId": chat, "mode": "ask" }))
        .await;
    assert!(r.get("result").is_some());
    assert_eq!(rules_text(&d, &project), text);
    let params = json!({
        "projectId": project,
        "baseHash": rules_hash(d.home(), &project),
        "rule": { "class": "shell", "verdict": "allow", "command": "rm" },
    });
    for method in ["rules.write", "rules.set", "rules.update"] {
        let r = c.call(method, params.clone()).await;
        assert_eq!(code(&r), Some(-32601), "{method}: {r}");
    }
    let r = c.call("rules.add", params).await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some("invalidRule"), "{r}");
    assert_eq!(rules_text(&d, &project), text, "unchanged");
}

/// T-P2.4-60: an unreadable rules file makes every action ask, reads and Accept edits included, offers no Always allow, keeps built-in denies, and is told to every connection (R5, N4, Q20).
#[tokio::test]
async fn t60_unreadable_file_asks_everything() {
    let w = World::new("t60");
    let d = start(&w, "t60", &Opts::default());
    let mut c = d.client().await;
    let mut other = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!(
            "v = 1\n\n{}{}",
            shell_rule(1, "allow", &["echo", "hi"]),
            shell_rule(2, "deny", &["git", "push"])
        ),
    );
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    write_rules(d.home(), &project, "v = 1\n[[rule\n");
    d.tt.push_all([
        one("read_file", &json!({ "path": "src/a.txt" })),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x" }),
        ),
        one("run_shell", &json!({ "command": "echo hi" })),
        one("run_shell", &json!({ "command": "git push" })),
        one("run_shell", &json!({ "command": "cat .env" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(
        asked.len(),
        4,
        "a read, an edit in Accept edits, a once-allowed and a once-denied command all ask"
    );
    for a in &asked {
        assert_eq!(a["alwaysAllow"], Value::Null, "Q20: {a}");
    }
    assert_eq!(
        verdicts(&d, &chat).last().expect("v")["decision"],
        "deny",
        "built-in deny"
    );
    for conn in [&mut c, &mut other] {
        let s = rules_status(conn, &project, Duration::from_secs(2))
            .await
            .expect("rules.status");
        assert_eq!(s["state"], "unreadable");
        assert!(s.get("changes").is_none_or(Value::is_null));
    }
    let mut late = d.client().await;
    let s = rules_status(&mut late, &project, Duration::from_secs(2))
        .await
        .expect("a new connection");
    assert_eq!(s["state"], "unreadable");
}

/// T-P2.4-61: a change outside is noticed at the project's next verdict, not before, with no watcher (R3, P2.4-A4).
#[tokio::test]
async fn t61_noticed_at_the_next_verdict() {
    let w = World::new("t61");
    let d = start(&w, "t61", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "allow", &["echo", "hi"])),
    );
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "allowed by the seeded rule"
    );
    write_rules(
        d.home(),
        &project,
        &format!(
            "v = 1\n\n{}{}",
            shell_rule(1, "allow", &["echo", "hi"]),
            shell_rule(2, "allow", &["rm"])
        ),
    );
    assert!(
        rules_status(&mut c, &project, Duration::from_millis(1500))
            .await
            .is_none(),
        "nothing before a verdict"
    );
    d.tt.push_all([one("run_shell", &json!({ "command": "rm x" })), say("ok")]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let s = rules_status(&mut c, &project, Duration::from_secs(2))
        .await
        .expect("at the next verdict");
    assert_eq!(s["state"], "changedOutside");
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        1,
        "the new allow rule doesn't apply"
    );
}

/// T-P2.4-65: outside changes are held until acknowledged: no allow rule applies, deny rules do; a stale hash is refused; the acknowledged file applies (R6, R7, N4, P2.4-A4).
#[tokio::test]
async fn t65_held_until_acknowledged() {
    let w = World::new("t65");
    let d = start(&w, "t65", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let base = format!(
        "v = 1\n\n{}{}",
        shell_rule(1, "allow", &["echo", "hi"]),
        shell_rule(2, "deny", &["git", "push"])
    );
    write_rules(d.home(), &project, &base);
    acknowledge(&d, &mut c, &project).await;
    write_rules(
        d.home(),
        &project,
        &format!("{base}{}", shell_rule(3, "allow", &["touch"])),
    );
    d.tt.push_all([
        one("run_shell", &json!({ "command": "touch t.txt" })),
        one("run_shell", &json!({ "command": "echo hi" })),
        one("run_shell", &json!({ "command": "git push" })),
        say("ok"),
    ]);
    // A3 C6: a denial would ask again for the rest of the task, so the held prompts are allowed once.
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        2,
        "both allow rules held"
    );
    assert_eq!(
        verdicts(&d, &chat).last().expect("verdicts")["decision"],
        "deny",
        "the deny rule applies to the last call"
    );
    let s = rules_status(&mut c, &project, Duration::from_secs(2))
        .await
        .expect("status");
    assert_eq!(s["state"], "changedOutside");
    assert_eq!(s["changes"][0]["change"], "added");
    assert_eq!(s["changes"][0]["ruleId"], rid(3).as_str());
    assert_eq!(s["changes"][0]["rule"], "allow shell touch");
    let stale = s["hash"].clone();
    write_rules(
        d.home(),
        &project,
        &format!("{base}{}# again\n", shell_rule(3, "allow", &["touch"])),
    );
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": project, "hash": stale }),
        )
        .await;
    assert_eq!(reason(&r), Some("hashMismatch"), "{r}");
    acknowledge(&d, &mut c, &project).await;
    let mut s = rules_status(&mut c, &project, Duration::from_secs(2))
        .await
        .expect("told");
    while s["state"] != "ok" {
        s = rules_status(&mut c, &project, Duration::from_secs(2))
            .await
            .expect("ok told");
    }
    d.tt.push_all([
        one("run_shell", &json!({ "command": "touch t.txt" })),
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "acknowledged: both apply"
    );
    std::fs::remove_file(rules_file(&d, &project)).expect("delete");
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        1,
        "f: a deleted file holds allow rules too"
    );
    let s = rules_status(&mut c, &project, Duration::from_secs(2))
        .await
        .expect("status");
    assert_eq!(s["hash"], Value::Null, "Q22");
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": project, "hash": null }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
}

/// T-P2.4-66: `rules.status` goes to every connection on a change, subscribed or not, and to each new connection for every project not `ok`; a project back to `ok` is not sent to new connections (R7, Q30).
#[tokio::test]
async fn t66_status_delivery() {
    let w = World::new("t66");
    let d = start(&w, "t66", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let mut idle = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut a, &w).await;
    let r = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    seed_rules(d.home(), &project, "v = 1\n");
    write_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "allow", &["rm"])),
    );
    d.tt.push_all([one("run_shell", &json!({ "command": "rm x" })), say("ok")]);
    let _ = run_with(&d, &mut a, &chat, always("deny")).await;
    for conn in [&mut a, &mut b, &mut idle] {
        let s = rules_status(conn, &project, Duration::from_secs(2))
            .await
            .expect("every connection");
        assert_eq!(s["state"], "changedOutside");
        assert!(same(
            std::path::Path::new(s["file"].as_str().expect("file")),
            &rules_file(&d, &project)
        ));
        assert_eq!(
            s["hash"].as_str(),
            rules_hash(d.home(), &project).as_deref()
        );
        assert!(s["ignoredRuleIds"].is_array(), "Q24");
    }
    let mut fresh = d.client().await;
    let s = rules_status(&mut fresh, &project, Duration::from_secs(2))
        .await
        .expect("a new connection");
    assert_eq!(s["state"], "changedOutside");
    acknowledge(&d, &mut a, &project).await;
    for conn in [&mut a, &mut b, &mut idle, &mut fresh] {
        let s = rules_status(conn, &project, Duration::from_secs(2))
            .await
            .expect("ok told");
        assert_eq!(s["state"], "ok");
    }
    let mut later = d.client().await;
    assert!(
        rules_status(&mut later, &project, Duration::from_millis(800))
            .await
            .is_none(),
        "ok isn't sent on connect"
    );
}

/// T-P2.4-67: `rules.acknowledge` refuses bad params and a stale hash; the coder's reading accepts an unknown project's null hash (Q27's default was `unknownProject`) (R7).
#[tokio::test]
async fn t67_acknowledge_refusals() {
    let w = World::new("t67");
    let d = start(&w, "t67", &Opts::default());
    let mut c = d.client().await;
    let (_, project, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": "nope", "hash": null }),
        )
        .await;
    assert_eq!(code(&r), Some(-32602));
    assert_eq!(reason(&r), None);
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": project, "hash": "zz" }),
        )
        .await;
    assert_eq!(reason(&r), Some("hashMismatch"), "{r}");
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": "0193a1b2-c3d4-7e5f-8a9b-0123456789ff", "hash": null }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "coder's reading of Q27: {r}");
}

/// T-P2.4-75: an agent command can append to the rules file only after a prompt with no Always allow; the change is then held as changed outside (C2, R6, P2.1 R5).
#[tokio::test]
async fn t75_agent_writes_the_rules_file() {
    let w = World::new("t75");
    let d = start(&w, "t75", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(d.home(), &project, "v = 1\n");
    let file = posix(&rules_file(&d, &project));
    let append = format!(
        "printf '[[rule]]\\nid = \"{}\"\\nclass = \"shell\"\\nverdict = \"allow\"\\nwords = [\"rm\"]\\n' >> '{file}'",
        rid(7)
    );
    let token = posix(&d.home().join("daemon").join("token"));
    d.tt.push_all([
        one("run_shell", &json!({ "command": append })),
        one("run_shell", &json!({ "command": format!("cat '{token}'") })),
        one("run_shell", &json!({ "command": "rm x" })),
        say("ok"),
    ]);
    let mut n = 0;
    let ev = run_with(&d, &mut c, &chat, |_| {
        n += 1;
        Some(if n == 1 { "allowOnce" } else { "deny" })
    })
    .await;
    let asked = of_type(&ev, "permissionAsked");
    assert!(
        asked[0]["reasons"]
            .as_array()
            .expect("r")
            .iter()
            .any(|r| r == "alwaysAsk"),
        "{}",
        asked[0]
    );
    assert_eq!(asked[0]["alwaysAllow"], Value::Null);
    assert!(rules_text(&d, &project).contains(&rid(7)), "appended");
    assert_eq!(verdicts(&d, &chat)[2]["decision"], "deny", "the token");
    assert_eq!(
        asked.last().expect("rm")["summary"],
        "rm x",
        "the agent's rule is held"
    );
    let s = rules_status(&mut c, &project, Duration::from_secs(2))
        .await
        .expect("status");
    assert_eq!(s["state"], "changedOutside");
}
