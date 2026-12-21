//! Running the checks (C): T-O3-11, 12 and 14 to 21.

use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::shell::Shell;

use crate::h::*;

/// The reason in O0-P's could-not-start text for a folder.
fn folder_text(name: &str, folder: &str) -> String {
    format!(
        "Task not finished: the check \"{name}\" under Tests could not start: its folder \"{folder}\" is missing, not a folder, or reached through a link. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user."
    )
}

/// T-O3-11 (C1, Z15, D3, O3-A5): the first failure ends the run: no later check and no later layer.
#[tokio::test]
async fn t11_the_first_failure_ends_the_run() {
    let g = G::new("t11");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(
        &mut c,
        &chat,
        &cfg(vec![pass("p"), fail("f"), g.mk("t3")], vec![g.mk("c1")]),
    )
    .await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    assert!(!g.marked("order"));
    let end = fixed(&g.finished(&chat)[0]);
    assert_eq!(end["result"], "failed");
    assert_eq!(end["failed"], json!({ "layer": "tests", "name": "f" }));
    assert_eq!(
        end["layers"],
        json!([layer(
            "tests",
            "failed",
            &[
                check_end("p", "passed", Some(0)),
                check_end("f", "failed", Some(1))
            ]
        )])
    );
    let want = [("p", "passed"), ("f", "failed")].map(|(n, o)| (n.to_owned(), o.to_owned()));
    assert_eq!(g.outcomes(&chat), want);
    g.audit(&chat, &ev);
}

/// T-O3-11 (C1): config order within a layer, then the constraints, each only after what comes before it passed.
#[tokio::test]
async fn t11_config_order_then_the_constraints() {
    let g = G::new("t11o");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = cfg(
        vec![g.mk("z"), g.mk("a")],
        vec![g.mk("m"), ex("f", 2), g.mk("last")],
    );
    g.set(&mut c, &chat, &config).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    assert_eq!(g.marked_text("order"), "z\na\nm\n");
    let end = fixed(&g.finished(&chat)[0]);
    assert_eq!(
        end["failed"],
        json!({ "layer": "constraints", "name": "f" })
    );
    assert_eq!(
        end["layers"],
        json!([
            layer(
                "tests",
                "passed",
                &[
                    check_end("z", "passed", Some(0)),
                    check_end("a", "passed", Some(0))
                ]
            ),
            layer(
                "constraints",
                "failed",
                &[
                    check_end("m", "passed", Some(0)),
                    check_end("f", "failed", Some(2))
                ]
            ),
        ])
    );
    g.audit(&chat, &ev);
}

/// T-O3-12 a, b, c, d, f (C2; P2.3 X3, X6, X7, X11): no input, one output pipe, the command's exact text, leftovers stopped, a fresh shell each.
#[tokio::test]
async fn t12_as_an_agent_command() {
    let g = G::new("t12");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = cfg(
        vec![
            ck("stdin", "if read -r x; then exit 9; fi"),
            ck("one pipe", "echo o1; echo e1 >&2; echo o2"),
            ck(
                "exact",
                &format!(
                    r#"printf '%s' "q\"b\\s \$HOME !x ^y %z é 🙂" > {}"#,
                    g.at("exact")
                ),
            ),
            ck(
                "leftover",
                &format!("sleep 600 & {PID_OF} > {}", g.at("sleeper")),
            ),
            ck("after", &format!("ps -W > {}", g.at("ps"))),
            ck("sets", "export Q=1"),
            ck("sees", &format!("echo ${{Q:-unset}} > {}", g.at("q"))),
        ],
        vec![],
    );
    g.set(&mut c, &chat, &config).await;
    let ev = g.task(&mut c, &chat, []).await;
    let log = g.logged(&chat);
    assert_eq!(log.len(), 7, "{log:#?}");
    assert!(log.iter().all(|r| r["outcome"] == "passed"), "{log:#?}");
    assert_eq!(log[1]["output"], "o1\ne1\no2\n");
    assert_eq!(g.marked_text("exact"), "q\"b\\s $HOME !x ^y %z é 🙂");
    assert_eq!(log[3]["leftoversStopped"], true);
    let sleeper = marked_pid(&g.marked_text("sleeper"));
    assert!(!alive(sleeper, "sleep.exe"), "X11: {sleeper}");
    let seen = g.marked_text("ps");
    let column = |l: &str| l.split_whitespace().nth(3).map(str::to_owned);
    let later = seen
        .lines()
        .any(|l| column(l) == Some(sleeper.to_string()) && l.contains("sleep"));
    assert!(!later, "gone before the next check: {seen}");
    assert_eq!(g.marked_text("q"), "unset\n");
    g.audit(&chat, &ev);
}

