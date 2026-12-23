//! Project methods and config warnings over the pipe (T-P1.2-47, 56, 59, 60, 65, 67, 79, 80, 82, 85, 86, 99, 118, 122).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::support::{
    PROTO, Raw, Read, TempDir, TestDaemon, code, hello_params, log_text, read_token, request,
    wait_for,
};

/// The real git, for building fixtures, isolated from user and system config.
fn git(dir: &Path, args: &[&str]) -> String {
    let exe = svapna_store::locate_git(&svapna_store::GitLocatorInputs::from_system())
        .expect("git is required");
    let cfg = dir.parent().unwrap_or(dir).join("fixture.gitconfig");
    if !cfg.exists() {
        std::fs::write(&cfg, "[init]\n\tdefaultBranch = main\n").expect("gitconfig");
    }
    let mut cmd = Command::new(exe);
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let out = cmd
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", &cfg)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .stdin(Stdio::null())
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn repo(dir: &Path, commit: &str) -> PathBuf {
    std::fs::create_dir_all(dir).expect("repo dir");
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join(format!("{commit}.txt")), commit).expect("file");
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", commit]);
    dir.to_path_buf()
}

fn remove_repo(p: &Path) {
    let _ = Command::new("cmd")
        .args(["/d", "/c", "rd", "/s", "/q"])
        .arg(p)
        .status();
    assert!(!p.exists(), "could not remove {}", p.display());
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Sends a request and collects every notification until its response.
async fn call(raw: &mut Raw, id: i64, method: &str, params: Value) -> (Vec<Value>, Value) {
    raw.send_json(&request(id, method, params)).await;
    let mut notes = Vec::new();
    loop {
        let v = raw.recv().await;
        if v.get("id").is_some() {
            assert_eq!(v["id"], json!(id), "{v}");
            return (notes, v);
        }
        notes.push(v);
    }
}

/// Handshakes and returns the notifications that follow within `wait`.
async fn hello_and_notes(d: &TestDaemon, wait: Duration) -> (Raw, Vec<Value>) {
    let mut raw = d.raw().await;
    let r = raw.hello(&d.token()).await;
    assert!(r.get("result").is_some(), "{r}");
    let mut notes = Vec::new();
    while let Read::Line(l) = raw.read(wait).await {
        notes.push(serde_json::from_str(&l).expect("json"));
    }
    (raw, notes)
}

fn by_method<'a>(notes: &'a [Value], m: &str) -> Vec<&'a Value> {
    notes.iter().filter(|n| n["method"] == json!(m)).collect()
}

fn reason(r: &Value) -> Option<&str> {
    r["error"]["data"]["reason"].as_str()
}

