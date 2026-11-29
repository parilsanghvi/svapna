//! Thought signatures and Gemini call ids (P1.4 A9, M6, P1.3 G5):
//! T-P1.4-109 to 112, and the thought text (N4, T-P1.4-146).

use serde_json::{Value, json};

use crate::support::{D, F0, Reply, all_files, call, call_signed, say, turn};

/// T-P1.4-109 and 111: signed calls go back exactly, with Gemini's ids;
/// a signature only on the first of two parallel calls stays there.
#[tokio::test]
async fn t109_t111_signed_calls() {
    let f = F0::new("t109");
    let d = D::start("t109");
    d.tt.push_all([
        turn(
            &[
                call_signed("list", &json!({}), "U0lHLTEwOQ==", "gem-a"),
                call("read_file", &json!({ "path": "README.md" })),
            ],
            "STOP",
        ),
        say("ok"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    d.check_all(&chat, &ev);
    let body = &d.tt.model_requests()[1].body;
    let model = body["contents"][1]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(model[0]["thoughtSignature"], "U0lHLTEwOQ==");
    assert_eq!(model[0]["functionCall"]["id"], "gem-a");
    assert!(model[1].get("thoughtSignature").is_none());
    let resp = body["contents"][2]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(resp[0]["functionResponse"]["id"], "gem-a");
    assert_eq!(resp[0]["functionResponse"]["name"], "list");
    assert!(resp[1]["functionResponse"].get("id").is_none());
}

/// T-P1.4-109 (fixture): the recorded signed call (an unknown tool here,
/// so a layer 1 re-ask) still sends its signature back exactly.
#[tokio::test]
async fn t109_fixture_signature_on_reask() {
    let f = F0::new("t109f");
    let d = D::start("t109f");
    d.tt.push_all([Reply::fixture("synthetic-tool-call-signed"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "go").await;
    let body = &d.tt.model_requests()[1].body;
    assert_eq!(
        body["contents"][1]["parts"][0]["thoughtSignature"],
        "Q2lnLXNpZ25hdHVyZS1iZXRhLWFiY2RlZmdoaWprbG1ubw=="
    );
    assert_eq!(
        body["contents"][1]["parts"][0]["functionCall"]["name"],
        "list_dir"
    );
}

/// T-P1.4-110: a signed final empty part goes back in the next task.
#[tokio::test]
async fn t110_signed_text_next_task() {
    let f = F0::new("t110");
    let d = D::start("t110");
    d.tt.push_all([Reply::fixture("synthetic-text-signed-final"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "one").await;
    let _ = d.run(&mut c, &chat, "two").await;
    let model = &d.tt.model_requests()[1].body["contents"][1];
    assert_eq!(
        model,
        &json!({ "role": "model", "parts": [{ "text": "Done here." }, { "text": "", "thoughtSignature": "Q2lnLXNpZ25hdHVyZS1hbHBoYS0xMjM0NTY3ODkwKy89" }] })
    );
}

/// T-P1.4-112: signatures survive a stop and a daemon restart (the history
/// is rebuilt from disk).
#[tokio::test]
async fn t112_after_restart() {
    let f = F0::new("t112");
    let d = D::start("t112");
    d.tt.push_all([
        turn(
            &[call_signed("list", &json!({}), "UkVTVEFSVA==", "gem-r")],
            "STOP",
        ),
        Reply::fixture("synthetic-429-per-day"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "one").await;
    drop(c);
    let d = d.restart().await;
    d.tt.push(say("back"));
    let mut c = d.client().await;
    let ev = d.run(&mut c, &chat, "two").await;
    d.check_all(&chat, &ev);
    let reqs = d.tt.model_requests();
    let body = &reqs[reqs.len() - 1].body;
    assert_eq!(
        body["contents"][1]["parts"][0]["thoughtSignature"],
        "UkVTVEFSVA=="
    );
    assert_eq!(
        body["contents"][2]["parts"][0]["functionResponse"]["id"],
        "gem-r"
    );
}

/// T-P1.4-146 (N4): thought text is never stored, sent or sent back.
#[tokio::test]
async fn t146_no_thought_text() {
    let f = F0::new("t146");
    let d = D::start("t146");
    d.tt.push_all([Reply::fixture("synthetic-thought-signed"), say("next")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "one").await;
    let ev2 = d.run(&mut c, &chat, "two").await;
    let needle = "THOUGHT-CANARY-7f3a";
    for (_, e) in ev.iter().chain(&ev2) {
        assert!(!e.to_string().contains(needle), "{e}");
    }
    for (p, bytes) in all_files(d.home()) {
        assert!(
            !String::from_utf8_lossy(&bytes).contains(needle),
            "{}",
            p.display()
        );
    }
    let later = &d.tt.model_requests()[1].body;
    assert!(!later.to_string().contains(needle));
    let parts: Vec<Value> = later["contents"][1]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        parts
            .iter()
            .any(|p| p["thoughtSignature"] == "VGhvdWdodC1zaWduYXR1cmUtZ2FtbWEtcXJzdHV2d3h5eg=="),
        "{parts:?}"
    );
}
