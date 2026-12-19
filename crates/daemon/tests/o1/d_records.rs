//! The diagnostics log (R2, N7, Z13, Z21): T-O1-54, 63, 64, 90 and 94.

use serde_json::{Value, json};

use crate::h::*;

/// The strings of KFULL, each found nowhere else.
const CANARIES: [&str; 11] = [
    "canary-name-e4a7",
    "canary-cmd-k7q2x9",
    "canary-folder-77aa",
    "canary-name-b1c2",
    "canary-cmd-p0o9i8",
    "CANARY-CRIT-91b2ff",
    "canary-glob-5c1d",
    "canary-conf-9d3e",
    "canary-crit-path-2f",
    "canary-inst-44b0",
    "canary-env-6a6a",
];

const UNKNOWN: &str = "canary-unknown-value-31";

fn kfull(gate_retries: u32) -> String {
    let [
        test,
        command,
        folder,
        constraint,
        lint,
        criteria,
        glob,
        conf,
        path,
        install,
        env,
    ] = CANARIES;
    format!(
        "v = 1\ngateRetries = {gate_retries}\nfutureKnob = \"{UNKNOWN}\"\ncriteria = \"{criteria}\"\ntestFiles = [\"{glob}/**\"]\ncheckConfig = [\"{conf}/**\"]\ncriticalPaths = [\"{path}/**\"]\ninstall = \"{install}\"\ncopyIgnored = [\"{env}\"]\n[[test]]\nname = \"{test}\"\ncommand = \"{command}\"\nfolder = \"{folder}\"\n[[constraint]]\nname = \"{constraint}\"\ncommand = \"{lint}\"\n"
    )
}

/// The change lines logged for a project so far: cause, state, old and new hash.
fn changes(p: &str) -> Vec<[Value; 4]> {
    logged(p)
        .iter()
        .filter(|l| l["message"] == "project config")
        .map(|l| {
            assert_eq!(l["project"], *p, "{l}");
            assert_eq!(l["level"], "INFO", "{l}");
            ["cause", "state", "old_hash", "new_hash"].map(|k| l[k].clone())
        })
        .collect()
}

/// NL: nothing of the config's content is anywhere in the log.
fn no_content() {
    let text = std::fs::read_to_string(log()).expect("log");
    for canary in CANARIES.iter().chain([&UNKNOWN]) {
        assert!(!text.contains(canary), "the log holds {canary}");
    }
}

/// T-O1-90 (R2, Z21, N7, L5): one line per write, acknowledge and change found, with the hashes and no content; a no-op or refused call adds none of its own.
#[tokio::test]
async fn t90_one_line_per_change() {
    let l = L::new("t90");
    let mut c = l.d.client().await;
    let p = l.project();
    let line = |cause: &str, state: &str, old: &Value, new: &Value| {
        [json!(cause), json!(state), old.clone(), new.clone()]
    };
    let mut want = Vec::new();
    l.put(&p, kfull(1));
    let h1 = l.hash(&p);
    let config = get(&mut c, &p).await["config"].clone();
    want.push(line("read", "changedOutside", &Value::Null, &h1));
    ack_ok(&mut c, &p, &h1).await;
    want.push(line("acknowledged", "ok", &h1, &h1));
    ack_ok(&mut c, &p, &h1).await;
    let mut two = config.clone();
    two["gateRetries"] = json!(2);
    let r = set(&mut c, &p, &h1, &two).await;
    let h2 = r["result"]["hash"].clone();
    want.push(line("set", "ok", &h1, &h2));
    assert_eq!(changes(&p), want);

    let mut bad = two.clone();
    bad["gateRetries"] = json!(11);
    for (base, values) in [(&h2, &two), (&h1, &config), (&h2, &bad)] {
        let _ = set(&mut c, &p, base, values).await;
    }
    let _ = ack(&mut c, &p, &h1).await;
    assert_eq!(changes(&p), want, "no-ops and refusals");
    l.put(&p, kfull(3));
    let h3 = l.hash(&p);
    let r = set(&mut c, &p, &h2, &config).await;
    refused(&r, &json!({ "reason": "configHeld" }));
    want.push(line("read", "changedOutside", &h2, &h3));
    let _ = set(&mut c, &p, &h3, &config).await;
    assert_eq!(changes(&p), want, "the found change only");
    l.put(&p, "v = = 1");
    let broken = l.hash(&p);
    let _ = ack(&mut c, &p, &h3).await;
    want.push(line("read", "unreadable", &h3, &broken));
    std::fs::remove_file(l.cfg(&p)).expect("delete");
    ack_ok(&mut c, &p, &Value::Null).await;
    want.push(line("read", "changedOutside", &broken, &Value::Null));
    want.push(line("acknowledged", "ok", &Value::Null, &Value::Null));
    assert_eq!(changes(&p), want);
    no_content();
}