/// T-O3-12 e (C2, J2, P2.4 C1): a check is an agent process, so the daemon refuses its hello.
#[tokio::test]
async fn t12_a_check_cannot_reach_the_daemon() {
    let g = G::new("t12e");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let probe = Probe::new(&g.w, &g.d, "check", &[hello_frame()]);
    g.set(
        &mut c,
        &chat,
        &cfg(vec![ck("probe", &probe.command())], vec![]),
    )
    .await;
    let ev = g.task(&mut c, &chat, []).await;
    let out = probe.output();
    assert!(out.contains("CONNECTED") && out.contains("-32004"), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    g.audit(&chat, &ev);
}

/// T-O3-13 (C6, O3-Q6, P2.3 R2): a shell that is gone is `couldNotStart`, a failed run, with O0-P's reason.
#[tokio::test]
async fn t13_no_shell_to_start() {
    let mut shell = Shell::detect();
    shell.path = shell.path.with_file_name("no-such-shell.exe");
    let g = G::with(
        "t13",
        Opts {
            shell: Some(shell),
            ..Opts::default()
        },
    );
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    could_not_start(&g, &chat, "t");
    assert_eq!(
        g.answers(&chat),
        [(
            "error".to_owned(),
            "Task not finished: the check \"t\" under Tests could not start: the shell could not be started: not found. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.".to_owned()
        )]
    );
    g.audit(&chat, &ev);
}

/// The last run failed on `name`, which never started, and its log line says so (C6, C10, Z23).
#[track_caller]
pub fn could_not_start(g: &G, chat: &Chat, name: &str) {
    let ends = g.finished(chat);
    let end = fixed(
        ends.last()
            .unwrap_or_else(|| panic!("no gate run: {:#?}", g.d.messages(&chat.id))),
    );
    assert_eq!(end["result"], "failed");
    let checks = end["layers"][0]["checks"].as_array().expect("checks");
    assert_eq!(
        checks.last(),
        Some(&check_end(name, "couldNotStart", None)),
        "{end}"
    );
    let log = g.logged(chat).pop().expect("gateCheck");
    for (key, value) in [
        ("name", json!(name)),
        ("outcome", json!("couldNotStart")),
        ("exitCode", Value::Null),
        ("durationMs", json!(0)),
        ("output", json!("")),
        ("stopped", json!(false)),
        ("timedOut", json!(false)),
    ] {
        assert_eq!(log[key], value, "{key}: {log}");
    }
}

pub fn junction(link: &Path, target: &Path) {
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("mklink");
    assert!(out.status.success(), "{out:?}");
}

/// T-O3-14 a to f (C3, O3-A9): the folder is under the clone's root whatever the chat's start folder; a missing one, a file and a link can't start.
#[tokio::test]
async fn t14_the_working_folder() {
    let g = G::new("t14");
    let mut c = g.d.client().await;
    let (id, project) = new_chat(&mut c, &g.w.repo.join("src")).await;
    let clone = clone_of(&g.d, &id).await.expect("a clone");
    let chat = Chat { id, project, clone };
    let pwd = |name: &str, folder: &str| {
        in_folder(
            ck(name, &format!("cygpath -w \"$PWD\" > {}", g.at(name))),
            folder,
        )
    };
    let outside = g.w.base.join("outside");
    std::fs::create_dir_all(&outside).expect("outside");
    junction(&chat.clone.join("j"), &chat.clone.join("src"));
    std::fs::remove_dir_all(chat.clone.join("docs")).expect("docs");
    junction(&chat.clone.join("docs"), &outside);
    g.set(
        &mut c,
        &chat,
        &cfg(vec![pwd("missing", "src/inner")], vec![]),
    )
    .await;
    g.d.tt.push_all([
        calls(&[ed("a.txt", "a2", "A2")]),
        fin("x"),
        say("it failed"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    could_not_start(&g, &chat, "missing");
    g.audit(&chat, &ev);
    for (name, folder) in [
        ("file", "src/a.txt"),
        ("link", "j"),
        ("out", "docs"),
        ("below", "j/deep"),
    ] {
        let config = cfg(vec![pwd(name, folder)], vec![]);
        let ev = g.retry(&mut c, &chat, &config, true).await;
        could_not_start(&g, &chat, name);
        assert_eq!(
            g.answers(&chat).pop(),
            Some(("error".to_owned(), folder_text(name, folder)))
        );
        assert!(!g.marked(name));
        g.audit(&chat, &ev);
    }
    let link = chat.clone.join("l");
    if std::os::windows::fs::symlink_dir(chat.clone.join("src"), &link).is_ok() {
        let config = cfg(vec![pwd("sym", "l")], vec![]);
        let ev = g.retry(&mut c, &chat, &config, true).await;
        could_not_start(&g, &chat, "sym");
        g.audit(&chat, &ev);
    } else {
        println!("SKIPPED the symbolic link row: this machine can't make one");
    }
    let config = cfg(vec![pwd("root", "."), pwd("sub", "src")], vec![]);
    let ev = g.retry(&mut c, &chat, &config, false).await;
    assert!(same(Path::new(g.marked_text("root").trim()), &chat.clone));
    assert!(same(
        Path::new(g.marked_text("sub").trim()),
        &chat.clone.join("src")
    ));
    g.audit(&chat, &ev);
}

/// A key svapna holds, also inside a variable of the daemon's own environment.
fn held() -> String {
    format!("{}{}", "h7Jw2kQz", "Xv9Rb4Ns6Tm1Yc8Pd3")
}

/// T-O3-15 (C4, O3-A9; P2.3 E1, E2, E4): svapna's own variables and any that holds a held key are gone; the project's stay; git never prompts; no Auto variable.
#[tokio::test]
async fn t15_the_environment() {
    if !is_child() {
        in_child(
            "c_checks::t15_the_environment",
            &[
                ("SVAPNA_HOME", r"C:\nowhere".to_owned()),
                ("GIT_PREFIX", "x".to_owned()),
                ("BASH_ENV", "y".to_owned()),
                ("PROJ_TOKEN", "p".repeat(12)),
                ("MY_URL", format!("https://h/?k={}", held())),
            ],
        );
        return;
    }
    let g = G::new("t15");
    let entry = svapna_daemon_lib::gemini_entry(g.d.home()).expect("entry");
    let key = svapna_protocol::Secret::new(held());
    svapna_daemon_lib::provider::KeyStore::set(&g.keys, &entry, &key).expect("set");
    let mut c = g.d.client().await;
    for mode in ["ask", "acceptEdits"] {
        let chat = g.chat(&mut c).await;
        g.mode(&mut c, &chat, mode).await;
        let name = format!("env-{mode}");
        let config = cfg(vec![ck(&name, &format!("env > {}", g.at(&name)))], vec![]);
        g.set(&mut c, &chat, &config).await;
        let ev = g.task(&mut c, &chat, []).await;
        let text = g.marked_text(&name);
        let has = |name: &str| text.lines().any(|l| l.starts_with(&format!("{name}=")));
        for gone in [
            "SVAPNA_HOME",
            "GIT_PREFIX",
            "BASH_ENV",
            "MY_URL",
            "GIT_CONFIG_COUNT",
        ] {
            assert!(!has(gone), "{mode}: {gone}");
        }
        for (key, value) in [
            ("PROJ_TOKEN", "pppppppppppp"),
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GCM_INTERACTIVE", "never"),
            ("GIT_ASKPASS", ""),
            ("SSH_ASKPASS_REQUIRE", "never"),
        ] {
            let line = format!("{key}={value}");
            assert!(text.lines().any(|l| l == line), "{mode}: {line}");
        }
        g.audit(&chat, &ev);
    }
}

/// T-O3-15 (C4, C6, O3-Q6, O3-A9): when the held keys can't be read the check never starts.
#[tokio::test]
async fn t15_unreadable_keys() {
    let g = G::new("t15k");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), g.mk("t")], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![
            calls(&[ed("src/a.txt", "a2", "A2")]),
            fin("x"),
            say("it failed"),
        ],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    g.keys.fail_next(1);
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    could_not_start(&g, &chat, "t");
    assert!(!g.marked("t"));
    assert_eq!(
        g.answers(&chat)[0].1,
        "Task not finished: the check \"t\" under Tests could not start: svapna couldn't read the keys it holds, so it can't make sure they stay out of the check's environment. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user."
    );
    g.audit(&chat, &ev);
}

/// T-O3-15 (C4): no held key at all is not a failure.
#[tokio::test]
async fn t15_no_held_key() {
    let g = G::new("t15n");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), g.mk("t")], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let entry = svapna_daemon_lib::gemini_entry(g.d.home()).expect("entry");
    svapna_daemon_lib::provider::KeyStore::delete(&g.keys, &entry).expect("delete");
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert!(g.marked("t"));
    assert_eq!(g.finished(&chat)[0]["result"], "passed");
    g.audit(&chat, &ev);
}

