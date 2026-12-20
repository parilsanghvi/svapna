//! The slot never ends a run (X3, Z9, C4, C5, H10): T-O1-75 and 76.

use crate::h::*;

fn budget(tokens: usize) -> String {
    format!("[context.budget_tokens]\nproject_config = {tokens}\n")
}

/// T-O1-75, 76 (X3, Z9): the cut follows the configured budget down to nothing, and no budget stops a run.
#[tokio::test]
async fn t75_t76_cut_and_tiny_budgets() {
    let mut s = S::new("t75", None).await;
    let mut c = s.d.client().await;
    s.acked(&mut c, &large()).await;
    let got = s.slot(&mut c).await.expect("a slot");
    assert!(got.ends_with(&format!("\n{MARKER}")), "cut");
    assert!(tokens(HEADING.len() + got.len()) <= 2_000);
    let least = tokens(HEADING.len() + MARKER.len());
    s = s.restart(Some(&budget(5_000))).await;
    c = s.d.client().await;
    let whole = s.slot(&mut c).await.expect("a slot");
    assert!(whole.len() > 6_000 && !whole.contains(MARKER));
    assert!(whole.ends_with("\nCritical paths:\n- src/0/**\n- src/1/**\n- src/2/**\n- src/3/**\n- src/4/**\n- src/5/**\n- src/6/**\n- src/7/**\n- src/8/**\n- src/9/**"));
    let kept = got.strip_suffix(MARKER).expect("cut");
    assert!(whole.starts_with(kept), "whole lines from the start");
    for (tokens, want) in [(least, Some(MARKER)), (least - 1, None), (0, None)] {
        s = s.restart(Some(&budget(tokens))).await;
        c = s.d.client().await;
        assert_eq!(s.slot(&mut c).await.as_deref(), want, "budget {tokens}");
    }
}

/// T-O1-75 (X3, C5): a chat whose history is exactly at its budget runs with a full slot as without one, and one token less stops it either way.
#[tokio::test]
async fn t75_full_history_and_full_slot() {
    let mut s = S::new("t75h", None).await;
    let mut c = s.d.client().await;
    let chat = s.chat(&mut c).await;
    let body = s.run(&mut c, &chat).await.body;
    let contents = serde_json::to_vec(&body["contents"]).expect("contents");
    let full = tokens(contents.len());
    for with_slot in [false, true] {
        if with_slot {
            s.acked(&mut c, &large()).await;
        }
        for (history, runs) in [(full, true), (full - 1, false)] {
            let config = format!("[context.budget_tokens]\nhistory = {history}\n");
            s = s.restart(Some(&config)).await;
            c = s.d.client().await;
            let chat = s.chat(&mut c).await;
            if runs {
                let got = slot(&s.run(&mut c, &chat).await);
                assert_eq!(got.is_some_and(|g| g.contains(MARKER)), with_slot);
                continue;
            }
            let n = s.d.tt.model_requests().len();
            let ev = s.d.run(&mut c, &chat, "hi").await;
            let last = &ev.last().expect("events").1;
            assert_eq!(last["reason"], "contextLimit", "slot: {with_slot}");
            assert_eq!(s.d.tt.model_requests().len(), n);
        }
    }
}
