//! The tools through the loop (T1 to T4, T6, L5, L7, L8): T-P2.4-01, 02, 12, 16 to 22.

use serde_json::{Value, json};

use crate::h::*;

fn tools_of(r: &Req) -> Value {
    r.body["tools"].clone()
}

fn declared_names(r: &Req) -> Vec<String> {
    r.body["tools"][0]["functionDeclarations"]
        .as_array()
        .map_or_default(|a| {
            a.iter()
                .filter_map(|d| d["name"].as_str().map(str::to_owned))
                .collect()
        })
}

/// Every request field but `contents` equal, `store: false` throughout (T-GV-14), and `contents` a prefix of the next (P1.5 C3).
fn prefix_rule(reqs: &[Req], what: &str) {
    for pair in reqs.windows(2) {
        let (a, b) = (&pair[0].body, &pair[1].body);
        let strip = |v: &Value| {
            let mut m = v.as_object().cloned().unwrap_or_default();
            m.remove("contents");
            m
        };
        assert_eq!(strip(a), strip(b), "{what}: C3 fields");
        assert_eq!(a["store"], json!(false), "{what}: GS1: no store false");
        assert!(a.get("cacheControl").is_none(), "{what}: T-CW-05");
        let (ca, cb) = (
            a["contents"].as_array().cloned().unwrap_or_default(),
            b["contents"].as_array().cloned().unwrap_or_default(),
        );
        assert!(
            ca.len() <= cb.len() && cb[..ca.len()] == ca[..],
            "{what}: C3 prefix"
        );
    }
}

/// T-P2.4-01: the same eight tools (six, plus P2.5's `finish_task` and b7's `propose_plan`) and schemas in every request of every chat, read-only chats included; C3's prefix rule holds across prompts, answers, a mode change and an init offer (T1, P1.5 C3, Q1).
#[tokio::test]
async fn t01_tool_set_fixed() {
    let w = World::new("t01");
    let d = start(&w, "t01", &Opts::default());
    let mut c = d.client().await;
    let (c1, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("read_file", &json!({ "path": "src/a.txt" })),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
        ),
        one("run_shell", &json!({ "command": "echo hi" })),
        say("done"),
    ]);
    let mut n = 0;
    let _ = run_with(&d, &mut c, &c1, |_| {
        n += 1;
        Some(if n == 1 { "allowOnce" } else { "deny" })
    })
    .await;
    let first = d.tt.model_requests();
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": c1, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a2", "newString": "A2" }),
        ),
        say("done"),
    ]);
    let _ = run_with(&d, &mut c, &c1, always("deny")).await;
    let c1_reqs = d.tt.model_requests();
    prefix_rule(&c1_reqs, "C1");
    let (c3, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &c3).await;
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain", "newString": "x" }),
        ),
        say("done"),
    ]);
    let _ = run_with(&d, &mut c, &c3, always("deny")).await;
    let all = d.tt.model_requests();
    prefix_rule(&all[c1_reqs.len()..], "C3 (notGit)");
    assert!(first.len() >= 4);
    for r in &all {
        assert_eq!(tools_of(r), tools_of(&all[0]), "T1: the same tools");
    }
    assert_eq!(
        declared_names(&all[0]),
        [
            "read_file",
            "list",
            "search",
            "edit_file",
            "write_file",
            "run_shell",
            "finish_task",
            "propose_plan"
        ],
        "Q1: six tools until P2.5, then P2.5 F1's finish_task and b7 PL1's propose_plan"
    );
}

