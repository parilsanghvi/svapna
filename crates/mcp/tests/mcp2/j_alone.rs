//! What needs a process of its own: T-MCP2-09, svapna killed from outside, and T-MCP2-23, a proxy in the environment. The test starts itself again for that.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_winsys::command::{JobChild, JobCommand, Stdio};
use svapna_winsys::job::{KillOnCloseJob, spawn_in_job};

use crate::fixture::Root;
use crate::fs::Fs;
use crate::h::*;
use crate::h1::{KEY, service};

/// Set only in the second process: the folder it shares with the first.
const ALONE: &str = "SVAPNA_MCP2_ALONE";

fn alone() -> Option<PathBuf> {
    std::env::var_os(ALONE).map(PathBuf::from)
}

fn said(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("said.txt")).unwrap_or_default()
}

/// Runs this one test again in a process of its own.
fn again(test: &str, folder: &Path, env: &[(&str, &str)]) -> (JobChild, KillOnCloseJob) {
    let out = File::create(folder.join("said.txt")).expect("a file");
    let mut command = JobCommand::new(std::env::current_exe().expect("own path"));
    command
        .args(["--exact", &format!("j_alone::{test}"), "--nocapture"])
        .env(ALONE, folder)
        .envs(env.iter().copied())
        .env_remove("NO_PROXY")
        .stdout(Stdio::File(out.try_clone().expect("a handle")))
        .stderr(Stdio::File(out));
    spawn_in_job(&command).expect("start the test again")
}

fn world_in(folder: &Path) -> World {
    World::on(Root::in_base(folder, "alone"), limits())
}

/// T-MCP2-09: when svapna is killed from outside, everything its programs started is gone too.
#[tokio::test]
async fn t09_killed_from_outside() {
    if let Some(folder) = alone() {
        let w = world_in(&folder);
        let chat = w.chat("ch1", &json!({ "children": true, "hold": true }));
        let id = w.add(&fp("Tickets"));
        let _ = text(w.call(&chat, &id, json!({})).await);
        let run = chat.one_run();
        let pids = json!([run.children, [run.pid]]).to_string();
        std::fs::write(folder.join("pids.part"), pids).expect("the ids");
        std::fs::rename(folder.join("pids.part"), folder.join("pids.json")).expect("in place");
        return tokio::time::sleep(Duration::from_mins(5)).await;
    }
    let root = Root::new("mcp2-t09-killed");
    let (mut child, job) = again("t09_killed_from_outside", &root.path, &[]);
    let ready = root.path.join("pids.json");
    until("its program runs", LONG, || {
        let ended = child.try_wait().expect("its state");
        assert!(ended.is_none(), "it ended: {}", said(&root.path));
        ready.exists()
    })
    .await;
    let pids = std::fs::read(&ready).expect("the ids");
    let pids: Vec<Vec<u32>> = serde_json::from_slice(&pids).expect("ids");
    let pids = pids.concat();
    assert!(pids.len() >= 4, "{pids:?}");
    let alive = |pid: &u32| matches!(job.contains_live_process(*pid), Ok(true));
    assert!(pids.iter().all(alive), "they run in the job of this test");
    child.kill().expect("kill it");
    until("everything is gone", GONE, || !pids.iter().any(alive)).await;
}

/// T-MCP2-23: a service on this PC is asked without the proxy, and through a proxy nothing goes in the clear.
#[tokio::test]
async fn t23_no_proxy_for_this_pc() {
    if let Some(folder) = alone() {
        return through_a_proxy(&folder).await;
    }
    let root = Root::new("mcp2-t23");
    let (four, six, proxy) = (
        Fs::new(),
        Fs::at("[::1]:0").expect("a port on ::1"),
        Fs::new(),
    );
    let by_name = format!("http://localhost:{}/mcp", four.address.port());
    let addresses = json!([four.url(), by_name, six.url()]);
    std::fs::write(root.path.join("addresses.json"), addresses.to_string()).expect("addresses");
    let address = format!("http://{}", proxy.address);
    let env = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"].map(|name| (name, address.as_str()));
    let (mut child, _job) = again("t23_no_proxy_for_this_pc", &root.path, &env);
    let mut ended = None;
    until("the other process is done", LONG, || {
        ended = child.try_wait().expect("its state");
        ended.is_some()
    })
    .await;
    let ended = ended.expect("its end");
    assert!(ended.success(), "{}", said(&root.path));
    assert!(root.path.join("done.txt").exists(), "{}", said(&root.path));
    assert_eq!((four.sent(), six.sent()), (2, 1));
    let through = proxy.seen();
    assert!(!through.is_empty(), "the proxy was in use");
    for seen in through {
        assert_eq!(seen.verb, "CONNECT", "only a tunnel is asked for");
        assert_eq!(seen.body, Value::Null);
        assert!(!seen.head.contains(KEY), "the proxy got the key");
        assert!(!seen.head.to_lowercase().contains("mcp"), "{}", seen.head);
    }
}

async fn through_a_proxy(folder: &Path) {
    let w = world_in(folder);
    let chat = w.chat("ch1", &json!({}));
    let addresses = std::fs::read(folder.join("addresses.json")).expect("addresses");
    let addresses: Vec<String> = serde_json::from_slice(&addresses).expect("addresses");
    for (n, address) in addresses.iter().enumerate() {
        let id = w.add(&service(&format!("Row {n}"), address, Some(KEY)));
        let answer = w.call(&chat, &id, json!({ "number": n })).await;
        assert_eq!(text(answer), format!("issue {n}"), "{address}");
    }
    let far = service("Far", "https://tools.example.test/mcp", Some(KEY));
    let id = w.add(&far);
    assert!(w.call(&chat, &id, json!({})).await.is_err(), "no tunnel");
    std::fs::write(folder.join("done.txt"), "done").expect("done");
}