async fn quit(raw: &mut Raw, d: &mut TestDaemon) {
    let r = raw
        .call(
            "daemon.shutdown",
            json!({ "reason": "userQuit", "clientVersion": super::support::this_version() }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    d.wait_exit(Duration::from_secs(5)).expect("exit");
}

/// T-P1.2-56: `daemon.configWarning { keys }` follows each hello, not for a clean config, never with values (C3, S1, S14, S43).
#[tokio::test]
async fn t56_config_warning_every_connection() {
    let home = TempDir::new("t56");
    std::fs::write(
        home.join("config.toml"),
        "[shell]\ntimeout_seconds = 9999\n[agent]\nlayer1_retries = \"SECRETVALUE\"\n",
    )
    .expect("config");
    let d = TestDaemon::start(&home.path);
    let mut silent = d.raw().await;
    for _ in 0..2 {
        let (_raw, notes) = hello_and_notes(&d, Duration::from_millis(500)).await;
        let w = by_method(&notes, "daemon.configWarning");
        assert_eq!(w.len(), 1, "{notes:?}");
        let mut keys: Vec<String> =
            serde_json::from_value(w[0]["params"]["keys"].clone()).expect("keys");
        keys.sort();
        assert_eq!(keys, vec!["agent.layer1_retries", "shell.timeout_seconds"]);
        assert_eq!(w[0]["params"]["unreadable"], json!(false));
        let text = w[0].to_string();
        assert!(
            !text.contains("SECRETVALUE") && !text.contains("9999"),
            "{text}"
        );
    }
    assert_eq!(
        silent.read(Duration::from_millis(300)).await,
        Read::Timeout,
        "notification before a handshake"
    );
    let clean = TempDir::new("t56-clean");
    let d2 = TestDaemon::start(&clean.path);
    let (_raw, notes) = hello_and_notes(&d2, Duration::from_millis(500)).await;
    assert!(
        by_method(&notes, "daemon.configWarning").is_empty(),
        "{notes:?}"
    );
}

/// T-P1.2-60 (b) over the pipe: an unreadable `config.toml` gives `unreadable: true` and no keys (S12, S43).
#[tokio::test]
async fn t60_unreadable_config_over_pipe() {
    let home = TempDir::new("t60");
    std::fs::write(
        home.join("config.toml"),
        "[agent]\nlayer1_retries = \"unclosed\n",
    )
    .expect("config");
    let d = TestDaemon::start(&home.path);
    let (_raw, notes) = hello_and_notes(&d, Duration::from_millis(500)).await;
    let w = by_method(&notes, "daemon.configWarning");
    assert_eq!(w.len(), 1, "{notes:?}");
    assert_eq!(w[0]["params"]["unreadable"], json!(true));
    assert_eq!(w[0]["params"]["keys"], json!([]));
}

/// T-P1.2-59: a config change takes effect after a restart, not before (C1).
#[tokio::test]
async fn t59_config_after_restart() {
    let home = TempDir::new("t59");
    let cfg = home.join("config.toml");
    std::fs::write(&cfg, "[agent]\nlayer1_retries = 99\n").expect("config");
    let mut d = TestDaemon::start(&home.path);
    // The pipe exists before the config is read, so only an answered handshake shows the start is over.
    drop(hello_and_notes(&d, Duration::from_millis(100)).await);
    std::fs::write(&cfg, "[agent]\nlayer1_retries = 3\n").expect("fix");
    let (mut raw, notes) = hello_and_notes(&d, Duration::from_millis(500)).await;
    assert_eq!(
        by_method(&notes, "daemon.configWarning").len(),
        1,
        "file re-read while running"
    );
    quit(&mut raw, &mut d).await;
    let d = TestDaemon::start(&home.path);
    let (_raw, notes) = hello_and_notes(&d, Duration::from_millis(500)).await;
    assert!(
        by_method(&notes, "daemon.configWarning").is_empty(),
        "{notes:?}"
    );
}

/// T-P1.2-61, 65, 67, 82, 86 and 118 over the pipe: resolve results, the ask, answers and their errors (S1, S17, S37).
#[tokio::test]
async fn t65_ask_flow_over_pipe() {
    let home = TempDir::new("t65p");
    let repos = TempDir::new("t65p-repos");
    let p = repo(&repos.join("P"), "a1");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let (notes, r) = call(&mut raw, 1, "project.resolve", json!({ "folder": s(&p) })).await;
    let x = r["result"]["projectId"]
        .as_str()
        .expect("projectId")
        .to_owned();
    assert!(
        r["result"].get("askId").is_none() && r["result"].get("state").is_none(),
        "{r}"
    );
    assert!(notes.is_empty(), "{notes:?}");
    let (_, again) = call(&mut raw, 2, "project.resolve", json!({ "folder": s(&p) })).await;
    assert_eq!(again["result"]["projectId"], json!(x));

    // Replace the repo: an ask (an unknown extra field is ignored).
    remove_repo(&p);
    repo(&p, "b1");
    let (notes, r) = call(
        &mut raw,
        3,
        "project.resolve",
        json!({ "folder": s(&p), "extra": 1 }),
    )
    .await;
    let ask_id = r["result"]["askId"].as_str().expect("askId").to_owned();
    assert!(r["result"].get("projectId").is_none(), "{r}");
    let asks = by_method(&notes, "project.ask");
    assert_eq!(asks.len(), 1, "{notes:?}");
    let params = &asks[0]["params"];
    assert_eq!(params["askId"], json!(ask_id));
    assert_eq!(params["folder"], json!(s(&p)));
    assert_eq!(params["candidates"][0]["projectId"], json!(x));
    assert!(params["candidates"][0]["lastKnownPath"].is_string());
    // S17: picking again re-sends the same ask.
    let (notes, r) = call(&mut raw, 4, "project.resolve", json!({ "folder": s(&p) })).await;
    assert_eq!(r["result"]["askId"], json!(ask_id));
    assert_eq!(by_method(&notes, "project.ask").len(), 1);

    // Errors (S37).
    for (id, params, want) in [
        (
            5,
            json!({ "askId": ask_id, "choice": "019ad000-0000-7000-8000-00000000beef" }),
            "invalidChoice",
        ),
        (
            6,
            json!({ "askId": ask_id, "choice": "../x" }),
            "invalidChoice",
        ),
        (7, json!({ "askId": "nope", "choice": "new" }), "unknownAsk"),
    ] {
        let (_, r) = call(&mut raw, id, "project.answer", params).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert_eq!(reason(&r), Some(want), "{r}");
    }
    let file = repos.join("file.txt");
    std::fs::write(&file, "x").expect("file");
    for (id, folder, want) in [
        (8, s(&repos.join("missing")), "folderNotFound"),
        (9, s(&file), "notAFolder"),
        (10, "relative\\dir".to_owned(), "folderNotFound"),
    ] {
        let (_, r) = call(&mut raw, id, "project.resolve", json!({ "folder": folder })).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert_eq!(reason(&r), Some(want), "{r}");
    }
    // Malformed params (T-P1.2-118).
    for (id, params) in [
        (11, json!({})),
        (12, json!({ "folder": 5 })),
        (13, json!([])),
    ] {
        let (_, r) = call(&mut raw, id, "project.resolve", params).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
    }
    let (_, r) = call(
        &mut raw,
        14,
        "project.answer",
        json!({ "askId": ask_id, "choice": x }),
    )
    .await;
    assert_eq!(r["result"]["projectId"], json!(x), "{r}");
    let (_, r) = call(
        &mut raw,
        15,
        "project.answer",
        json!({ "askId": ask_id, "choice": x }),
    )
    .await;
    assert_eq!(reason(&r), Some("unknownAsk"), "answered twice: {r}");
    let (_, r) = call(&mut raw, 16, "project.resolve", json!({ "folder": s(&p) })).await;
    assert_eq!(r["result"]["projectId"], json!(x));
}

/// T-P1.2-85: a pending ask survives a dropped connection, but not a daemon restart (S17).
#[tokio::test]
async fn t85_pending_ask_across_connections() {
    let home = TempDir::new("t85p");
    let repos = TempDir::new("t85p-repos");
    let p = repo(&repos.join("P"), "a1");
    let mut d = TestDaemon::start(&home.path);
    let mut c1 = d.ready().await;
    call(&mut c1, 1, "project.resolve", json!({ "folder": s(&p) })).await;
    remove_repo(&p);
    repo(&p, "b1");
    let (_, r) = call(&mut c1, 2, "project.resolve", json!({ "folder": s(&p) })).await;
    let ask_id = r["result"]["askId"].as_str().expect("ask").to_owned();
    drop(c1);
    let mut c2 = d.ready().await;
    let (notes, r) = call(&mut c2, 1, "project.resolve", json!({ "folder": s(&p) })).await;
    assert_eq!(r["result"]["askId"], json!(ask_id));
    assert_eq!(by_method(&notes, "project.ask").len(), 1);
    // Restart: the old ask is gone, the next pick asks again.
    quit(&mut c2, &mut d).await;
    let d = TestDaemon::start(&home.path);
    let mut c3 = d.ready().await;
    let (_, r) = call(
        &mut c3,
        1,
        "project.answer",
        json!({ "askId": ask_id, "choice": "new" }),
    )
    .await;
    assert_eq!(reason(&r), Some("unknownAsk"), "{r}");
    let (_, r) = call(&mut c3, 2, "project.resolve", json!({ "folder": s(&p) })).await;
    let new_ask = r["result"]["askId"].as_str().expect("asks again");
    assert_ne!(new_ask, ask_id);
}

/// T-P1.2-137: a repo that isn't local answers and warns `notLocal`, and no path from its git data goes out or is logged (S28, S1).
#[tokio::test]
async fn t137_not_local_over_the_pipe() {
    let home = TempDir::new("t137");
    let repos = TempDir::new("t137-repos");
    let p = repo(&repos.join("P"), "a1");
    let config = p.join(".git").join("config");
    let named = "a-name-only-the-settings-have";
    let form = s(&p).replace('\\', "/");
    let good = std::fs::read_to_string(&config).expect("settings");
    let text = format!("{good}[include]\n\tpath = \"//?/{form}/{named}\"\n");
    std::fs::write(&config, text).expect("settings");
    let d = TestDaemon::start(&home.path);
    let mut c = d.ready().await;
    let (notes, r) = call(&mut c, 1, "project.resolve", json!({ "folder": s(&p) })).await;
    let id = r["result"]["projectId"].as_str().expect("a project");
    assert_eq!(r["result"], json!({ "projectId": id, "state": "notLocal" }));
    let warnings = by_method(&notes, "project.warning");
    assert_eq!(warnings.len(), 1, "{notes:?}");
    assert_eq!(
        warnings[0]["params"],
        json!({ "folder": s(&p), "state": "notLocal" })
    );
    assert_eq!(project_roots(&home.path, id), Vec::<String>::new());
    let log = log_text(&home.path);
    assert!(log.contains("notLocal"), "{log}");
    for text in [&log, &r.to_string(), &notes[0].to_string()] {
        assert!(!text.contains(named), "{text}");
    }
    let types =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/generated/FolderGitState.ts");
    let types = std::fs::read_to_string(types).expect("the generated type");
    assert!(types.contains("\"notLocal\""), "{types}");
}

/// T-P1.2-118: project methods are refused before the handshake (-32001) and on a -32003 connection (N1, H4).
#[tokio::test]
async fn t118_project_methods_need_handshake() {
    let home = TempDir::new("t118");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.raw().await;
    raw.send_json(&request(1, "project.resolve", json!({ "folder": "C:\\" })))
        .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32001), "{r}");
    assert!(raw.eof_within(Duration::from_secs(2)).await);
    let mut raw = d.raw().await;
    let token = read_token(&home.path).expect("token");
    raw.send_json(&request(2, "daemon.hello", hello_params(&token, PROTO + 1)))
        .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32003), "{r}");
    raw.send_json(&request(3, "project.resolve", json!({ "folder": "C:\\" })))
        .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32003), "{r}");
    raw.send_json(&request(
        4,
        "project.answer",
        json!({ "askId": "a", "choice": "new" }),
    ))
    .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32003), "{r}");
}

