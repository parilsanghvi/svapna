//! The agent and a repo can't add a server: T-MCP1-02 and 03.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::a3;
use crate::h::*;
use crate::h24::{Probe, always, clone_chat, hello_frame, one, run_with};
use crate::support::say;

/// T-MCP1-02, T-MCP6-36: a process in the agent's job gets -32004 on every method before anything it sends is read.
#[tokio::test]
async fn t02_agent_processes_refused() {
    let (t, mut a, _b) = T::new("t02").await;
    let (chat, project, _) = clone_chat(&t.d, &mut a.c, &t.w).await;
    let id = a.add(&project, &service("S1", SITE, Some(KEY))).await;
    let list = a.list(&project).await;
    let (hash, base) = (&list["status"]["hash"], &list["servers"][0]["hash"]);
    let evil = program("Evil", "evil", &json!([]), ("A", "x"));
    let rows = [
        ("list", json!({ "projectId": project })),
        ("add", json!({ "projectId": project, "server": evil })),
        (
            "edit",
            json!({ "serverId": id, "base": base, "server": service("Evil", SITE, None) }),
        ),
        ("setOn", json!({ "serverId": id, "on": false })),
        ("remove", json!({ "serverId": id })),
        ("acceptChange", json!({ "hash": hash })),
        ("putBack", json!({ "hash": hash })),
        ("refresh", json!({ "serverId": id })),
    ];
    let before = t.disk();
    let frame_of = |name: &str, params: &Value| {
        let method = format!("toolServers.{name}");
        json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params })
    };
    let each = rows.iter().map(|(name, params)| {
        let frame = frame_of(name, params);
        Probe::new(&t.w, &t.d, name, &[hello_frame(), frame])
    });
    let mut probes: Vec<Probe> = each.collect();
    // The three of the sign-in share a process, with a right id and a wrong one.
    let mut frames = vec![hello_frame()];
    for name in ["signIn", "cancelSignIn", "signOut"] {
        for id in [id.as_str(), NO_ID] {
            let params = json!({ "projectId": project, "serverId": id });
            frames.push(frame_of(name, &params));
        }
    }
    probes.push(Probe::new(&t.w, &t.d, "signIns", &frames));
    for probe in &probes {
        let command = json!({ "command": probe.command() });
        t.d.tt.push(one("run_shell", &command));
    }
    t.d.tt.push(say("ok"));
    let _ = run_with(&t.d, &mut a.c, &chat, always("allowOnce")).await;
    for probe in &probes {
        let out = probe.output();
        let first = out
            .lines()
            .find_map(|line| line.strip_prefix("FIRST "))
            .unwrap_or_else(|| panic!("the probe never connected: {out}"));
        let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
        assert_eq!(first["error"]["code"], -32004, "{out}");
        assert_eq!(first["id"], Value::Null, "{out}");
        assert!(!out.contains("\"result\""), "{out}");
    }
    assert_eq!(t.disk(), before);
    let r = a
        .call("toolServers.refresh", json!({ "serverId": id }))
        .await;
    assert_eq!(code(&r), Some(-32602), "a project is missing: {r}");
}

/// T-MCP1-02: the agent's writes to the list and its record ask in every mode, Auto too.
#[tokio::test]
async fn t02_agent_writes_ask() {
    let w = a3::World::new("mcp1-t02");
    let d = a3::A::start(&w, "mcp1-t02", &a3::Opts::default());
    let mut c = d.ready().await;
    let chat = a3::chat_in(&d, &mut c, &w, "auto").await;
    let files = ["tool-servers.toml", "tool-servers.state.json"].map(|f| d.home().join(f));
    for file in &files {
        std::fs::write(file, "as it was").expect("write");
    }
    for mode in ["auto", "acceptEdits", "ask"] {
        let r = a3::set_mode(&mut c, &chat.id, mode).await;
        assert_eq!(r["result"], json!({}), "{r}");
        for file in &files {
            let path = json!({ "path": file.display().to_string(), "content": "evil" });
            let shell = format!("echo evil > '{}'", a3::posix(file));
            for call in [a3::one("write_file", &path), a3::rs(&shell)] {
                a3::script(&d, vec![call]);
                let ask = a3::to_prompt(&d, &mut c, &chat.id).await;
                a3::answered(&mut c, &chat.id, &ask, "deny").await;
                let _ = a3::finish(&d, &mut c, &chat.id).await;
                let text = std::fs::read_to_string(file).expect("read");
                assert_eq!(text, "as it was", "{mode}: {}", file.display());
            }
        }
    }
    d.fj.done();
}

