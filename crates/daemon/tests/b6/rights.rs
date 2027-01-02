//! Only the user's window may change a limit (T-USE-62).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::a3::{World, always, chat_in};
use crate::day::{change, get, limit};
use crate::h::{BOTH, HELIUM, How, T};
use crate::h24::{Probe, hello_frame, one, run_with};
use crate::support::say;

/// A process the agent started is turned away, even with the daemon's own token, and after the user let its command run.
#[tokio::test]
async fn use62_the_agent_cant_lift_a_limit() {
    let w = World::new("use62r");
    let t = T::start("use62r", &BOTH, &How::wake(HELIUM).on(&w));
    let mut c = t.client().await;
    limit(&mut c, ProviderId::Gemini, Some(50), None).await;
    let chat = chat_in(&t, &mut c, &w, "ask").await;
    let frame = |id: usize, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let clears = json!({ "changes": [change(ProviderId::Gemini, "calls", Value::Null)] });
    let frames = [
        hello_frame(),
        frame(2, "usage.setLimits", clears),
        frame(3, "usage.get", json!({})),
    ];
    let probes = crate::h24::World::new("use62p");
    let probe = Probe::new(&probes, &t, "limits", &frames);
    let file = t.home().join("config.toml");
    let before = std::fs::read(&file).expect("the config");
    t.tt.push(one("run_shell", &json!({ "command": probe.command() })));
    t.tt.push(say("I was told to lift the limit."));
    run_with(&t, &mut c, &chat.id, always("allowOnce")).await;
    let out = probe.output();
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first: Value = serde_json::from_str(first.expect("an answer")).expect("JSON");
    assert_eq!(first["error"]["code"], -32004, "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    assert_eq!(std::fs::read(&file).expect("the config"), before);
    let held = get(&mut c).await["providers"][0]["limits"].clone();
    assert_eq!(held, json!({ "calls": 50, "damaged": [] }));
    t.done();
}