/// T-P2.4-02: argument errors are layer 1 failures, before any verdict or prompt; a valid call in the same turn is not run (T2 to T4, L1, P1.4 V2).
#[tokio::test]
async fn t02_layer1_before_verdict() {
    let w = World::new("t02");
    let d = start(&w, "t02", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let long_desc = "d".repeat(201);
    let rows: Vec<(&str, Value)> = vec![
        (
            "edit_file",
            json!({ "path": "src/a.txt", "oldString": "a1" }),
        ),
        (
            "edit_file",
            json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x", "replaceAll": "yes" }),
        ),
        (
            "edit_file",
            json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x", "description": long_desc }),
        ),
        ("write_file", json!({ "path": "x.txt", "content": 5 })),
        (
            "run_shell",
            json!({ "command": "echo hi", "timeoutSeconds": 0 }),
        ),
        (
            "run_shell",
            json!({ "command": "echo hi", "timeoutSeconds": 3601 }),
        ),
        (
            "run_shell",
            json!({ "command": "echo hi", "timeoutSeconds": 1.5 }),
        ),
        (
            "run_shell",
            json!({ "command": "echo hi", "timeoutSeconds": -1 }),
        ),
        (
            "run_shell",
            json!({ "command": "echo hi", "description": long_desc }),
        ),
        ("run_shell", json!({})),
    ];
    for (name, args) in &rows {
        d.tt.push_all([one(name, args), say("ok")]);
        let ev = run_with(&d, &mut c, &chat, always("deny")).await;
        let t = types(&ev);
        assert!(
            t.contains(&"layer1Reask".to_owned()),
            "{name} {args}: {t:?}"
        );
        assert!(!t.contains(&"permissionAsked".to_owned()), "{name} {args}");
    }
    assert!(
        verdicts(&d, &chat).is_empty(),
        "no verdict for a layer 1 failure"
    );
    d.tt.push_all([
        turn(
            &[
                call("run_shell", &json!({ "command": "echo hi" })),
                call(
                    "edit_file",
                    &json!({ "path": "src/a.txt", "oldString": "a", "newString": "b", "nope": 1 }),
                ),
            ],
            "STOP",
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let r = results(&ev);
    assert_eq!(r[0]["outcome"], "notRun", "row 11");
    assert!(verdicts(&d, &chat).is_empty());
    let good = "d".repeat(200);
    for args in [
        json!({ "command": "echo hi", "timeoutSeconds": 1 }),
        json!({ "command": "echo hi", "timeoutSeconds": 3600 }),
        json!({ "command": "echo hi", "description": good }),
    ] {
        d.tt.push_all([one("run_shell", &args), say("ok")]);
        let ev = run_with(&d, &mut c, &chat, always("deny")).await;
        assert_eq!(of_type(&ev, "permissionAsked").len(), 1, "row 12: {args}");
    }
    d.tt.push_all([
        one("edit_file", &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x", "replaceAll": true })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        1,
        "row 12 replaceAll"
    );
    assert_eq!(verdicts(&d, &chat).len(), 4);
}

/// T-P2.4-12: an edit through a junction writes the target and keeps the link; a link out of the workspace asks with the final path (T6, A1, Q35).
#[tokio::test]
async fn t12_edit_through_links() {
    let mut w = World::new("t12");
    let d = start(&w, "t12", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let rel = |p: &std::path::Path| {
        p.strip_prefix(&w.base)
            .expect("under the world")
            .display()
            .to_string()
    };
    let jdir = rel(&clone.join("jdir"));
    let outj = rel(&clone.join("outj"));
    let src = clone.join("src").display().to_string();
    let victim = w.victim.display().to_string();
    w.root.junction(&jdir, &src);
    w.root.junction(&outj, &victim);
    let before = w.snap_victim();
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "jdir/a.txt", "oldString": "a1", "newString": "A1" }),
        ),
        one(
            "edit_file",
            &json!({ "path": "outj/v.txt", "oldString": "victim", "newString": "PWNED" }),
        ),
        say("ok"),
    ]);
    let mut asked = Vec::new();
    let _ = run_with(&d, &mut c, &chat, |e| {
        asked.push(e.clone());
        Some(if asked.len() == 1 {
            "allowOnce"
        } else {
            "deny"
        })
    })
    .await;
    assert!(
        same(
            std::path::Path::new(asked[0]["summary"].as_str().expect("s")),
            &clone.join("src").join("a.txt")
        ),
        "Q35: {}",
        asked[0]["summary"]
    );
    assert!(same(
        std::path::Path::new(asked[1]["summary"].as_str().expect("s")),
        &w.victim.join("v.txt")
    ));
    assert_eq!(asked[1]["reasons"], json!(["outsideWorkspace"]));
    assert_eq!(
        std::fs::read_to_string(clone.join("src/a.txt")).expect("r"),
        "A1\na2\na3\n"
    );
    assert!(
        svapna_winsys::fsinfo::entry_info(&clone.join("jdir"))
            .expect("info")
            .is_name_surrogate(),
        "the junction is still a link"
    );
    assert_eq!(w.snap_victim(), before, "denied: V unchanged");
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "outj/v.txt", "oldString": "victim", "newString": "allowed" }),
        ),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert_eq!(
        std::fs::read_to_string(w.victim.join("v.txt")).expect("r"),
        "allowed\n"
    );
    assert!(
        svapna_winsys::fsinfo::entry_info(&clone.join("outj"))
            .expect("i")
            .is_name_surrogate()
    );
}

