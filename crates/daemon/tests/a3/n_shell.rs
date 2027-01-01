//! A shell found only after a chat was shown (D3; review of PR 162).

use std::time::{Duration, Instant};

use serde_json::json;
use svapna_daemon_lib::test_support::hold_shell_search;

use crate::h::*;

/// D3 [D]: a chat shown before the shell is found gets `powershellOnly` once the search ends at PowerShell, and its next command asks with that cause.
#[tokio::test]
async fn d3_a_shell_found_late() {
    let w = World::new("d3");
    let a = A::start(&w, "d3", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    drop(c);
    let search = hold_shell_search(a.home(), powershell_only());
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    let (shown, _) = info(&mut c, &ca.id).await;
    assert_eq!(shown["autoDegraded"], json!([]), "no shell found yet");
    assert!(search.end(), "the search went on before the chat was shown");
    let deadline = Instant::now() + Duration::from_secs(30);
    let causes = loop {
        assert!(Instant::now() < deadline, "never told");
        let note = c.next_note(Duration::from_millis(200)).await;
        if let Some(n) = note
            && n["method"] == "chat.autoDegraded"
            && n["params"]["chatId"] == ca.id.as_str()
        {
            break n["params"]["causes"].clone();
        }
    };
    assert_eq!(causes, json!(["powershellOnly"]));
    let (shown, _) = info(&mut c, &ca.id).await;
    assert_eq!(shown["autoDegraded"], json!(["powershellOnly"]));
    script(&a, vec![rs("Get-ChildItem")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let stop = json!({ "kind": "degraded", "causes": ["powershellOnly"] });
    assert_eq!(p["stop"], stop, "{p}");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}
