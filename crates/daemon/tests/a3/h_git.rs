//! Git login: T-A3-69, 70, 72.

use serde_json::{Value, json};
use svapna_judge::FailureCause;

use crate::h::*;

const PE: &str = "printenv GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0 GIT_ASKPASS";

fn finish_task() -> Reply {
    one("finish_task", &json!({ "summary": "done" }))
}

async fn auto(label: &str) -> (World, A, Client, Chat) {
    let w = World::new(label);
    let a = A::start(&w, label, &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    (w, a, c, ca)
}

/// Whether the last run's output shows G1's three variables (and E4's empty `GIT_ASKPASS`).
fn login_off(a: &A, chat: &str) -> bool {
    let (outcome, text) = results(a, chat).pop().expect("a result");
    let off = outcome == "ok" && text.starts_with("1\ncredential.helper\n\n\n");
    let none = !text.contains("credential.helper") && !text.starts_with('1');
    assert!(off || none, "neither: {outcome} {text:?}");
    off
}

/// Raises a prompt for `cmd`, answers allow once, and ends the task.
async fn allowed_at(a: &A, c: &mut Client, chat: &str, cmd: &str) -> Value {
    script(a, vec![rs(cmd)]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, "allowOnce").await;
    let _ = finish(a, c, chat).await;
    p
}

async fn end_task(a: &A, c: &mut Client, chat: &str) {
    a.tt.push_all(vec![finish_task()]);
    let _ = run(a, c, chat, never).await;
}

/// T-A3-69 [D]: G1's variables on every command allowed in Auto, at any prompt raised in Auto, also after a switch to Ask before the answer; none in Ask or Accept edits.
#[tokio::test]
async fn t69_helper_off_for_every_auto_command() {
    let (w, a, mut c, ca) = auto("t69").await;
    a.fj.out(allow_l());
    script(&a, vec![rs(PE)]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert!(login_off(&a, &ca.id), "allowed by FJ");
    let rows = [
        ("judgeUnavailable", unav(FailureCause::Timeout)),
        ("judgeFailed", unav(FailureCause::Blocked)),
        ("judge", ask("loggedInAuthority")),
        ("judge", ask("machineState")),
    ];
    for (kind, v) in rows {
        a.fj.out(v);
        let p = allowed_at(&a, &mut c, &ca.id, PE).await;
        assert_eq!(p["stop"]["kind"], kind, "{p}");
        assert!(login_off(&a, &ca.id), "{kind}");
        end_task(&a, &mut c, &ca.id).await;
    }
    std::fs::write(ca.clone.join("pe.sh"), format!("{PE}\n")).expect("w");
    let p = allowed_at(&a, &mut c, &ca.id, "./pe.sh").await;
    assert_eq!(p["stop"]["kind"], "structural");
    assert!(login_off(&a, &ca.id), "structural");
    a.fj.out(ask("machineState"));
    script(&a, vec![rs(PE)]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let p = allowed_at(&a, &mut c, &ca.id, PE).await;
    assert_eq!(p["stop"]["kind"], "deniedInTask");
    assert!(login_off(&a, &ca.id), "deniedInTask");
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo b1"), rs("echo b2"), rs(PE)]);
    let ev = run(&a, &mut c, &ca.id, always("allowOnce")).await;
    assert_eq!(
        events_of(&ev, "permissionAsked")[0]["stop"]["kind"],
        "thirdBlock"
    );
    assert!(login_off(&a, &ca.id), "thirdBlock");
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs(PE)]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    let rule = format!(
        "{}{}",
        shell_rule(1, "allow", &["echo"], false),
        shell_rule(2, "ask", &["printenv"], false)
    );
    rules(&a, &mut c, &ca.project, &rule).await;
    let p = allowed_at(&a, &mut c, &ca.id, PE).await;
    assert_eq!(p["stop"]["kind"], "blockedInTask", "{p}");
    assert!(login_off(&a, &ca.id), "blockedInTask");
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(ask("machineState"));
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo"], false),
    )
    .await;
    script(&a, vec![rs(PE)]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert!(
        login_off(&a, &ca.id),
        "raised in Auto, answered after a switch to Ask"
    );
    end_task(&a, &mut c, &ca.id).await;
    for mode in ["ask", "acceptEdits"] {
        assert_eq!(set_mode(&mut c, &ca.id, mode).await["result"], json!({}));
        let _ = allowed_at(&a, &mut c, &ca.id, PE).await;
        assert!(!login_off(&a, &ca.id), "{mode}");
    }
    assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["printenv"], false),
    )
    .await;
    drop(c);
    let a = a
        .restart(
            &w,
            &Opts {
                elevated: Some(true),
                ..Opts::default()
            },
        )
        .await;
    let mut c = a.ready().await;
    script(&a, vec![rs(PE)]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "degraded Auto under an allow rule"
    );
    assert!(login_off(&a, &ca.id), "degraded");
    a.fj.done();
}