/// T-P2.4-16: no folder is made for a write that waits, is denied, is stopped or is refused (T3, A2 to A4, N1).
#[tokio::test]
async fn t16_nothing_created_unless_run() {
    let w = World::new("t16");
    let d = start(&w, "t16", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one(
            "write_file",
            &json!({ "path": "x/y/z.txt", "content": "z" }),
        ),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    assert!(!clone.join("x").exists(), "a: while it waits");
    let r = answer(&mut c, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    assert!(!clone.join("x").exists(), "b: denied");
    d.tt.push_all([one(
        "write_file",
        &json!({ "path": "x/y/z.txt", "content": "z" }),
    )]);
    let _ = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = d.collect(&mut c, &chat).await;
    assert!(!clone.join("x").exists(), "c: stopped");
    d.tt.push_all([
        one(
            "write_file",
            &json!({ "path": "x/.git/z.txt", "content": "z" }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "d: denied by the engine"
    );
    assert!(!clone.join("x").exists(), "d: refused");
}

/// The first line of a result's model text.
fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_owned()
}

/// T-P2.4-17: the text judged is the text run, byte for byte, in the chat's start folder (T4, L5, Q2).
#[tokio::test]
async fn t17_judged_text_runs_in_the_start_folder() {
    let w = World::new("t17");
    let d = start(&w, "t17", &Opts::default());
    let mut c = d.client().await;
    let (top, _, clone) = clone_chat(&d, &mut c, &w).await;
    let (sub, _) = new_chat(&mut c, &w.repo.join("src")).await;
    let sub_clone = clone_of(&d, &sub).await.expect("clone");
    for (chat, want) in [(&top, clone.clone()), (&sub, sub_clone.join("src"))] {
        d.tt.push_all([one("run_shell", &json!({ "command": "pwd -W" })), say("ok")]);
        let ev = run_with(&d, &mut c, chat, always("allowOnce")).await;
        let call_id = of_type(&ev, "toolCall")[0]["callId"]
            .as_str()
            .expect("id")
            .to_owned();
        let (outcome, text) = model_copy(&d, chat, &call_id);
        assert_eq!(outcome, "ok", "{text}");
        let printed = first_line(&text);
        assert!(
            same(std::path::Path::new(&printed), &want),
            "Q2: {printed} vs {}",
            want.display()
        );
    }
    let cmd = "printf '%s|' \"a b\" 'c\"d' $'x\\ty' 日本語";
    d.tt.push_all([one("run_shell", &json!({ "command": cmd })), say("ok")]);
    let ev = run_with(&d, &mut c, &top, always("allowOnce")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked[0]["summary"], cmd, "A1: the whole command");
    let tc = of_type(&ev, "toolCall");
    assert_eq!(tc[0]["args"]["command"], cmd);
    let (_, text) = model_copy(&d, &top, tc[0]["callId"].as_str().expect("id"));
    assert_eq!(
        first_line(&text),
        "a b|c\"d|x\ty|日本語|",
        "L5: bash ran exactly that text"
    );
}

/// T-P2.4-18: `run_shell`'s description states the configured limits read at start; a request above the maximum is cut to it (T4, Q3, P2.3 T1).
#[tokio::test]
async fn t18_timeouts() {
    let w = World::new("t18");
    let opts = Opts {
        config: Some("[shell]\ntimeout_seconds = 2\nmax_timeout_seconds = 3\n".to_owned()),
        ..Opts::default()
    };
    let d = start(&w, "t18", &opts);
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "sleep 60" })),
        one(
            "run_shell",
            &json!({ "command": "sleep 60", "timeoutSeconds": 3600 }),
        ),
        say("ok"),
    ]);
    let start_at = std::time::Instant::now();
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert!(
        start_at.elapsed() < std::time::Duration::from_secs(50),
        "both cut short"
    );
    let texts: Vec<String> = result_texts(&d, &chat)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert!(texts[0].contains("2 s"), "b: the default 2 s: {}", texts[0]);
    assert!(
        texts[1].contains("3 s"),
        "c: cut to the maximum: {}",
        texts[1]
    );
    let reqs = d.tt.model_requests();
    let desc = reqs[0].body["tools"][0]["functionDeclarations"]
        .as_array()
        .expect("decls")
        .iter()
        .find(|x| x["name"] == "run_shell")
        .expect("run_shell")["description"]
        .as_str()
        .expect("desc")
        .to_owned();
    assert!(
        desc.contains("2 seconds by default and at most 3 seconds"),
        "a: {desc}"
    );
    let _ = ev;
    std::fs::write(
        d.home().join("config.toml"),
        "[shell]\ntimeout_seconds = 2\nmax_timeout_seconds = 600\n",
    )
    .expect("config");
    d.tt.push_all([say("ok")]);
    let _ = d.run(&mut c, &chat, "again").await;
    let reqs = d.tt.model_requests();
    assert_eq!(
        reqs.last().expect("r").body["tools"],
        reqs[0].body["tools"],
        "e: unchanged until a restart (Q3)"
    );
}

