//! A key that was replaced stays hidden (T-C1-27).

use serde_json::json;
use svapna_daemon_lib::provider::{KeyStore as _, MemoryKeyStore};

use crate::h::{Opts, World, always, clone_chat, one, result_texts, run_with, start_on};
use crate::support::*;

async fn set_key(c: &mut Client, key: &str) {
    let params = json!({ "provider": "gemini", "key": key });
    let stored = c.call("provider.setKey", params).await;
    assert_eq!(stored["result"], json!({}), "{stored}");
}

fn quoting(keys: &[&str]) -> Reply {
    let message = format!("bad: {}", keys.join(" and "));
    let error = json!({ "code": 400, "status": "INVALID_ARGUMENT", "message": message });
    Reply::error(400, &json!({ "error": error }))
}

#[tokio::test]
async fn t27_every_key_of_a_run_stays_out_of_errors_and_files() {
    let f = F0::new("c1t27");
    let d = D::start("c1t27");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let (first, second, third) = (d.key.clone(), canary_key(), canary_key());
    let entry = svapna_daemon_lib::gemini_entry(d.home()).expect("the entry");

    let mut held = vec![first.as_str()];
    d.tt.push(say("one"));
    d.run(&mut c, &chat, "a").await;
    for (step, key) in [("replaced", &second), ("removed, then stored", &third)] {
        if step != "replaced" {
            d.keys.delete(&entry).expect("remove the key");
            let events = d.run(&mut c, &chat, "b").await;
            assert_eq!(of_type(&events, "error")[0]["kind"], "authFailed");
            assert_eq!(d.tt.requests().len(), held.len(), "nothing without a key");
        }
        set_key(&mut c, key).await;
        held.push(key);
        d.tt.push(quoting(&held));
        let events = d.run(&mut c, &chat, "c").await;
        let marks = vec!["[redacted]"; held.len()].join(" and ");
        assert_eq!(
            of_type(&events, "error")[0]["message"],
            json!(format!("Gemini rejected the request: bad: {marks}.")),
            "{step}"
        );
    }
    let sent: Vec<String> = d.tt.requests().into_iter().map(|r| r.key).collect();
    assert_eq!(sent, held, "each request carries the newest key only");
    for key in held {
        sweep(d.still_home(), key, &d.tt.requests());
    }
}

const OLD: &str = "C1ENV_OLD";
const NEW: &str = "C1ENV_NEW";
const OWN: &str = "C1ENV_OWN";

/// Runs itself again with the three keys in its environment, as a daemon started from such a shell has them.
#[tokio::test]
async fn t27_a_command_sees_no_key_of_this_run_but_the_users_own() {
    let name = "keys::t27_a_command_sees_no_key_of_this_run_but_the_users_own";
    let (Ok(old), Ok(new)) = (std::env::var(OLD), std::env::var(NEW)) else {
        let exe = std::env::current_exe().expect("this test");
        let ran = std::process::Command::new(exe)
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .envs([OLD, NEW, OWN].map(|variable| (variable, canary_key())))
            .output()
            .expect("a child");
        let said = String::from_utf8_lossy(&ran.stdout).into_owned();
        let is_ok = ran.status.success() && said.contains("1 passed");
        assert!(is_ok, "{said}\n{}", String::from_utf8_lossy(&ran.stderr));
        return;
    };
    let w = World::new("c1env");
    let home = Root::new("c1env-home");
    let opts = Opts::default();
    let (tt, keys) = (Tt::default(), MemoryKeyStore::new());
    let d = start_on(&w, home, tt, keys, old, &opts);
    let mut c = d.client().await;
    set_key(&mut c, &new).await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let names = "env | cut -d= -f1 | grep ^C1ENV_";
    d.tt.push_all([one("run_shell", &json!({ "command": names })), say("ok")]);
    run_with(&d, &mut c, &chat, always("allowOnce")).await;
    let (outcome, text) = result_texts(&d, &chat).remove(0);
    assert_eq!(outcome, "ok", "{text}");
    let seen: Vec<&str> = text.lines().filter(|l| l.starts_with("C1ENV_")).collect();
    assert_eq!(seen, [OWN]);
}
