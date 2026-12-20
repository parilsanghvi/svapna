//! The diagnostics line's fields and what it never holds (R2, O8-A7): T-O8-39 to 41.

use serde_json::Value;

use crate::h::*;

fn keys(v: &Value) -> Vec<String> {
    v.as_object().expect("object").keys().cloned().collect()
}

/// T-O8-39, 40, 41 (R2, F10, NL): the line holds the five fields and nothing of the config; the chat's info says nothing of the fallback.
#[tokio::test]
async fn t41_no_content() {
    let canaries = [
        "canary-check-5f1e",
        "canary-command-83ad",
        "canary-install-19c7",
        "canary-criteria-e02b",
        "canary-outside-7d66",
    ];
    let w = world("t41");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t41", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    let [check, command, install, criteria, outside] = canaries;
    let text = format!(
        "v = 1\ndefaultMode = \"auto\"\ninstall = \"{install}\"\ncriteria = \"{criteria}\"\n[[test]]\nname = \"{check}\"\ncommand = \"{command}\"\n"
    );
    std::fs::create_dir_all(a.home().join("projects")).expect("projects");
    std::fs::write(cfg(&a, &p), &text).expect("config");
    accept(&a, &mut c, &p).await;
    let why = Some(("auto", "noticeNotAcknowledged"));
    let refused = starts(&a, &mut c, &folder, "ask", why, "no notice").await;
    std::fs::write(cfg(&a, &p), text.replace(install, outside)).expect("config");
    let why = Some(("auto", "configHeld"));
    let held = starts(&a, &mut c, &folder, "ask", why, "held").await;
    no_config(&a, &mut c, &p).await;
    let taken = starts(&a, &mut c, &folder, "ask", None, "taken").await;
    let want = keys(&info(&mut c, &taken).await.0);
    for chat in [&refused, &held] {
        let line = &logged(chat)[0];
        assert_eq!(line["error"], Value::Null);
        let mut fields = keys(line);
        fields.retain(|k| {
            !["timestamp", "level", "target", "message", "error"].contains(&k.as_str())
        });
        fields.sort();
        assert_eq!(fields, ["chat", "default", "mode", "project", "reason"]);
        assert_eq!(keys(&info(&mut c, chat).await.0), want);
    }
    let log = log_text();
    for canary in canaries {
        assert!(!log.contains(canary), "{canary}");
    }
}