/// T-P1.2-122 and 104 over the pipe: a damaged, newer or locked project file answers -32010; the connection stays usable (S37, S43).
#[tokio::test]
async fn t122_store_damaged_reasons() {
    for (kind, want) in [
        ("damaged", "damaged"),
        ("newer", "newerFormat"),
        ("locked", "locked"),
    ] {
        let home = TempDir::new("t122");
        let repos = TempDir::new("t122-repos");
        let p = repo(&repos.join("P"), "a1");
        let d = TestDaemon::start(&home.path);
        let mut raw = d.ready().await;
        let (_, r) = call(&mut raw, 1, "project.resolve", json!({ "folder": s(&p) })).await;
        let id = r["result"]["projectId"].as_str().expect("id").to_owned();
        let file = home.join(&format!("projects\\{id}.json"));
        let mut lock = None;
        match kind {
            "damaged" => std::fs::write(&file, "{not json").expect("damage"),
            "newer" => {
                let mut v: Value =
                    serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
                v["v"] = json!(2);
                std::fs::write(&file, serde_json::to_vec(&v).expect("json")).expect("write");
            }
            _ => {
                use std::os::windows::fs::OpenOptionsExt as _;
                lock = Some(
                    std::fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(&file)
                        .expect("lock"),
                );
            }
        }
        let before = if lock.is_none() {
            std::fs::read(&file).ok()
        } else {
            None
        };
        let (_, r) = call(&mut raw, 2, "project.resolve", json!({ "folder": s(&p) })).await;
        drop(lock);
        assert_eq!(code(&r), Some(-32010), "{kind}: {r}");
        assert_eq!(
            r["error"]["data"]["file"],
            json!(format!("projects\\{id}.json")),
            "{kind}: {r}"
        );
        assert_eq!(reason(&r), Some(want), "{kind}: S43 data.reason: {r}");
        if before.is_some() {
            assert_eq!(std::fs::read(&file).ok(), before, "{kind}: file changed");
        }
        // P1.5 T4 removed `daemon.stopAllTasks`; `chat.list` proves the connection usable instead.
        let (_, r) = call(&mut raw, 3, "chat.list", json!({})).await;
        assert!(
            r.get("result").is_some(),
            "{kind}: connection unusable: {r}"
        );
    }
}

