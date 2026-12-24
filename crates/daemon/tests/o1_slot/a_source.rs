//! What reaches the slot (X1, X2, X5, X6, N3): T-O1-71, 73, 74 and 78.

use serde_json::json;

use crate::h::*;

/// T-O1-71, 73 (X2, X6, I5): no config, and one with nothing to show, send today's bytes; every field set sends the golden text.
#[tokio::test]
async fn t71_t73_text_and_empty() {
    let s = S::new("t71", None).await;
    let mut c = s.d.client().await;
    let chat = s.chat(&mut c).await;
    let none = s.run(&mut c, &chat).await;
    assert_eq!(sys(&none), prompt(), "never written");
    s.acked(
        &mut c,
        "v = 1\ngateRetries = 5\ncriteria = \" \"\ntestFiles = [\"tests/**\"]\ncheckConfig = [\"jest.config.*\"]\ninstall = \"pnpm install\"\ncopyIgnored = [\".env\"]\n",
    )
    .await;
    let chat = s.chat(&mut c).await;
    assert_eq!(sys(&s.run(&mut c, &chat).await), sys(&none), "knobs only");
    s.acked(&mut c, FULL).await;
    assert_eq!(s.slot(&mut c).await.as_deref(), Some(FULL_SLOT));
}

/// T-O1-74 (X1, N3, O1-Q11): only acknowledged values reach the model, whatever the file holds, and again after a restart.
#[tokio::test]
async fn t74_only_acknowledged() {
    let mut s = S::new("t74", None).await;
    let mut c = s.d.client().await;
    s.put(&edited());
    assert_eq!(s.state(&mut c).await, "changedOutside");
    assert_eq!(s.slot(&mut c).await, None, "a first file, not accepted");
    s = s.restart(None).await;
    c = s.d.client().await;
    assert_eq!(s.slot(&mut c).await, None, "and after a restart");
    s.acked(&mut c, SMALL).await;
    assert_eq!(s.slot(&mut c).await.as_deref(), Some(SMALL_SLOT));
    let broken = format!("{}\n[[test\nname = \"{CANARY}\"\n", edited());
    for (row, text, state) in [
        ("held", Some(edited()), "changedOutside"),
        ("unreadable", Some(broken), "unreadable"),
        ("deleted", None, "changedOutside"),
    ] {
        match &text {
            Some(text) => s.put(text),
            None => std::fs::remove_file(s.file()).expect("delete the config"),
        }
        let first = s.slot(&mut c).await;
        assert_eq!(first.as_deref(), Some(SMALL_SLOT), "{row}");
        assert_eq!(s.state(&mut c).await, state, "{row}");
        s = s.restart(None).await;
        c = s.d.client().await;
        let again = s.slot(&mut c).await;
        assert_eq!(again.as_deref(), Some(SMALL_SLOT), "{row}, restarted");
    }
    assert!(!s.sent(CANARY), "unaccepted text reached the model");
    s.accept(&mut c).await;
    assert_eq!(s.slot(&mut c).await, None, "an accepted deletion");
    s.acked(&mut c, &edited()).await;
    let got = s.slot(&mut c).await.expect("a slot");
    let want = SMALL_SLOT.replace(
        "- e2e: pnpm e2e\n",
        &format!("- e2e: pnpm e2e\n- new: {CANARY}\n"),
    );
    assert_eq!(got, want, "accepted, so shown");
}

/// T-O1-74 (X1, H2): a state file changed behind the daemon counts as nothing recorded at the next start, so nothing of it is sent.
#[tokio::test]
async fn t74_damaged_record() {
    let mut s = S::new("t74r", None).await;
    let mut c = s.d.client().await;
    s.acked(&mut c, SMALL).await;
    let record = s.file().with_extension("state.json");
    let text = std::fs::read_to_string(&record).expect("the state file");
    let changed = text.replace("pnpm lint", CANARY);
    assert_ne!(changed, text);
    std::fs::write(&record, changed).expect("change the record");
    s = s.restart(None).await;
    c = s.d.client().await;
    assert_eq!(s.slot(&mut c).await, None);
    assert!(!s.sent(CANARY));
}

/// T-O1-78 (X5): a `set` or an acknowledge during a run changes the next run's slot, never the running one's.
#[tokio::test]
async fn t78_from_the_next_run() {
    let s = S::new("t78", None).await;
    let mut c = s.d.client().await;
    s.acked(&mut c, SMALL).await;
    let chat = s.chat(&mut c).await;
    let mut before = SMALL_SLOT.to_owned();
    for by in ["set", "acknowledge"] {
        let g = gate();
        let n = s.d.tt.model_requests().len();
        s.d.tt.push_all([
            one("list", &json!({})).with_step(0, Step::Gate(g.clone())),
            say("ok"),
        ]);
        let r = s.d.send(&mut c, &chat, "go").await;
        assert!(r.get("result").is_some(), "{r}");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while s.d.tt.model_requests().len() == n {
            assert!(std::time::Instant::now() < deadline, "no first call");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let after = if by == "set" {
            let mut config = s.get(&mut c).await["config"].clone();
            config["criteria"] = json!("Set while it ran.");
            let r = c
                .call(
                    "projectConfig.set",
                    json!({ "projectId": s.project, "baseHash": hash(&s.file()), "config": config }),
                )
                .await;
            assert!(r["result"]["hash"].is_string(), "{r}");
            SMALL_SLOT.replace("Tests pass.", "Set while it ran.")
        } else {
            s.acked(&mut c, FULL).await;
            FULL_SLOT.to_owned()
        };
        g.add_permits(1);
        let ev = s.d.collect(&mut c, &chat).await;
        assert_eq!(ev.last().expect("events").1["state"], "finished", "{by}");
        let reqs = s.d.tt.model_requests();
        assert_eq!(reqs.len(), n + 2, "{by}");
        assert_eq!(slot(&reqs[n]).as_ref(), Some(&before), "{by}: call 1");
        assert_eq!(sys(&reqs[n + 1]), sys(&reqs[n]), "{by}: call 2");
        assert_eq!(
            slot(&s.run(&mut c, &chat).await).as_ref(),
            Some(&after),
            "{by}: the next run"
        );
        before = after;
    }
}
