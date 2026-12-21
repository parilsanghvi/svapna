//! The pending card's fields (W1, P6): T-O6-75 and 76.

use std::time::Duration;

use serde_json::{Value, json};

use crate::l::*;

const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";
const UTIL: &str = "src/util.rs";

/// The next `chat.stateChanged` of the chat whose pending card is `card`.
async fn told(l: &L, c: &mut Client, card: Option<&str>) -> Value {
    while let Some(n) = c.next_note(Duration::from_secs(30)).await {
        if n["method"] == "chat.stateChanged"
            && n["params"]["chatId"] == l.id()
            && n["params"]["pendingReviewId"].as_str() == card
        {
            return n["params"].clone();
        }
    }
    panic!("no chat.stateChanged with {card:?}");
}

/// T-O6-75 a to e, g (W1, P6, O6-Q10): every connection gets the pending card's id and stored mode, a later card's in its place, and neither once it is answered.
#[tokio::test]
async fn t75_the_pending_fields() {
    for mode in ["auto", "ask", "acceptEdits"] {
        let l = L::new(&format!("75{mode}")).await;
        l.mode(mode).await;
        let mut on = l.listen().await;
        let mut off = l.g.d.client().await;
        assert_eq!(l.pending().await, (Value::Null, Value::Null));
        for (n, path) in [LOGIN, APP].into_iter().enumerate() {
            l.done(&[m(path)]).await;
            assert_eq!(l.cards().len(), n + 1);
            let card = id(&l.card());
            for c in [&mut on, &mut off] {
                let s = told(&l, c, Some(&card)).await;
                assert_eq!(s["pendingReviewMode"], mode);
                assert!(s.get("pendingAskId").is_none(), "{s}");
            }
            assert_eq!(l.pending().await, (json!(card), json!(mode)));
        }
        if mode == "ask" {
            l.bring().await;
        } else {
            l.keep().await;
        }
        for c in [&mut on, &mut off] {
            let s = told(&l, c, None).await;
            assert!(s.get("pendingReviewId").is_none(), "{s}");
            assert!(s.get("pendingReviewMode").is_none(), "{s}");
        }
        assert_eq!(l.pending().await, (Value::Null, Value::Null));
    }
}

/// T-O6-75 f (W1, W2, A3 D1): a card of an Auto chat that acts as Ask is still an `auto` one.
#[tokio::test]
async fn t75_degraded_auto() {
    let mut l = L::new("75f").await;
    l.mode("auto").await;
    l.g.auto.notice = Some(svapna_protocol::AUTO_NOTICE_VERSION + 1);
    let l = l.restart().await;
    let mut c = l.g.d.client().await;
    assert_eq!(
        info(&mut c, l.id()).await["autoDegraded"],
        json!(["noticeChanged"])
    );
    l.done(&[m(LOGIN)]).await;
    assert_eq!(l.pending().await, (json!(id(&l.card())), json!("auto")));
}

/// T-O6-76 (W2, W1, K1): a card stored with nobody connected is in `chat.list` at connect, and in the replay with its mode, which stays when the chat's mode changes.
#[tokio::test]
async fn t76_a_card_nobody_saw() {
    let l = L::new("76").await;
    l.mode("auto").await;
    l.done(&[m(LOGIN)]).await;
    let l = l
        .cut(|home, chat| keep_messages(home, chat, |r| r["type"] != "reviewCard"))
        .await;
    let card = l.card();
    assert_eq!(l.pending().await, (card["cardId"].clone(), json!("auto")));
    let mut c = l.listen_after(0).await;
    let seq = card["seq"].as_u64().expect("seq");
    loop {
        let next = c.chat_event(l.id(), Duration::from_secs(10)).await;
        let next = next.expect("the card in the replay");
        if next["seq"].as_u64() == Some(seq) {
            assert_eq!(next["event"], as_event(&card));
            assert_eq!(next["event"]["mode"], "auto");
            break;
        }
    }
    l.mode("ask").await;
    assert_eq!(l.pending().await.1, "auto", "the mode it was stored in");
    l.done(&[m(UTIL)]).await;
    assert_eq!(l.pending().await.1, "ask", "the later card's own");
}