/// T-O3-16 (C5, O3-A8): a check's limit is its own, not cut to `shell.max_timeout_seconds`.
#[tokio::test]
async fn t16_the_limit_is_not_the_shells() {
    let g = G::with(
        "t16",
        with_config("[shell]\ntimeout_seconds = 1\nmax_timeout_seconds = 2\n"),
    );
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut slow = ck("slow", "sleep 5");
    slow.timeout_minutes = 1;
    g.set(&mut c, &chat, &cfg(vec![slow], vec![])).await;
    let ev = g.task(&mut c, &chat, []).await;
    let end = &g.finished(&chat)[0];
    assert_eq!(end["result"], "passed", "{end}");
    let ran = end["layers"][0]["checks"][0]["durationMs"].as_u64();
    assert!(ran.is_some_and(|ms| ms >= 5_000), "{end}");
    g.audit(&chat, &ev);
}

/// T-O3-16, 22 (C5, C6, F1, O3-A8) on the real timer, on demand: a check past its minute is stopped with all it started, its ref lock cleared, and the run fails as timed out.
#[tokio::test]
#[ignore = "o3_heavy: runs a check for a whole minute"]
async fn t16_o3_heavy_a_real_timeout() {
    let g = G::new("t16h");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut slow = ck(
        "slow",
        &format!(
            "touch .git/HEAD.lock; echo partial; sleep 300 & {PID_OF} > {}; wait",
            g.at("sleeper")
        ),
    );
    slow.timeout_minutes = 1;
    g.set(&mut c, &chat, &cfg(vec![], vec![slow])).await;
    g.begin(
        &mut c,
        &chat,
        vec![
            calls(&[ed("src/a.txt", "a2", "A2")]),
            fin("x"),
            say("it failed"),
        ],
    )
    .await;
    let mut ev = Vec::new();
    while !g.marked("sleeper") {
        if let Some(n) = c
            .chat_event(&chat.id, std::time::Duration::from_millis(100))
            .await
        {
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                answer(&mut c, &chat.id, &e, "allowOnce").await;
            }
            ev.push((n["seq"].as_u64().expect("seq"), e));
        }
    }
    eventually_within(150, "the run ends", || !g.finished(&chat).is_empty()).await;
    ev.extend(g.rest(&mut c, &chat).await);
    let end = &g.finished(&chat)[0];
    assert_eq!(
        fixed(&end["layers"]),
        json!([layer(
            "constraints",
            "failed",
            &[check_end("slow", "timedOut", None)]
        )])
    );
    let ms = end["layers"][0]["checks"][0]["durationMs"]
        .as_u64()
        .expect("ms");
    assert!((60_000..180_000).contains(&ms), "{ms}");
    assert_eq!(g.logged(&chat)[0]["timedOut"], true);
    assert_eq!(
        g.answers(&chat)[0].1,
        "Task not finished: the check \"slow\" under Constraints was stopped at its time limit of 1 minutes. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.\nOutput:\npartial\n"
    );
    assert!(!alive(marked_pid(&g.marked_text("sleeper")), "sleep.exe"));
    assert!(!chat.clone.join(".git").join("HEAD.lock").exists(), "R1");
    g.audit(&chat, &ev);
}