/// T-O1-54, 63, 64, 90 (W2, H7, Z13): a state file that can't be written or removed is one warning without content, the call works, and the next start holds the file.
#[tokio::test]
async fn t54_state_file_warnings() {
    for what in ["set", "acknowledge", "delete"] {
        let l = L::new("t54");
        let mut c = l.d.client().await;
        let p = l.project();
        l.acked(&mut c, &p, &kfull(1)).await;
        let state = std::fs::read(l.st(&p)).expect("state");
        let held = hold(&l.st(&p), 1);
        match what {
            "set" => {
                let mut config = get(&mut c, &p).await["config"].clone();
                config["gateRetries"] = json!(4);
                let r = set(&mut c, &p, &l.hash(&p), &config).await;
                assert_eq!(r["result"], json!({ "hash": l.hash(&p) }), "{r}");
            }
            "acknowledge" => l.acked(&mut c, &p, &kfull(4)).await,
            _ => {
                std::fs::remove_file(l.cfg(&p)).expect("delete");
                ack_ok(&mut c, &p, &Value::Null).await;
            }
        }
        drop(held);
        let got = get(&mut c, &p).await["status"].clone();
        assert_eq!(got["state"], "ok", "{what}");
        let warnings = logged(&p)
            .into_iter()
            .filter(|l| l["level"] == "WARN")
            .count();
        assert_eq!(warnings, 1, "{what}");
        no_content();
        assert_eq!(std::fs::read(l.st(&p)).expect("state"), state, "{what}");
        let l = l.restart().await;
        let mut c = l.d.client().await;
        let got = get(&mut c, &p).await["status"].clone();
        assert_eq!(got["state"], "changedOutside", "{what}");
        assert!(got["changes"].as_array().is_some_and(|c| !c.is_empty()));
        ack_ok(&mut c, &p, &l.hash(&p)).await;
        assert_eq!(get(&mut c, &p).await["status"]["state"], "ok", "{what}");
    }
}

/// T-O1-94 (H2, H4, P4, P5, R2): over the pipe, a recorded config that was deleted is `unreadable` while its state file can't be opened, nothing is written, one warning names the state file, and one status goes out when it opens.
#[tokio::test]
async fn t94_unopened_state_file() {
    let l = L::new("t94");
    let mut c = l.d.client().await;
    let p = l.project();
    l.acked(&mut c, &p, &kfull(1)).await;
    std::fs::remove_file(l.cfg(&p)).expect("delete");
    let l = l.restart().await;
    let mut c = l.d.client().await;
    let before = l.files(&p);
    let seen = logged(&p).len();
    let deny = Deny::new(&l.st(&p), &["(RD)"]);
    let got = get(&mut c, &p).await;
    assert_eq!(got["config"], Value::Null);
    let want = json!({
        "projectId": p, "state": "unreadable", "exists": false, "hash": null,
        "file": l.cfg(&p).to_str().expect("utf-8"), "problem": { "kind": "io" }, "unknownKeys": [],
    });
    assert_eq!(got["status"], want);
    let unreadable = json!({ "reason": "configUnreadable" });
    let defaults = values(&svapna_protocol::ProjectConfig::default());
    refused(&set(&mut c, &p, &Value::Null, &defaults).await, &unreadable);
    refused(&ack(&mut c, &p, &Value::Null).await, &unreadable);
    assert_eq!(statuses(&mut c, &p, 1).await[0], want);
    let mut late = l.d.client().await;
    assert_eq!(statuses(&mut late, &p, 1).await[0], want, "at connect");
    let lines = logged(&p).split_off(seen);
    let warnings: Vec<&Value> = lines.iter().filter(|l| l["level"] == "WARN").collect();
    assert_eq!(warnings.len(), 1, "{lines:#?}");
    assert!(warnings[0].to_string().contains("state file"), "{lines:#?}");
    drop(deny);
    assert_eq!(l.files(&p), before);

    let got = get(&mut c, &p).await["status"].clone();
    assert_eq!(got["state"], "changedOutside");
    for c in [&mut c, &mut late] {
        assert_eq!(statuses(c, &p, 1).await[0], got);
    }
    ack_ok(&mut c, &p, &Value::Null).await;
    assert_eq!(get(&mut c, &p).await["status"]["state"], "ok");
    no_content();
}