/// T-P2.4-19: the agent's description rides on the prompt verbatim, below the whole command; edits carry none (T4, A1, Q36).
#[tokio::test]
async fn t19_description() {
    let w = World::new("t19");
    let d = start(&w, "t19", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let odd = "line one\nrun\u{202E}stset <b>";
    d.tt.push_all([
        one(
            "run_shell",
            &json!({ "command": "echo a", "description": "run the unit tests" }),
        ),
        one("run_shell", &json!({ "command": "echo b" })),
        one(
            "run_shell",
            &json!({ "command": "echo c", "description": odd }),
        ),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "x" }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked[0]["description"], "run the unit tests");
    assert_eq!(asked[0]["summary"], "echo a");
    assert!(asked[1].get("description").is_none(), "b");
    assert_eq!(asked[2]["description"], odd, "c: verbatim");
    assert_eq!(asked[2]["summary"], "echo c");
    assert!(asked[3].get("description").is_none(), "d");
    assert_eq!(
        of_type(&ev, "toolCall")[0]["args"]["description"],
        "run the unit tests"
    );
}

/// T-P2.4-20: a prompt's summary is the whole command, live, in replay and in `chat.get` (A1, P2.3-X4).
#[tokio::test]
async fn t20_summary_never_cut() {
    let w = World::new("t20");
    let d = start(&w, "t20", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let cmd = format!("echo {}", "x".repeat(30_000));
    let script: String = (0..200).map(|i| format!("echo line{i}\n")).collect();
    d.tt.push_all([
        one("run_shell", &json!({ "command": cmd })),
        one("run_shell", &json!({ "command": script })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let asked = of_type(&ev, "permissionAsked");
    assert_eq!(asked[0]["summary"], cmd);
    assert_eq!(asked[1]["summary"], script);
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let stored: Vec<Value> = got["result"]["events"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let n = stored
        .iter()
        .map(|e| {
            if e.get("event").is_some() {
                &e["event"]
            } else {
                e
            }
        })
        .filter(|e| {
            e["type"] == "permissionAsked" && (e["summary"] == cmd || e["summary"] == script)
        })
        .count();
    assert_eq!(n, 2, "chat.get keeps both whole");
    let mut b = d.client().await;
    let r = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let replay = until(&mut b, &chat, "permissionAsked").await;
    assert_eq!(replay.last().expect("p")["summary"], cmd, "replay");
}

/// The longest `echo x…` the shell accepts (P2.3 X4), found through its own check.
fn longest_echo(shell: &svapna_agent::shell::Shell) -> usize {
    let (mut lo, mut hi) = (1_usize, 40_000_usize);
    while lo < hi {
        let mid = usize::midpoint(lo, hi + 1);
        if svapna_agent::shell::check_command(shell, &format!("echo {}", "x".repeat(mid))).is_ok() {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// T-P2.4-21: a command that could never run gets X4's error with no prompt and no `started`; the coder checks arguments before the verdict, so no verdict is logged and the length error wins over a deny (L7, Q15: coder's reading).
#[tokio::test]
async fn t21_length_check_before_asking() {
    let w = World::new("t21");
    let d = start(&w, "t21", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let shell = d.daemon.shell();
    let n = longest_echo(&shell);
    assert!(
        n > 30_000,
        "P2.3-X4: about 32,600 plain characters fit: {n}"
    );
    let over = format!("echo {}", "x".repeat(n + 1));
    let at = format!("echo {}", "x".repeat(n));
    let quotes = format!("echo \"{}\"", "\\\"".repeat(16_000));
    let env_over = format!("cat .env; echo {}", "x".repeat(n));
    let rows = [
        over.clone(),
        quotes,
        String::new(),
        "echo a\0b".to_owned(),
        env_over,
    ];
    for cmd in &rows {
        d.tt.push_all([one("run_shell", &json!({ "command": cmd })), say("ok")]);
        let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
        assert!(of_type(&ev, "permissionAsked").is_empty(), "{}", cmd.len());
        let r = results(&ev);
        assert_eq!(r[0]["outcome"], "error");
    }
    let texts = result_texts(&d, &chat);
    assert!(
        texts[0].1.contains("script file"),
        "X4's message: {}",
        texts[0].1
    );
    assert!(
        !d.log(&chat).iter().any(|r| r["type"] == "started"),
        "no started"
    );
    assert!(
        verdicts(&d, &chat).is_empty(),
        "coder's reading: no verdict before X4"
    );
    d.tt.push_all([
        one("run_shell", &json!({ "command": at })),
        one(
            "run_shell",
            &json!({ "command": format!("echo {}", "y".repeat(8_001)) }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        2,
        "g, h: at the limit and past 8,000 units it asks"
    );
}

/// T-P2.4-22: the `started` record: one per allowed command and per edit or write, after its verdict and before its result; none for a denied, refused or cancelled call (L8, Q44, Q51).
#[tokio::test]
async fn t22_started_records() {
    let w = World::new("t22");
    let d = start(&w, "t22", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "a1", "newString": "A1" }),
        ),
        one(
            "write_file",
            &json!({ "path": "src/new.txt", "content": "n\n" }),
        ),
        one(
            "edit_file",
            &json!({ "path": "src/a.txt", "oldString": "nope", "newString": "x" }),
        ),
        one("run_shell", &json!({ "command": "cat .env" })),
        one("read_file", &json!({ "path": "src/b.txt" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let ids: Vec<String> = of_type(&ev, "toolCall")
        .iter()
        .map(|t| t["callId"].as_str().expect("id").to_owned())
        .collect();
    let log = d.log(&chat);
    let pos = |ty: &str, id: &str| {
        log.iter()
            .enumerate()
            .filter(|(_, r)| r["type"] == ty && r["callId"] == id)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    for (i, id) in ids.iter().enumerate() {
        let started = pos("started", id);
        if i < 3 {
            assert_eq!(started.len(), 1, "call {i}");
            let verdict = pos("permission", id);
            let done = pos("toolCall", id);
            assert!(
                verdict[0] < started[0] && started[0] < done[0],
                "call {i}: order"
            );
        } else {
            assert!(started.is_empty(), "call {i}: no started");
        }
    }
    for i in [1, 2] {
        let s = log
            .iter()
            .find(|r| r["type"] == "started" && r["callId"] == ids[i])
            .expect("started");
        let temp = s["tempName"].as_str().expect("tempName");
        assert!(
            temp.starts_with('.') && temp.contains(".svapna-") && temp.ends_with(".tmp"),
            "{temp}"
        );
        assert!(same(
            std::path::Path::new(s["folder"].as_str().expect("folder")),
            &clone.join("src")
        ));
    }
    assert!(
        log.iter()
            .find(|r| r["type"] == "started" && r["callId"] == ids[0])
            .is_some_and(|s| s.get("tempName").is_none()),
        "a shell command's started has no temp name"
    );
}