/// T-O3-17 (C6): only exit code 0 passes, and any other is named.
#[tokio::test]
async fn t17_exit_codes() {
    let g = G::new("t17");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![ex("c", 1)], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    for code in [2, 3, 255] {
        let ev = g
            .retry(&mut c, &chat, &cfg(vec![ex("c", code)], vec![]), true)
            .await;
        let end = fixed(g.finished(&chat).last().expect("end"));
        assert_eq!(
            end["layers"][0]["checks"],
            json!([check_end("c", "failed", Some(code))])
        );
        let said = g.answers(&chat).pop().expect("answer").1;
        assert!(
            said.contains(&format!("failed with exit code {code}.")),
            "{said}"
        );
        g.audit(&chat, &ev);
    }
    let crash = ck(
        "crash",
        "powershell.exe -NoProfile -Command \"[Environment]::FailFast('x')\"",
    );
    let ev = g
        .retry(&mut c, &chat, &cfg(vec![crash], vec![]), true)
        .await;
    let end = &g.finished(&chat)[4];
    assert_eq!(end["result"], "failed");
    let check = &end["layers"][0]["checks"][0];
    assert_eq!(check["result"], "failed");
    assert!(
        check["exitCode"].as_i64().is_some_and(|c| c != 0),
        "{check}"
    );
    g.audit(&chat, &ev);
    let ev = g
        .retry(&mut c, &chat, &cfg(vec![ex("c", 0)], vec![]), false)
        .await;
    assert_eq!(g.finished(&chat)[5]["result"], "passed");
    g.audit(&chat, &ev);
}