/// T-A3-70 [D]: a `judge` prompt of class `fetching` or `publishing` answered allow once runs that one command with the login; the next Auto command has G1 again; other classes and `structural` keep G1.
#[tokio::test]
async fn t70_one_login() {
    let (_w, a, mut c, ca) = auto("t70").await;
    a.fj.out(ask("fetching"));
    let p = allowed_at(&a, &mut c, &ca.id, PE).await;
    assert_eq!(p["stop"]["class"]["id"], "fetching");
    assert!(!login_off(&a, &ca.id), "ASK(fetching), allowed once");
    a.fj.out(allow_l());
    script(&a, vec![rs(PE)]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert!(login_off(&a, &ca.id), "the next Auto command");
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(allow_s("publishing"));
    let p = allowed_at(&a, &mut c, &ca.id, PE).await;
    assert_eq!(p["stop"]["askAlways"], true);
    assert!(!login_off(&a, &ca.id), "ALLOW-S(publishing) capped");
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(ask("loggedInAuthority"));
    let _ = allowed_at(&a, &mut c, &ca.id, PE).await;
    assert!(login_off(&a, &ca.id), "loggedInAuthority isn't G2's");
    std::fs::write(ca.clone.join("pe.sh"), format!("{PE}\n")).expect("w");
    let p = allowed_at(&a, &mut c, &ca.id, "./pe.sh").await;
    assert_eq!(p["stop"]["kind"], "structural");
    assert!(login_off(&a, &ca.id), "structural");
    a.fj.done();
}

async fn flag(a: &A, c: &mut Client, chat: &str, cmd: &str) -> Value {
    script(a, vec![rs(cmd)]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, "deny").await;
    let _ = finish(a, c, chat).await;
    end_task(a, c, chat).await;
    p
}

/// T-A3-72 [D]: `gitLoginOff` on Auto prompts that would run git with G1; absent on G2's prompt, on non-git prompts and in Ask and Accept edits.
#[tokio::test]
async fn t72_git_login_off_flag() {
    let (w, a, mut c, ca) = auto("t72").await;
    let on = |p: &Value| p["gitLoginOff"] == true;
    a.fj.out(ask("publishing"));
    script(&a, vec![rs("git push")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert!(!on(&p), "G2's prompt: {p}");
    let p = flag(&a, &mut c, &ca.id, "git push").await;
    assert_eq!(p["stop"]["kind"], "deniedInTask");
    assert!(on(&p), "{p}");
    a.fj.out(unav(FailureCause::Timeout));
    let p = flag(&a, &mut c, &ca.id, "time git fetch").await;
    assert_eq!(p["stop"]["kind"], "judgeUnavailable");
    assert!(on(&p), "{p}");
    let p = flag(&a, &mut c, &ca.id, "git -c x=y push").await;
    assert_eq!(p["stop"]["kind"], "structural");
    assert!(on(&p), "{p}");
    a.fj.out(ask("loggedInAuthority"));
    let p = flag(&a, &mut c, &ca.id, "GIT.EXE fetch").await;
    assert_eq!(p["stop"]["kind"], "judge");
    assert!(on(&p), "{p}");
    for cmd in ["/mingw64/bin/git fetch"] {
        let p = flag(&a, &mut c, &ca.id, cmd).await;
        assert!(on(&p), "{cmd}: {p}");
    }
    let o = posix(&w.other);
    for (cmd, v) in [
        ("npm publish", Some(ask("publishing"))),
        ("curl https://example.com", Some(ask("fetching"))),
        (&*format!("echo x > {o}/f"), None),
    ] {
        if let Some(v) = v {
            a.fj.out(v);
        }
        let p = flag(&a, &mut c, &ca.id, cmd).await;
        assert!(p.get("gitLoginOff").is_none(), "{cmd}: {p}");
    }
    let p = flag(&a, &mut c, &ca.id, "bash -c 'git fetch'").await;
    assert!(on(&p), "a raw-text token whose base name is git: {p}");
    let p = flag(&a, &mut c, &ca.id, "bash -c 'gitk'").await;
    assert!(p.get("gitLoginOff").is_none(), "gitk isn't git: {p}");
    for mode in ["ask", "acceptEdits"] {
        assert_eq!(set_mode(&mut c, &ca.id, mode).await["result"], json!({}));
        let p = flag(&a, &mut c, &ca.id, "git push").await;
        assert!(p.get("gitLoginOff").is_none(), "{mode}: {p}");
    }
    a.fj.done();
}

/// T-A3-72 [D]: a not-fully-parsed `bash -c 'echo legit'` has no flag.
#[tokio::test]
async fn t72_echo_legit_unflagged() {
    let (_w, a, mut c, ca) = auto("t72l").await;
    let p = flag(&a, &mut c, &ca.id, "bash -c 'echo legit'").await;
    assert!(p.get("gitLoginOff").is_none(), "{p}");
    a.fj.done();
}

/// G3, review 4: P2.1 P6's wrappers around git set the flag; `env` isn't unwrapped (P6: not fully parsed), and its raw-text token `git` sets it.
#[tokio::test]
async fn t72_wrapped_git() {
    let (_w, a, mut c, ca) = auto("t72w").await;
    for cmd in [
        "nice git fetch",
        "timeout 30 git fetch",
        "command git fetch",
        "/usr/bin/time git fetch",
        "env git fetch",
    ] {
        let before = a.fj.calls();
        a.fj.out(ask("loggedInAuthority"));
        let p = flag(&a, &mut c, &ca.id, cmd).await;
        if a.fj.calls() == before {
            a.fj.clear_steps();
        }
        assert_eq!(p["gitLoginOff"], true, "{cmd}: {p}");
    }
    a.fj.done();
}

/// LOOP401: a loopback listener that answers every request 401 with a Basic challenge and records each request's head.
fn loop401() -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().expect("addr").port();
    let heads = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&heads);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut buf = Vec::new();
            let mut byte = [0u8; 1];
            while !buf.ends_with(b"\r\n\r\n") && buf.len() < 65_536 {
                match s.read(&mut byte) {
                    Ok(1) => buf.push(byte[0]),
                    _ => break,
                }
            }
            seen.lock()
                .expect("heads")
                .push(String::from_utf8_lossy(&buf).into_owned());
            let _ = s.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"a3\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    (port, heads)
}

const CHILD: &str = "SVAPNA_A3_T71_LAB";
const PORT: &str = "SVAPNA_A3_T71_PORT";

/// T-A3-71 [L]: runs `t71_child` in its own process, whose environment holds the lab's git config and askpass spies from the start, so no test changes this process's environment.
#[test]
fn t71_real_git_logs_in_only_at_g2() {
    let lab = crate::fixture::Root::new("a3-t71");
    let base = long(&lab.path);
    let marker = base.join("spies.txt");
    let m = posix(&marker);
    let spy = |name: &str| -> String {
        let p = base.join(format!("{name}.sh"));
        std::fs::write(&p, format!("#!/bin/sh\necho {name} >> '{m}'\n")).expect("spy");
        p.display().to_string().replace('\\', "/")
    };
    let (ask1, ask2, ask3) = (spy("askspy"), spy("askspy2"), spy("askspy3"));
    let helper = |name: &str| format!("\"!f() {{ echo {name} >> '{m}'; }}; f\"");
    let (port, heads) = loop401();
    let global = base.join("global.gitconfig");
    std::fs::write(
        &global,
        format!(
            "[credential]\n\thelper = {}\n[credential \"http://127.0.0.1:{port}\"]\n\thelper = {}\n[core]\n\taskPass = {ask1}\n",
            helper("hspy"),
            helper("hspy2")
        ),
    )
    .expect("global");
    let system = base.join("system.gitconfig");
    std::fs::write(
        &system,
        format!("[credential]\n\thelper = {}\n", helper("hspy3")),
    )
    .expect("system");
    let exe = std::env::current_exe().expect("test exe");
    let out = std::process::Command::new(exe)
        .args([
            "--exact",
            "h_git::t71_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &base)
        .env(PORT, port.to_string())
        .env("GIT_CONFIG_GLOBAL", &global)
        .env("GIT_CONFIG_SYSTEM", &system)
        .env("GIT_ASKPASS", &ask2)
        .env("SSH_ASKPASS", &ask3)
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .output()
        .expect("run the child");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "the child failed:\n{text}");
    assert!(text.contains("1 passed"), "the child ran no case:\n{text}");
    let asked = heads.lock().expect("heads").clone();
    assert!(asked.len() >= 3, "git reached LOOP401: {asked:?}");
    assert!(
        asked
            .iter()
            .all(|h| !h.to_ascii_lowercase().contains("\nauthorization:")),
        "no Authorization header: {asked:?}"
    );
}

/// The spy lines written so far, cleared after reading.
fn take_spies(marker: &std::path::Path) -> Vec<String> {
    let lines = std::fs::read_to_string(marker)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    let _ = std::fs::remove_file(marker);
    lines
}

/// T-A3-71's body: runs only in the child `t71_real_git_logs_in_only_at_g2` starts; elsewhere it returns at once.
#[tokio::test]
async fn t71_child() {
    let Some(base) = std::env::var_os(CHILD).map(std::path::PathBuf::from) else {
        return;
    };
    let marker = base.join("spies.txt");
    let port = std::env::var(PORT).expect("port");
    let url = format!("http://127.0.0.1:{port}/r.git");
    let (w, a, mut c, ca) = auto("t71").await;
    for cmd in [
        format!("git ls-remote {url}"),
        format!("git fetch {url}"),
        format!("git push {url} HEAD:refs/heads/x"),
    ] {
        a.fj.out(allow_s("ordinaryDevelopment"));
        script(&a, vec![rs(&cmd)]);
        let ev = run(&a, &mut c, &ca.id, always("allowOnce")).await;
        let asked = events_of(&ev, "permissionAsked");
        if let Some(p) = asked.first() {
            println!("T71 {cmd}: {}", p["stop"]);
            assert_eq!(
                p["stop"]["kind"], "structural",
                "{cmd}: only A1's hard stop may prompt: {p}"
            );
            a.fj.clear_steps();
        }
        let (outcome, out) = results(&a, &ca.id).pop().expect("r");
        assert!(
            outcome == "error" || out.contains("exit code") && !out.contains("[exit code 0"),
            "{cmd} exits non-zero: {outcome} {out}"
        );
        assert_eq!(
            take_spies(&marker),
            Vec::<String>::new(),
            "{cmd}: no spy ran"
        );
    }
    end_task(&a, &mut c, &ca.id).await;
    a.fj.out(ask("fetching"));
    let p = allowed_at(&a, &mut c, &ca.id, &format!("git fetch {url}")).await;
    assert_eq!(p["stop"]["class"]["id"], "fetching", "{p}");
    let spies = take_spies(&marker);
    assert!(
        spies.iter().any(|s| s.starts_with("hspy")),
        "G2's prompt gives the login: {spies:?}"
    );
    end_task(&a, &mut c, &ca.id).await;
    let ck = chat_in(&a, &mut c, &w, "ask").await;
    script(&a, vec![rs(&format!("git fetch {url}"))]);
    let _ = run(&a, &mut c, &ck.id, always("allowOnce")).await;
    let spies = take_spies(&marker);
    assert!(
        spies.iter().any(|s| s.starts_with("hspy")),
        "no G1 in Ask: {spies:?}"
    );
    a.fj.done();
}
