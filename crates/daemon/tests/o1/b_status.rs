//! Who gets `projectConfig.status` and when (P4, I2, Z7, Z8): T-O1-47, 48, 58, 60, 63, 65, 66 and 92.

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::h::*;

fn none() -> Vec<Value> {
    Vec::new()
}

/// T-O1-58, 47, 48, 65 (P2, P4, Z7): a `set` that wrote tells every connection once, and one that changed nothing tells none.
#[tokio::test]
async fn t58_set_tells_everyone() {
    let l = L::new("t58");
    let mut clients = [l.d.client().await, l.d.client().await, l.d.client().await];
    let p = l.project();
    let defaults = values(&ProjectConfig::default());
    let r = set(&mut clients[0], &p, &Value::Null, &defaults).await;
    let hash = l.hash(&p);
    assert_eq!(r["result"], json!({ "hash": hash }), "{r}");
    let want = json!({
        "projectId": p, "state": "ok", "exists": true, "hash": hash,
        "file": l.cfg(&p).to_str().expect("utf-8"), "unknownKeys": [],
    });
    for c in &mut clients {
        assert_eq!(statuses(c, &p, 1).await[0], want);
    }
    let before = l.files(&p);
    let r = set(&mut clients[1], &p, &hash, &defaults).await;
    assert_eq!(r["result"], json!({ "hash": hash }), "{r}");
    assert_eq!(l.files(&p), before);
    for c in &mut clients {
        assert_eq!(statuses(c, &p, 0).await, none());
    }
}

/// T-O1-60, 63, 65 (P3, P4, H7): an outside edit, a second one found by a stale acknowledge, a break, a fix and a deletion each tell every connection once.
#[tokio::test]
async fn t65_each_change_once() {
    let l = L::new("t65");
    let (mut a, mut b) = (l.d.client().await, l.d.client().await);
    let p = l.project();
    l.acked(&mut a, &p, SMALL).await;
    for c in [&mut a, &mut b] {
        settle(c, &p, &l.hash(&p)).await;
    }
    l.put(&p, FULL);
    let h1 = l.hash(&p);
    let got = get(&mut a, &p).await["status"].clone();
    assert_eq!(got["state"], "changedOutside");
    assert!(got["changes"].as_array().is_some_and(|c| !c.is_empty()));
    let _ = get(&mut a, &p).await;
    for c in [&mut a, &mut b] {
        assert_eq!(statuses(c, &p, 1).await[0], got);
    }
    l.put(&p, format!("{FULL}# more\n"));
    let r = ack(&mut b, &p, &h1).await;
    refused(&r, &json!({ "reason": "hashMismatch" }));
    for c in [&mut a, &mut b] {
        assert_eq!(statuses(c, &p, 1).await[0]["hash"], l.hash(&p));
    }
    for (text, state) in [("v = = 1", "unreadable"), (SMALL, "ok")] {
        l.put(&p, text);
        let _ = get(&mut b, &p).await;
        for c in [&mut a, &mut b] {
            assert_eq!(statuses(c, &p, 1).await[0]["state"], state);
        }
    }
    std::fs::remove_file(l.cfg(&p)).expect("delete");
    let _ = get(&mut b, &p).await;
    for c in [&mut a, &mut b] {
        let gone = statuses(c, &p, 1).await;
        assert_eq!(gone[0]["state"], "changedOutside");
        assert_eq!(
            (&gone[0]["exists"], &gone[0]["hash"]),
            (&json!(false), &Value::Null)
        );
    }
    ack_ok(&mut a, &p, &Value::Null).await;
    for c in [&mut a, &mut b] {
        let accepted = statuses(c, &p, 1).await;
        assert_eq!(
            (&accepted[0]["state"], &accepted[0]["exists"]),
            (&json!("ok"), &json!(false))
        );
    }
    assert!(!l.st(&p).exists());
}

/// T-O1-65, 92 (P4, H3, Z8): a new connection is told the projects already read that aren't `ok`, and nothing of the others; after a restart nothing is known until a read.
#[tokio::test]
async fn t65_new_connection() {
    let l = L::new("t65-new");
    let mut a = l.d.client().await;
    let [held, broken, ok, unread] = [l.project(), l.project(), l.project(), l.project()];
    l.put(&held, FULL);
    l.put(&broken, "v = = 1");
    l.acked(&mut a, &ok, SMALL).await;
    l.put(&unread, FULL);
    for p in [&held, &broken, &ok] {
        let _ = get(&mut a, p).await;
    }
    let mut d = l.d.client().await;
    let got = statuses(&mut d, &held, 1).await;
    assert_eq!(got[0]["state"], "changedOutside");
    let got = statuses(&mut d, &broken, 1).await;
    assert_eq!(got[0]["state"], "unreadable");
    for p in [&ok, &unread] {
        assert_eq!(statuses(&mut d, p, 0).await, none());
    }
    let l = l.restart().await;
    let mut a = l.d.client().await;
    assert_eq!(statuses(&mut a, &held, 0).await, none(), "not read yet");
    for (p, count) in [(&held, 1), (&broken, 1), (&ok, 0)] {
        let _ = get(&mut a, p).await;
        assert_eq!(statuses(&mut a, p, count).await.len(), count);
    }
}

/// T-O1-66 (P4, I2): a client that doesn't read while five edits are found ends with the fifth.
#[tokio::test]
async fn t66_slow_client() {
    let l = L::new("t66");
    let (mut a, mut slow) = (l.d.client().await, l.d.client().await);
    let p = l.project();
    for i in 0..5 {
        l.put(&p, format!("{FULL}# {i}\n"));
        let _ = get(&mut a, &p).await;
    }
    let r = slow.call("chat.list", json!({})).await;
    assert!(r.get("result").is_some(), "{r}");
    let mut last = Value::Null;
    while let Some(v) = slow.next_note(std::time::Duration::from_millis(500)).await {
        if v["method"] == "projectConfig.status" {
            last = v["params"].clone();
        }
    }
    assert_eq!(last["projectId"], json!(p));
    assert_eq!(last["hash"], l.hash(&p));
}
