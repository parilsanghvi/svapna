//! The first steps of a real dream, in the daemon that will run them (T-D4-75, and T-D4-09 e).

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use svapna_dream::reading::INSTRUCTIONS;

use crate::lab::{Home, TK1};
use crate::nodes::PA;
use crate::rec::{ENDED, Nights, Pc, STARTED, end_record};
use crate::support::canary_key;
use crate::w::*;

/// A PC with one chat of PA, whose one task is closed; its message holds `text` and what TF reads.
pub fn off(label: &str, text: Option<&str>) -> Off {
    let home = Home::new(label);
    let pc = Pc::on(Nights {
        w: home.open(),
        home,
    });
    if let Some(text) = text {
        let chat = pc.chat(PA);
        let said = format!("tokens=500 key=n1 end. {text}");
        let first = pc.say_text(&chat, STARTED, &said);
        pc.open(&chat, TK1, STARTED, first);
        let finished = json!({ "type": "taskFinished", "taskId": TK1 });
        let last = pc.append(&chat, ENDED, finished);
        pc.record(&chat, end_record(TK1, ENDED, "agent", "P", last));
    }
    let Nights { w, home } = pc.nights;
    drop(w);
    Off::on(home, "22 21:55")
}

fn real() -> How {
    How {
        real_steps: true,
        ..How::default()
    }
}

/// Why each run ended.
pub fn ends(dd: &Dd) -> Vec<Value> {
    let runs = dd.runs().into_iter();
    runs.map(|run| run["ended"]["why"].clone()).collect()
}

fn ledger(dd: &Dd) -> String {
    let file = dd.home().join("dreams").join("ledger.jsonl");
    std::fs::read_to_string(file).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn d4_t75_a_and_d_one_chat_and_a_held_key() {
    let key = canary_key();
    let off = off("d4t75a", Some(&format!("My key is {key} for now.")));
    let how = How {
        key: Some(key.clone()),
        ..real()
    };
    let dd = off.start(&how).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.keys(), ["n1"], "one question");
    let bodies = dd.tf.bodies();
    for body in &bodies {
        assert!(!body.contains(&key), "the key was sent");
        assert!(body.contains("[redacted:svapna key]"), "{body}");
    }
    let asked: Value = serde_json::from_str(bodies.last().expect("a body")).expect("JSON");
    let system = &asked["systemInstruction"]["parts"][0]["text"];
    assert_eq!(*system, INSTRUCTIONS);
    assert_eq!(asked["generationConfig"]["maxOutputTokens"], 16_000);
    assert_eq!(ends(&dd), ["applied"]);
    assert!(ledger(&dd).contains("watermark"));
    dd.to("23 22:30").await;
    assert_eq!(dd.tf.keys(), ["n1"], "what was read isn't read again");
    dd.tf.check(CAP);
    dd.stop().await;
}

/// The first night gives each live memory its first score (D7 NU4), and nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn d4_t75_b_nothing_new() {
    let dd = off("d4t75b", None).start(&real()).await;
    dd.to("22 22:30").await;
    assert_eq!((dd.tf.all().len(), ends(&dd)), (0, vec![json!("applied")]));
    let first = ledger(&dd);
    let events: Vec<Value> = first
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("a line")["event"].clone())
        .collect();
    let live = ["00000000", "11111111", "k3m9q2xa", "p8d2r7wc", "zzzzzzzz"];
    let score =
        |node| json!({ "kind": "scoreSet", "node": node, "value": 50_000, "day": "2026-12-22" });
    assert_eq!(events, live.map(score));
    dd.to("23 22:30").await;
    let both = vec![json!("applied"), json!("empty")];
    assert_eq!((dd.tf.all().len(), ends(&dd)), (0, both));
    assert_eq!(ledger(&dd), first, "the second night");
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn d4_t75_c_dreams_as_shipped() {
    let how = How {
        switched_on: None,
        ..real()
    };
    let dd = off("d4t75c", Some("Go on.")).start(&how).await;
    dd.to("23 12:00").await;
    assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 0));
    dd.stop().await;
}

/// T-D4-09 e: while nobody can tell what is secret, nothing leaves, not even to be counted; then the night goes on.
#[tokio::test(flavor = "multi_thread")]
async fn d4_t09_e_no_list_of_secrets() {
    let how = real();
    let mut dd = off("d4t09e", Some("Go on.")).start(&how).await;
    how.locked.store(true, Ordering::SeqCst);
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.all().len(), 0);
    assert!(!ends(&dd).contains(&json!("empty")), "{:?}", ends(&dd));
    assert!(!ledger(&dd).contains("partFailed"));
    how.locked.store(false, Ordering::SeqCst);
    assert_eq!(dd.now().await, "started");
    until("the question", || dd.tf.requests().len() == 1).await;
    dd.stop().await;
}