/// T-O3-18 (C7, N2, O3-Q7, O3-A6): the user's deny and ask rules are live for the agent and don't touch a check.
#[tokio::test]
async fn t18_no_rule_and_no_prompt() {
    let g = G::new("t18");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let rules = format!(
        "v = 1\n\n{}{}",
        shell_rule(1, "deny", &["bash", "deny.sh"]),
        shell_rule(2, "ask", &["bash", "ask.sh"])
    );
    write_rules(g.d.home(), &chat.project, &rules);
    acknowledge(&g.d, &mut c, &chat.project).await;
    for name in ["deny.sh", "ask.sh"] {
        std::fs::write(chat.clone.join(name), "echo ran\n").expect("script");
    }
    let config = cfg(
        vec![ck("denied", "bash deny.sh"), ck("asked", "bash ask.sh")],
        vec![],
    );
    g.set(&mut c, &chat, &config).await;
    for (mode, edit) in [("ask", ("a2", "A2")), ("acceptEdits", ("a3", "A3"))] {
        g.mode(&mut c, &chat, mode).await;
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", edit.0, edit.1)]),
            calls(&[sh("bash deny.sh")]),
            fin("x"),
        ]);
        let ev = g.go(&mut c, &chat).await;
        let shell = of_type(&ev, "toolResult")
            .into_iter()
            .find(|e| e["name"] == "run_shell")
            .expect("the agent's own call");
        assert_eq!(shell["outcome"], "error", "{mode}");
        let said = results_of(&g.d, &chat.id)
            .into_iter()
            .rfind(|(name, _, _)| name == "run_shell")
            .expect("its model copy");
        assert!(
            said.2.contains("permission rules deny this command"),
            "{mode}: the rule is live: {said:?}"
        );
        assert_eq!(end_state(&ev)["state"], "finished", "{mode}");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
    let want = ["denied", "asked", "denied", "asked"].map(|n| (n.to_owned(), "passed".to_owned()));
    assert_eq!(g.outcomes(&chat), want);
}