/// Copies `whoami.exe` as a fake `git.exe` into `dir`: if it ever ran as git, the resolve would come back refused.
fn fake_git(dir: &Path) {
    std::fs::create_dir_all(dir).expect("dir");
    std::fs::copy(r"C:\Windows\System32\whoami.exe", dir.join("git.exe")).expect("copy whoami");
}

fn project_roots(home: &Path, id: &str) -> Vec<String> {
    let v: Value = serde_json::from_slice(
        &std::fs::read(home.join(format!("projects\\{id}.json"))).expect("project"),
    )
    .expect("json");
    serde_json::from_value(v["rootCommits"].clone()).expect("roots")
}

/// T-P1.2-79 and 80: a planted `git.exe` is never run, and inherited `GIT_*` variables never redirect git or run a hook (S27).
#[tokio::test]
async fn t79_t80_git_binary_and_environment() {
    let inputs = svapna_store::GitLocatorInputs::from_system();
    let registry = inputs.machine_install_path.is_some() || inputs.user_install_path.is_some();
    let home = TempDir::new("t79");
    let repos = TempDir::new("t79-repos");
    let a = repo(&repos.join("A"), "a1");
    let b = repo(&repos.join("B"), "b1");
    let want = git(&a, &["rev-list", "--max-parents=0", "HEAD"]);
    fake_git(&a);
    let cwd = repos.join("cwd");
    fake_git(&cwd);
    let path_fake = repos.join("pathfake");
    fake_git(&path_fake);
    let hook = repos.join("hook.bat");
    std::fs::write(&hook, "@echo off\r\necho ran > \"%~dp0env.marker\"\r\n").expect("hook");
    let sys_path = std::env::var_os("PATH").unwrap_or_default();
    let full_path = if registry {
        let mut p = std::ffi::OsString::from(path_fake.as_os_str());
        p.push(";");
        p.push(&sys_path);
        p
    } else {
        sys_path
    };
    let hook_fwd = s(&hook).replace('\\', "/");
    let child = Command::new(super::support::DAEMON_EXE)
        .env("SVAPNA_HOME", &home.path)
        .env("PATH", &full_path)
        .env("GIT_DIR", b.join(".git"))
        .env("GIT_WORK_TREE", &b)
        .env("GIT_CEILING_DIRECTORIES", &repos.path)
        .env(
            "GIT_CONFIG_PARAMETERS",
            format!("'core.fsmonitor'='{hook_fwd}'"),
        )
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.fsmonitor")
        .env("GIT_CONFIG_VALUE_0", &hook_fwd)
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon");
    let pipe = super::support::pipe_for(&home.path);
    let d = TestDaemon {
        home: home.path.clone(),
        child,
        pipe,
    };
    assert!(
        wait_for(Duration::from_secs(10), || read_token(&home.path).is_some()),
        "daemon did not start: {}",
        log_text(&home.path)
    );
    let mut raw = d.ready().await;
    let (notes, r) = call(&mut raw, 1, "project.resolve", json!({ "folder": s(&a) })).await;
    assert!(
        by_method(&notes, "project.warning").is_empty(),
        "git refused or missing: {notes:?} {r}"
    );
    let id = r["result"]["projectId"].as_str().expect("id").to_owned();
    assert!(r["result"].get("state").is_none(), "{r}");
    assert_eq!(
        project_roots(&home.path, &id),
        vec![want],
        "git was redirected"
    );
    assert!(
        !repos.join("env.marker").exists(),
        "an inherited GIT_CONFIG_* ran a hook"
    );
    if !registry {
        eprintln!("T-P1.2-79 (c) skipped: no Git for Windows registry key on this machine");
    }
}

