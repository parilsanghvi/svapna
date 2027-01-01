//! The pipe caller check (C1 to C3): T-P2.4-70 to 73; agent processes are PowerShell probes started by `run_shell`.

use serde_json::{Value, json};
use svapna_agent::shell::{AgentJob, HeldKeys, RunRequest, Timeout};

use crate::h::*;

/// The lines a probe recorded.
fn lines_of(out: &str) -> Vec<String> {
    out.lines().map(str::to_owned).collect()
}

fn refused(out: &str, what: &str) {
    let first = lines_of(out)
        .into_iter()
        .find(|l| l.starts_with("FIRST "))
        .unwrap_or_else(|| panic!("{what}: {out}"));
    let v: Value = serde_json::from_str(first.trim_start_matches("FIRST "))
        .unwrap_or_else(|e| panic!("{what}: {e}: {out}"));
    assert_eq!(v["error"]["code"], -32004, "{what}: {out}");
    assert!(v["id"].is_null(), "{what}: a null id: {out}");
    assert!(
        !out.contains("\"result\""),
        "{what}: nothing answered: {out}"
    );
    assert!(
        !out.contains("-32700") && !out.contains("-32001"),
        "{what}: nothing read: {out}"
    );
}

/// T-P2.4-70, 73: an agent process and its grandchild get one -32004 with a null id before sending anything, then the pipe closes; their hello is never answered; garbage first changes nothing; the test's own client keeps working (C1, C2, N2, P2.4-A3).
#[tokio::test]
async fn t70_agent_processes_refused() {
    let w = World::new("t70");
    let d = start(&w, "t70", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let direct = Probe::new(&w, &d, "direct", &[hello_frame()]);
    let nested = Probe::new(&w, &d, "nested", &[hello_frame()]);
    let garbage = Probe::new(
        &w,
        &d,
        "garbage",
        &[json!("x".repeat(60_000)), hello_frame()],
    );
    let nested_cmd = format!("bash -c \"{}\"", nested.command());
    d.tt.push_all([
        one("run_shell", &json!({ "command": direct.command() })),
        one("run_shell", &json!({ "command": nested_cmd })),
        one("run_shell", &json!({ "command": garbage.command() })),
        say("ok"),
    ]);
    let _ = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    refused(&direct.output(), "direct");
    refused(&nested.output(), "a grandchild through a second shell");
    refused(&garbage.output(), "garbage first (73 a)");
    let r = c.call("chat.list", json!({})).await;
    assert!(r.get("result").is_some(), "the test's client still works");
    assert!(d.daemon.is_running());
}

/// T-P2.4-71: an agent process can't answer a prompt, remove or acknowledge a rule, set a mode, stop a chat or quit the daemon (C2, N2).
#[tokio::test]
async fn t71_agent_processes_can_t_act() {
    let w = World::new("t71");
    let d = start(&w, "t71", &Opts::default());
    let mut c = d.client().await;
    let (x, project, _) = clone_chat(&d, &mut c, &w).await;
    let (y, _, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "allow", &["cargo", "build"])),
    );
    d.tt.push_all([one("run_shell", &json!({ "command": "echo x" }))]);
    let ask = send_to_prompt(&d, &mut c, &x, "permissionAsked").await;
    let side = std::fs::read(rules_side(&d, &project)).expect("side");
    let rules = rules_text(&d, &project);
    let frames: Vec<(&str, Vec<Value>)> = vec![
        (
            "hello-answer",
            vec![
                hello_frame(),
                json!({ "jsonrpc": "2.0", "id": 2, "method": "permission.answer", "params": { "chatId": x, "askId": ask["askId"], "answer": "allowOnce" } }),
            ],
        ),
        (
            "answer",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "permission.answer", "params": { "chatId": x, "askId": ask["askId"], "answer": "allowOnce" } }),
            ],
        ),
        (
            "remove",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "rules.remove", "params": { "projectId": project, "ruleId": rid(1) } }),
            ],
        ),
        (
            "ack",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "rules.acknowledge", "params": { "projectId": project, "hash": null } }),
            ],
        ),
        (
            "mode",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "chat.setMode", "params": { "chatId": x, "mode": "acceptEdits" } }),
            ],
        ),
        (
            "cancel",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "chat.cancel", "params": { "chatId": x } }),
            ],
        ),
        (
            "quit",
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "daemon.shutdown", "params": { "reason": "userQuit" } }),
            ],
        ),
    ];
    let probes: Vec<(&str, Probe)> = frames
        .iter()
        .map(|(name, f)| (*name, Probe::new(&w, &d, name, f)))
        .collect();
    for (_, p) in &probes {
        d.tt.push(one("run_shell", &json!({ "command": p.command() })));
    }
    d.tt.push(say("ok"));
    let _ = run_with(&d, &mut c, &y, always("allowOnce")).await;
    for (name, p) in &probes {
        refused(&p.output(), name);
    }
    assert!(d.daemon.is_running(), "quit refused");
    assert_eq!(rules_text(&d, &project), rules, "rules unchanged");
    assert_eq!(
        std::fs::read(rules_side(&d, &project)).expect("side"),
        side,
        "sidecar unchanged"
    );
    let list = c.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .expect("c")
        .iter()
        .find(|i| i["chatId"] == x)
        .cloned()
        .expect("x");
    assert_eq!(info["mode"], "ask");
    assert_eq!(info["pendingAsk"], true, "the prompt still waits");
    let r = answer(&mut c, &x, &ask, "deny").await;
    assert!(r.get("result").is_some(), "the user can still answer: {r}");
}

/// T-P2.4-72 (e, and the exited row through the check's own test): a client inside a job the test made is served; a process that has exited can't be checked, which the caller check refuses (C1, R3-1).
#[tokio::test]
async fn t72_outside_jobs_and_exited_callers() {
    let w = World::new("t72");
    let d = start(&w, "t72", &Opts::default());
    let mut c = d.client().await;
    let (_, _, clone) = clone_chat(&d, &mut c, &w).await;
    let probe = Probe::new(&w, &d, "ownjob", &[hello_frame()]);
    let shell = d.daemon.shell();
    let job = AgentJob::new().expect("a job of the test's own");
    let command = probe.command();
    let stop = || false;
    let ran = tokio::task::spawn_blocking(move || {
        svapna_agent::shell::run(&RunRequest {
            command: &command,
            shell: &shell,
            workspace: &clone,
            start_folder: "",
            timeout: Timeout {
                requested_seconds: Some(30),
                default_seconds: 30,
                max_seconds: 60,
            },
            held_keys: HeldKeys::Known(&[]),
            agent_job: &job,
            stop: &stop,
            git_login_off: false,
            also_hidden: &[],
        })
    })
    .await
    .expect("join");
    assert!(ran.ok, "{}", ran.model_text);
    let out = probe.output();
    assert!(out.contains("FIRST none"), "not refused: {out}");
    assert!(
        out.lines().any(|l| l.starts_with("REST ")
            && (l.contains("protocolVersion") || l.contains("usage.totals"))),
        "the handshake completed (P1.6 I4 sends usage.totals only after a successful hello): {out}"
    );
    let child = std::process::Command::new(r"C:\Windows\System32\cmd.exe")
        .args(["/d", "/c", "exit 0"])
        .spawn()
        .expect("spawn");
    let pid = child.id();
    let _ = child.wait_with_output();
    assert!(
        d.daemon.is_agent_process(pid).is_err(),
        "an exited caller can't be checked, so it is refused"
    );
    assert!(
        !d.daemon
            .is_agent_process(std::process::id())
            .expect("the test process"),
        "outside the agent job"
    );
}