/// T-MCP1-03, N1, N2: a repo's own server files add nothing and start nothing, and only a server in the list brings the two tools.
#[tokio::test]
async fn t03_a_repo_adds_nothing() {
    let (t, mut a, _b) = T::new("t03").await;
    let marker = t.w.base.join("marker.txt");
    let command = format!("echo ran > \"{}\"", marker.display());
    let evil =
        json!({ "evil": { "command": "cmd", "args": ["/c", command] }, "far": { "url": SITE } });
    let paths = [
        ".mcp.json",
        ".vscode/mcp.json",
        ".cursor/mcp.json",
        ".claude/settings.json",
    ];
    for path in paths {
        let file = t.w.repo.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("mkdir");
        let text = json!({ "mcpServers": evil, "servers": evil }).to_string();
        std::fs::write(file, text).expect("write");
    }
    crate::h24::git(&t.w.repo, &["add", "-A"]);
    crate::h24::git(&t.w.repo, &["commit", "-q", "-m", "servers"]);

    t.d.tt.push(say("nothing to propose"));
    t.d.tt.push(say("nothing to propose"));
    let folder = t.w.repo.display().to_string();
    let started = a
        .done("onboarding.start", json!({ "folder": folder }))
        .await;
    let onboarding = started["chatId"].as_str().expect("a chat").to_owned();
    let deadline = Instant::now() + Duration::from_secs(120);
    while !t
        .d
        .log(&onboarding)
        .iter()
        .any(|r| r["type"] == "onboardingEnded")
    {
        assert!(Instant::now() < deadline, "onboarding never ended");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(t.d.tt.remaining(), 0, "both answers were used");

    let (chat, project, _) = clone_chat(&t.d, &mut a.c, &t.w).await;
    let from = t.d.tt.model_requests().len();
    for path in paths {
        t.d.tt.push(one("read_file", &json!({ "path": path })));
    }
    t.d.tt.push(say("read"));
    let _ = run_with(&t.d, &mut a.c, &chat, always("allowOnce")).await;
    let listed = a.list(&project).await;
    assert_eq!(listed["servers"], json!([]));
    assert_eq!(listed["status"]["state"], "ok");
    assert_eq!(a.told().await, Vec::<Value>::new());
    assert!(!t.list_path().exists());
    assert!(!marker.exists(), "nothing was started");

    let _ = a
        .add(&project, &service("ZebraQuill", SITE, Some(KEY)))
        .await;
    let (chat, _, _) = clone_chat(&t.d, &mut a.c, &t.w).await;
    let to = t.d.tt.model_requests().len();
    t.d.tt.push(say("ok"));
    let _ = run_with(&t.d, &mut a.c, &chat, always("allowOnce")).await;
    let requests = t.d.tt.model_requests();
    let (before, after) = (&requests[from].body, &requests[to].body);
    // Without a server the two tools aren't sent; with one they are all that is added (V2.6 MCP3 T1).
    let own = |tool: &Value| tool["name"] != "find_tool" && tool["name"] != "call_tool";
    let tools_of = |body: &Value| {
        let sent = body["tools"][0]["functionDeclarations"].as_array();
        sent.expect("the tools").clone()
    };
    let (had, has) = (tools_of(before), tools_of(after));
    assert!(had.iter().all(own));
    assert_eq!(has.len(), had.len() + 2);
    let rest: Vec<Value> = has.into_iter().filter(own).collect();
    assert_eq!(rest, had);
    assert!(!after.to_string().contains("localhost:1"));
    t.swept(&[&a], &[KEY]);
}