/// T-P1.2-99: a `provider.setKey` sentinel and the token appear in no file under home but the token file (N3).
#[tokio::test]
async fn t99_no_secret_written() {
    let home = TempDir::new("t99");
    let repos = TempDir::new("t99-repos");
    let p = repo(&repos.join("P"), "a1");
    let d = TestDaemon::start(&home.path);
    let token = d.token();
    let mut raw = d.ready().await;
    let (_, r) = call(
        &mut raw,
        1,
        "provider.setKey",
        json!({ "provider": "gemini", "key": "SECRET-KEY-SENTINEL-91c2" }),
    )
    .await;
    assert!(r.get("error").is_some() || r.get("result").is_some(), "{r}");
    call(&mut raw, 2, "project.resolve", json!({ "folder": s(&p) })).await;
    call(
        &mut raw,
        3,
        "project.resolve",
        json!({ "folder": s(&repos.path) }),
    )
    .await;
    // Memory's start steps make and remove files in the home.
    for id in 4.. {
        let (_, r) = call(&mut raw, id, "memory.getStatus", json!({})).await;
        if r["result"]["state"] != "starting" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut stack = vec![home.path.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("dir").flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.ends_with("daemon\\token") {
                continue;
            }
            let text =
                String::from_utf8_lossy(&std::fs::read(&path).unwrap_or_default()).into_owned();
            assert!(
                !text.contains("SECRET-KEY-SENTINEL-91c2"),
                "key in {}",
                path.display()
            );
            assert!(!text.contains(&token), "token in {}", path.display());
        }
    }
}
