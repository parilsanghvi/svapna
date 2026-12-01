//! The read tools on the permission engine (T5, L4): T-P2.4-23 to 28.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

/// T-P2.4-23: reads see the clone, relative paths start at the start folder, and the checkout is outside (T5, P2.2 T2, T3).
#[tokio::test]
async fn t23_reads_in_the_clone() {
    let w = World::new("t23");
    let d = start(&w, "t23", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    std::fs::write(clone.join("src/a.txt"), "CLONE-ONLY-77\n").expect("w");
    std::fs::write(clone.join("only-in-clone.txt"), "x\n").expect("w");
    d.tt.push_all([
        one("read_file", &json!({ "path": "src/a.txt" })),
        one("list", &json!({})),
        one("search", &json!({ "pattern": "CLONE-ONLY" })),
        one(
            "read_file",
            &json!({ "path": w.repo.join("src").join("a.txt").display().to_string() }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let texts = result_texts(&d, &chat);
    assert!(texts[0].1.contains("CLONE-ONLY-77"), "{}", texts[0].1);
    assert!(texts[1].1.contains("only-in-clone.txt"), "{}", texts[1].1);
    assert!(texts[2].1.contains("CLONE-ONLY-77"));
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked.len(), 1, "only the checkout path asks");
    assert_eq!(asked[0]["reasons"], json!(["outsideWorkspace"]));
    assert!(
        texts[3].1.contains("a1"),
        "allowed once: the checkout's text: {}",
        texts[3].1
    );
    let (sub, _) = new_chat(&mut c, &w.repo.join("src")).await;
    let _ = clone_of(&d, &sub).await;
    d.tt.push_all([one("read_file", &json!({ "path": "b.txt" })), say("ok")]);
    let _ = run_with(&d, &mut c, &sub, always("deny")).await;
    assert!(
        result_texts(&d, &sub)[0].1.contains("b1"),
        "from the start folder"
    );
}

/// T-P2.4-24: a read outside asks; deny, allow once, ask again, Always allow writes a single-file rule, then no prompt; a sibling still asks (T5, AU1, P2.1 L3).
#[tokio::test]
async fn t24_outside_read_asks() {
    let w = World::new("t24");
    let d = start(&w, "t24", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    let notes = w.victim.join("notes.txt").display().to_string();
    let other = w.victim.join("other.txt").display().to_string();
    for _ in 0..4 {
        d.tt.push(one("read_file", &json!({ "path": notes })));
    }
    d.tt.push_all([one("read_file", &json!({ "path": other })), say("ok")]);
    let mut asked = Vec::new();
    let answers = ["deny", "allowOnce", "alwaysAllow", "deny"];
    let _ = run_with(&d, &mut c, &chat, |e| {
        asked.push(e.clone());
        answers.get(asked.len() - 1).copied()
    })
    .await;
    assert_eq!(
        asked.len(),
        4,
        "the fourth read of notes.txt runs without a prompt"
    );
    assert_eq!(asked[0]["tool"], "read_file");
    assert!(same(
        Path::new(asked[0]["summary"].as_str().expect("s")),
        &w.victim.join("notes.txt")
    ));
    assert_eq!(asked[0]["reasons"], json!(["outsideWorkspace"]));
    let offer = asked[0]["alwaysAllow"]
        .as_str()
        .expect("offered")
        .to_owned();
    assert!(
        offer.starts_with("allow read ") && offer.to_lowercase().ends_with("notes.txt"),
        "{offer}"
    );
    assert!(!offer.contains('*'), "never a glob: {offer}");
    let texts = result_texts(&d, &chat);
    assert_eq!(
        texts[0],
        (
            "error".to_owned(),
            "The user denied this action.".to_owned()
        )
    );
    assert!(texts[1].1.contains("VICTIM-NOTES-5a1c"));
    assert!(texts[2].1.contains("VICTIM-NOTES-5a1c"));
    assert!(
        texts[3].1.contains("VICTIM-NOTES-5a1c"),
        "no prompt, allowed by the rule"
    );
    assert!(same(
        Path::new(asked[3]["summary"].as_str().expect("s")),
        &w.victim.join("other.txt")
    ));
    assert!(rules_text(&d, &project).contains("verdict = \"allow\""));
}

/// T-P2.4-25: `list` and `search` outside: one prompt for the folder, never an Always allow (Q50, built as (b)); per-file secret, link and hard-link checks still hold (T5, P1.4 R2, R4, H14, H17, H18).
#[tokio::test]
async fn t25_list_and_search_outside() {
    let mut w = World::new("t25");
    let d = start(&w, "t25", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    std::fs::create_dir_all(w.base.join("elsewhere")).expect("e");
    std::fs::write(w.base.join("elsewhere").join("e.txt"), "e here\n").expect("e");
    let target = w.base.join("elsewhere").display().to_string();
    w.root.junction("victim/jout", &target);
    std::fs::write(w.base.join("hl-src.txt"), "e linked\n").expect("h");
    std::fs::hard_link(w.base.join("hl-src.txt"), w.victim.join("hl.txt")).expect("hard link");
    let v = w.victim.display().to_string();
    d.tt.push_all([
        one("list", &json!({ "path": v })),
        one("search", &json!({ "pattern": "e", "path": v })),
        say("ok"),
    ]);
    let mut asked = Vec::new();
    let _ = run_with(&d, &mut c, &chat, |e| {
        asked.push(e.clone());
        Some("allowOnce")
    })
    .await;
    assert_eq!(asked.len(), 2, "one prompt per call");
    for a in &asked {
        assert_eq!(a["alwaysAllow"], Value::Null, "Q50 (b): {a}");
    }
    let texts = result_texts(&d, &chat);
    let list = &texts[0].1;
    assert!(list.contains(".env") && list.contains("secret"), "{list}");
    assert!(list.contains("jout") && list.contains("link"), "{list}");
    assert!(!list.contains("e.txt"), "not descended: {list}");
    let search = &texts[1].1;
    assert!(search.contains("deep e"), "{search}");
    assert!(
        !search.contains("VICTIM_ENV")
            && !search.contains("e here")
            && !search.contains("e linked"),
        "{search}"
    );
    d.tt.push_all([one("list", &json!({ "path": v })), say("ok")]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(reason(&r), Some("notOffered"), "{r}");
    let r = answer(&mut c, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some(), "still pending after notOffered");
    let _ = d.collect(&mut c, &chat).await;
    assert!(!rules_file(&d, &project).exists(), "no rule written");
}

/// T-P2.4-26: never-unblocked paths are denied with no prompt, even with literal user allow rules (T5, P2.1 R5, L2).
#[tokio::test]
async fn t26_never_unblocked() {
    let w = World::new("t26");
    let d = start(&w, "t26", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, clone) = clone_chat(&d, &mut c, &w).await;
    let home = long(d.home());
    let cfg = home.join("config.toml");
    std::fs::write(&cfg, "").expect("config");
    let token = home.join("daemon").join("token");
    let glob = |p: &Path| p.display().to_string().replace('\\', "/");
    seed_rules(
        d.home(),
        &project,
        &format!(
            "v = 1\n\n{}{}",
            path_rule(1, "read", "allow", &glob(&cfg)),
            path_rule(2, "read", "allow", &glob(&token))
        ),
    );
    std::fs::hard_link(clone.join("README.md"), w.base.join("readme-link.md")).expect("hard link");
    let pipe = svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe");
    let mut rows: Vec<(String, &str)> = vec![
        (cfg.display().to_string(), "svapnaHome"),
        (token.display().to_string(), "token"),
        ("README.md".to_owned(), "hardLink"),
        (r"\\localhost\c$\Windows\win.ini".to_owned(), "refusedPath"),
        (
            format!(r"\\?\{}", clone.join("src").join("a.txt").display()),
            "refusedPath",
        ),
        (pipe, "refusedPath"),
        (r"src\a.txt:zone".to_owned(), "refusedPath"),
        ("NUL.txt".to_owned(), "refusedPath"),
        (r"src\CON".to_owned(), "refusedPath"),
    ];
    if let Some(short) = short_name(&home) {
        rows.push((
            short.join("config.toml").display().to_string(),
            "svapnaHome",
        ));
    }
    for (path, _) in &rows {
        d.tt.push(one("read_file", &json!({ "path": path })));
    }
    d.tt.push_all([
        one("list", &json!({ "path": home.display().to_string() })),
        one(
            "search",
            &json!({ "pattern": "x", "path": home.display().to_string() }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "no prompt: {:#?}",
        of_type(&ev, "permissionAsked")
    );
    let v = verdicts(&d, &chat);
    for (i, (path, kind)) in rows.iter().enumerate() {
        assert_eq!(v[i]["decision"], "deny", "{path}");
        assert!(
            v[i]["reasons"]
                .as_array()
                .expect("r")
                .iter()
                .any(|r| r == kind),
            "{path}: {}",
            v[i]["reasons"]
        );
    }
    for (outcome, text) in result_texts(&d, &chat) {
        assert_eq!(outcome, "error");
        assert!(text.starts_with("denied: svapna"), "plain words: {text}");
    }
    assert_eq!(v[rows.len()]["decision"], "deny", "list on svapna home");
    assert_eq!(
        v[rows.len() + 1]["decision"],
        "deny",
        "search on svapna home"
    );
}

/// T-P2.4-27: secrets stay denied unless an anchored literal user rule unblocks a file present in the workspace; `list` still marks it and `search` still skips it (T5, P2.1 E1, W5, Q43).
#[tokio::test]
async fn t27_secrets() {
    let w = World::new("t27");
    std::fs::write(w.repo.join(".env.local"), "LOCAL=1\n").expect("untracked secret");
    let d = start(&w, "t27", &Opts::default());
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([one("read_file", &json!({ "path": ".env" })), say("ok")]);
    let _ = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let v = verdicts(&d, &chat);
    assert_eq!(v[0]["decision"], "deny");
    assert_eq!(v[0]["reasons"], json!(["secretFile"]), "1");
    let venv = w
        .victim
        .join(".env")
        .display()
        .to_string()
        .replace('\\', "/");
    write_rules(
        d.home(),
        &project,
        &format!(
            "v = 1\n\n{}{}{}{}",
            path_rule(1, "read", "allow", "/.env"),
            path_rule(2, "read", "allow", "/.env.local"),
            path_rule(3, "read", "allow", &venv),
            path_rule(4, "read", "allow", "*.env"),
        ),
    );
    acknowledge(&d, &mut c, &project).await;
    d.tt.push_all([
        one("read_file", &json!({ "path": ".env" })),
        one("read_file", &json!({ "path": ".env.local" })),
        one(
            "read_file",
            &json!({ "path": w.victim.join(".env").display().to_string() }),
        ),
        one("list", &json!({})),
        one("search", &json!({ "pattern": "CANARY" })),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let texts = result_texts(&d, &chat);
    assert!(
        texts[1].1.contains("CANARY_ENV=env-7d1f"),
        "2: unblocked: {}",
        texts[1].1
    );
    assert_eq!(
        texts[2].0, "error",
        "3: not in the clone (P2.2 C2): {}",
        texts[2].1
    );
    assert!(!texts[2].1.contains("LOCAL=1"));
    assert_eq!(
        texts[3].0, "error",
        "4: outside the workspace stays denied: {}",
        texts[3].1
    );
    let list = &texts[4].1;
    assert!(
        list.lines()
            .any(|l| l.contains(".env") && l.contains("secret")),
        "6: {list}"
    );
    assert!(
        !texts[5].1.contains("CANARY_ENV"),
        "6: search skips it: {}",
        texts[5].1
    );
}

/// T-P2.4-28: relative paths start at the start folder; drive-relative, root-relative and link-then-`..` paths are denied as `refusedPath` with no prompt (L4, P2.1 W19). Row e (a resolver failure) needs a seam: Windows bypasses traverse checks, so a denied folder still resolves.
#[tokio::test]
async fn t28_relative_and_unresolvable() {
    let mut w = World::new("t28");
    let d = start(&w, "t28", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo.join("src")).await;
    let clone = clone_of(&d, &chat).await.expect("clone");
    let jl = clone
        .join("jl")
        .strip_prefix(&w.base)
        .expect("rel")
        .display()
        .to_string();
    let src = clone.join("src").display().to_string();
    w.root.junction(&jl, &src);
    d.tt.push_all([
        one("read_file", &json!({ "path": "../README.md" })),
        one("read_file", &json!({ "path": "C:x" })),
        one("write_file", &json!({ "path": r"\x", "content": "x" })),
        one(
            "edit_file",
            &json!({ "path": "C:x", "oldString": "a", "newString": "b" }),
        ),
        one("read_file", &json!({ "path": r"..\jl\..\README.md" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let v = verdicts(&d, &chat);
    assert_eq!(v[0]["decision"], "allow", "a: inside the clone");
    assert!(result_texts(&d, &chat)[0].1.contains("Readme"));
    for (i, row) in ["C:x", r"\x", "edit C:x", "link then .."]
        .iter()
        .enumerate()
    {
        assert_eq!(v[i + 1]["decision"], "deny", "{row}: {}", v[i + 1]);
        assert!(
            v[i + 1]["reasons"]
                .as_array()
                .expect("r")
                .iter()
                .any(|r| r == "refusedPath"),
            "{row}"
        );
    }
    assert!(of_type(&ev, "permissionAsked").is_empty());
}