/// T-O3-19 (C8, P3, Z30): one `gateProgress` per check, each stored before its check runs.
#[tokio::test]
async fn t19_one_progress_record_per_check() {
    let g = G::new("t19");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let records = posix(&g.d.chat_dir(&chat.id).join("messages.jsonl"));
    let count = |name: &str| {
        ck(
            name,
            &format!("grep -c gateProgress '{records}' > {}", g.at(name)),
        )
    };
    g.set(
        &mut c,
        &chat,
        &cfg(vec![count("p1"), count("p2")], vec![count("p3")]),
    )
    .await;
    let ev = g.task(&mut c, &chat, []).await;
    let told: Vec<Value> = of_type(&ev, "gateProgress")
        .into_iter()
        .map(|e| json!([e["layer"], e["name"], e["index"], e["count"]]))
        .collect();
    assert_eq!(
        told,
        [
            json!(["tests", "p1", 1, 2]),
            json!(["tests", "p2", 2, 2]),
            json!(["constraints", "p3", 1, 1]),
        ]
    );
    for (name, seen) in [("p1", "1\n"), ("p2", "2\n"), ("p3", "3\n")] {
        assert_eq!(g.marked_text(name), seen, "{name}");
    }
    g.audit(&chat, &ev);
}

/// T-O3-20 (C9): a mode change during a check doesn't stop it or the next one.
#[tokio::test]
async fn t20_a_mode_change_during_a_check() {
    let g = G::new("t20");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), g.mk("t")], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    g.mode(&mut c, &chat, "acceptEdits").await;
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert!(g.marked("t"));
    assert_eq!(g.finished(&chat)[0]["result"], "passed");
    g.audit(&chat, &ev);
}

/// T-O3-21 (C10, Z23, N12, P2.3 O3, O4): a line per attempted check with these fields only, its output redacted.
#[tokio::test]
async fn t21_the_log_record() {
    let g = G::new("t21");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    std::fs::write(g.mark("k"), format!("key {} end\n", g.d.key)).expect("k");
    let leak = ck("leak", &format!("cat {}; exit 1", g.at("k")));
    g.set(
        &mut c,
        &chat,
        &cfg(vec![pass("p"), leak, g.mk("t")], vec![]),
    )
    .await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    let log = g.logged(&chat);
    assert_eq!(log.len(), 2, "{log:#?}");
    let plain = [
        "durationMs",
        "exitCode",
        "layer",
        "leftoversStopped",
        "name",
        "outcome",
        "output",
        "run",
        "shell",
        "stopped",
        "taskId",
        "timedOut",
        "type",
    ];
    for r in &log {
        let keys: Vec<&str> = r
            .as_object()
            .expect("record")
            .keys()
            .map(String::as_str)
            .filter(|k| !matches!(*k, "v" | "at"))
            .collect();
        assert_eq!(keys, plain, "{r}");
    }
    assert_eq!(log[1]["output"], "key [redacted:svapna key] end\n");
    assert_eq!(
        (&log[1]["exitCode"], &log[1]["run"]),
        (&json!(1), &json!(1))
    );
    assert!(
        g.answers(&chat)[0]
            .1
            .ends_with("\nOutput:\nkey [redacted:svapna key] end\n"),
        "{:?}",
        g.answers(&chat)
    );
    g.audit(&chat, &ev);
}

/// T-O3-21 (C10, P2.3 O3): 2 MiB of output is kept as its first and last 512 KB.
#[tokio::test]
async fn t21_the_log_is_bounded() {
    let g = G::new("t21b");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let big = ck(
        "big",
        "echo FIRST; head -c 2097152 /dev/zero | tr '\\0' 'x' | fold -w 99; echo; echo LAST",
    );
    g.set(&mut c, &chat, &cfg(vec![big], vec![])).await;
    let ev = g.task(&mut c, &chat, []).await;
    let output = word(&g.logged(&chat)[0]["output"]);
    assert!(output.starts_with("FIRST\n") && output.ends_with("\nLAST\n"));
    assert!(output.contains("the log keeps the first and last 512 KB"));
    assert!(
        (1_048_576..1_048_576 + 200).contains(&output.len()),
        "{}",
        output.len()
    );
    g.audit(&chat, &ev);
}
