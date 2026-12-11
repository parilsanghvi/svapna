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
