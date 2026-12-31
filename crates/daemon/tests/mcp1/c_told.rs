//! What every window hears, and when: T-MCP1-21, 37 and 47.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::KeyStoreError;

use crate::h::*;

/// Both windows were told once, the same, in this state.
async fn told_once(a: &mut Window, b: &mut Window, state: &str, what: &str) -> Value {
    let (first, second) = (a.told().await, b.told().await);
    assert_eq!(first.len(), 1, "{what}: {first:?}");
    assert_eq!(first, second, "{what}");
    assert_eq!(first[0]["state"], state, "{what}");
    first[0].clone()
}

/// T-MCP1-47: each change with each method is told once to every window, the one that made it too.
#[tokio::test]
async fn t47_each_change_once() {
    let (t, mut a, mut b) = T::new("t47").await;
    let _ = (a.list(&t.pa).await, b.list(&t.pa).await);
    assert_eq!(a.told().await, Vec::<Value>::new(), "nothing is wrong");
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    let _ = told_once(&mut a, &mut b, "ok", "add").await;
    let base = b.view(&t.pa, &id).await["hash"].clone();
    let edit = json!({ "serverId": id, "base": base, "server": service("S1", SITE, Some(KEY2)) });
    let _ = b.done("toolServers.edit", edit).await;
    let _ = told_once(&mut a, &mut b, "ok", "edit").await;
    for on in [false, true] {
        let params = json!({ "serverId": id, "on": on });
        assert_eq!(a.done("toolServers.setOn", params).await, json!({}));
        let _ = told_once(&mut a, &mut b, "ok", "setOn").await;
    }

    let text = t.text();
    let outside = text.replace("\"S1\"", "\"ZebraQuill\"");
    t.put(&outside);
    for _ in 0..3 {
        let _ = (a.list(&t.pa).await, b.list(&t.pb).await);
    }
    let held = told_once(&mut a, &mut b, "changedOutside", "outside").await;
    let hash = json!({ "hash": held["hash"] });
    let _ = a.done("toolServers.putBack", hash.clone()).await;
    let _ = told_once(&mut a, &mut b, "ok", "putBack").await;
    t.put(&outside);
    let _ = a.list(&t.pa).await;
    let _ = told_once(&mut a, &mut b, "changedOutside", "outside again").await;
    t.put(&text);
    let _ = a.list(&t.pa).await;
    let _ = told_once(&mut a, &mut b, "ok", "back by hand").await;
    t.put(&outside);
    let _ = a.list(&t.pa).await;
    let _ = told_once(&mut a, &mut b, "changedOutside", "a third time").await;
    let _ = b.done("toolServers.acceptChange", hash).await;
    let _ = told_once(&mut a, &mut b, "ok", "acceptChange").await;
    let _ = a
        .done("toolServers.remove", json!({ "serverId": id }))
        .await;
    let _ = told_once(&mut a, &mut b, "ok", "remove").await;

    let own = |line: &Value| {
        line["target"]
            .as_str()
            .is_some_and(|t| t.starts_with("svapna_mcp"))
    };
    let lines: Vec<Value> = logged(&id).into_iter().filter(own).collect();
    let kinds: Vec<&Value> = lines.iter().map(|line| &line["change"]).collect();
    let want = ["add", "edit", "switch", "switch", "remove"].map(|kind| json!(kind));
    assert_eq!(kinds, want.iter().collect::<Vec<_>>(), "{lines:?}");
    for word in ["ZebraQuill", SITE] {
        assert!(!log_text().contains(word), "{word} is in the log");
    }
    t.swept(&[&a, &b], &[KEY, KEY2]);
}

/// The status a window gets because it connected; memory's comes after it.
async fn greeted(t: &T) -> Vec<Value> {
    let mut window = Window::open(&t.d).await;
    let mut out = Vec::new();
    loop {
        let note = window.c.next_note(Duration::from_secs(20)).await;
        let note = note.expect("memory's status");
        if note["method"] == "memory.status" {
            return out;
        }
        if note["method"] == CHANGED {
            out.push(note["params"].clone());
        }
    }
}

/// T-MCP1-47: a new window hears of a list that is held or unreadable, and nothing when it is `ok`.
#[tokio::test]
async fn t47_a_new_window() {
    let (t, mut a, _b) = T::new("t47b").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    let text = t.text();
    assert_eq!(greeted(&t).await, Vec::<Value>::new());
    for (new, state) in [
        (text.replace("\"S1\"", "\"Mine\""), "changedOutside"),
        ("v = 1\n[[server\n".to_owned(), "unreadable"),
    ] {
        t.put(&new);
        let status = a.list(&t.pa).await["status"].clone();
        assert_eq!(status["state"], state);
        assert_eq!(greeted(&t).await, [status], "{state}");
    }
    t.put(&text);
    let _ = a.list(&t.pa).await;
    assert_eq!(greeted(&t).await, Vec::<Value>::new());
}

/// T-MCP1-47 ("Methods"): a new window hears of an outside change nobody has asked about yet.
#[tokio::test]
async fn t47_a_new_window_is_the_first_to_look() {
    let (t, mut a, _b) = T::new("t47c").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    t.put(&t.text().replace("\"S1\"", "\"Mine\""));
    let told = greeted(&t).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["state"], "changedOutside");
}

/// T-MCP1-21: a change made while svapna was closed is told after the start.
#[tokio::test]
async fn t21_changed_while_closed() {
    let (t, mut a, b) = T::new("t21").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    t.put(&t.text().replace("\"S1\"", "\"Mine\""));
    drop((a, b));
    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    let told = a.changed(Duration::from_secs(20)).await.expect("told");
    assert_eq!(told["state"], "changedOutside");
    assert_eq!(a.list(&t.pa).await["servers"][0]["name"], "S1");
}

/// T-MCP1-37: a key that couldn't be deleted is told to every window and to a new one, until the next start.
#[tokio::test]
async fn t37_a_key_that_is_left() {
    let (t, mut a, mut b) = T::new("t37").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let _ = (a.told().await, b.told().await);
    t.ks.fail_from(Op::Delete, 1, KeyStoreError::Failed);
    let _ = a
        .done("toolServers.remove", json!({ "serverId": id }))
        .await;
    let status = told_once(&mut a, &mut b, "ok", "remove").await;
    assert_eq!(status["keysLeft"], 1);
    assert_eq!(greeted(&t).await, [status]);
    t.ks.heal();
    drop((a, b));
    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    assert_eq!(a.list(&t.pa).await["status"]["keysLeft"], 0);
    assert_eq!(t.kept(), Vec::<String>::new());
}
