//! The three methods and their errors over the pipe (P1 to P3, P5, W4, W5): T-O1-01, 02, 27, 49, 51, 52, 56, 57 and 59 to 62.

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::h::*;

/// Calls the three methods with a project id and gives the raw answers.
async fn three(c: &mut Client, p: &str) -> [Value; 3] {
    let config = values(&ProjectConfig::default());
    [
        c.call("projectConfig.get", json!({ "projectId": p })).await,
        set(c, p, &Value::Null, &config).await,
        ack(c, p, &Value::Null).await,
    ]
}

/// T-O1-01, 02 (C1, D4, P5): an id that isn't one, or names no project, is `unknownProject` and touches no file.
#[tokio::test]
async fn t01_unknown_projects() {
    let l = L::new("t01");
    let mut c = l.d.client().await;
    let p = l.project();
    let gone = l.project();
    std::fs::remove_file(l.projects().join(format!("{gone}.json"))).expect("remove");
    let before = snap(&l.projects());
    let unknown = json!({ "reason": "unknownProject" });
    for id in [
        p.to_uppercase(),
        format!("{p} "),
        r"..\x".to_owned(),
        "a/b".to_owned(),
        "con".to_owned(),
        String::new(),
        format!("{p}.config"),
        format!("{p}0"),
        new_id(),
        gone,
    ] {
        for r in three(&mut c, &id).await {
            refused(&r, &unknown);
        }
    }
    let homes = std::fs::read_dir(l.d.home()).expect("home");
    let names: Vec<String> = homes
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("config") && n != "config.toml")
        .collect();
    assert_eq!(names, Vec::<String>::new());
    assert_eq!(snap(&l.projects()), before);
    l.put(&p, SMALL);
    let r = three(&mut c, &p).await;
    assert!(r[0].get("result").is_some(), "a known project: {}", r[0]);
}

/// T-O1-27, 57, 59 (P1 to P3, C9, H2): the round of all three methods, with every value at its cap, and the same after a restart.
#[tokio::test]
async fn t57_round() {
    let l = L::new("t57");
    let mut c = l.d.client().await;
    let p = l.project();
    let got = get(&mut c, &p).await;
    assert_eq!(got["config"], values(&ProjectConfig::default()));
    assert_eq!(
        got["status"],
        json!({
            "projectId": p, "state": "ok", "exists": false, "hash": null,
            "file": l.cfg(&p).to_str().expect("utf-8"), "unknownKeys": [],
        })
    );
    assert!(!l.cfg(&p).exists());
    let r = set(&mut c, &p, &Value::Null, &values(&cap())).await;
    assert_eq!(r["result"], json!({ "hash": l.hash(&p) }), "{r}");
    let got = get(&mut c, &p).await;
    assert_eq!(got["config"], values(&cap()));
    assert_eq!(got["status"]["state"], "ok");

    l.put(&p, FULL);
    let got = get(&mut c, &p).await;
    assert_eq!(got["status"]["state"], "changedOutside");
    assert_eq!(got["config"], values(&full()), "the file's own values");
    ack_ok(&mut c, &p, &l.hash(&p)).await;
    ack_ok(&mut c, &p, &l.hash(&p)).await;
    assert_eq!(get(&mut c, &p).await["status"]["state"], "ok");
    let state: Value =
        serde_json::from_slice(&std::fs::read(l.st(&p)).expect("state")).expect("json");
    assert_eq!(state["text"], FULL);

    l.put(&p, "v = = 1");
    let got = get(&mut c, &p).await;
    assert_eq!(got["status"]["problem"], json!({ "kind": "syntax" }));
    assert_eq!(got["config"], Value::Null);
    assert!(got.as_object().expect("object").contains_key("config"));
    l.put(&p, FULL);
    let l = l.restart().await;
    let mut c = l.d.client().await;
    let got = get(&mut c, &p).await;
    assert_eq!(got["status"]["state"], "ok");
    assert_eq!(got["config"], values(&full()));
    assert_eq!(statuses(&mut c, &p, 0).await, Vec::<Value>::new());
}

/// FULL's values with the JSON at `pointer` replaced.
fn with(pointer: &str, value: Value) -> Value {
    let mut config = values(&full());
    *config.pointer_mut(pointer).expect("a field") = value;
    config
}

/// T-O1-49, 67 (W5, P5, N2, O1-Q10): a broken rule is `invalidConfig` with its field, nothing is written or told, and `auto` is accepted.
#[tokio::test]
async fn t49_invalid_values() {
    let l = L::new("t49");
    let mut c = l.d.client().await;
    let p = l.project();
    l.acked(&mut c, &p, FULL).await;
    let _ = get(&mut c, &p).await;
    settle(&mut c, &p, &l.hash(&p)).await;
    let before = l.files(&p);
    let check = full().test[0].clone();
    let globs: Vec<String> = (0..201).map(|i| format!("g{i}")).collect();
    for (pointer, value, field) in [
        ("/gateRetries", json!(11), "gateRetries"),
        ("/test/0/name", json!("x".repeat(81)), "test[0].name"),
        ("/test", json!([check, check]), "test[1].name"),
        ("/test/0/command", json!("a\nb"), "test[0].command"),
        ("/test/0/folder", json!("../x"), "test[0].folder"),
        (
            "/constraint/0/timeoutMinutes",
            json!(61),
            "constraint[0].timeoutMinutes",
        ),
        ("/criteria", json!("x".repeat(1001)), "criteria"),
        ("/testFiles", json!(globs), "testFiles"),
        ("/criticalPaths/0", json!("a/../b"), "criticalPaths[0]"),
        ("/install", json!("a\nb"), "install"),
    ] {
        let r = set(&mut c, &p, &l.hash(&p), &with(pointer, value)).await;
        refused(&r, &json!({ "reason": "invalidConfig", "field": field }));
    }
    assert_eq!(l.files(&p), before);
    assert_eq!(statuses(&mut c, &p, 0).await, Vec::<Value>::new());
    let auto = with("/defaultMode", json!("auto"));
    let r = set(&mut c, &p, &l.hash(&p), &auto).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(get(&mut c, &p).await["config"], auto);
}

/// T-O1-49 (W5, P2, O1-Q9): a value of the wrong type, or a choice that isn't one, is `invalidConfig` with its field too.
#[tokio::test]
async fn t49_wrong_types() {
    let l = L::new("t49-types");
    let mut c = l.d.client().await;
    let p = l.project();
    l.acked(&mut c, &p, FULL).await;
    let before = l.files(&p);
    let mut wrong = Vec::new();
    for (pointer, value, field) in [
        ("/gateRetries", json!("2"), "gateRetries"),
        ("/gateRetries", json!(2.5), "gateRetries"),
        ("/defaultMode", json!("plan"), "defaultMode"),
        ("/escalation", json!("showplan"), "escalation"),
        ("/reviewMinimum", json!("none"), "reviewMinimum"),
        ("/criteria", json!(["x"]), "criteria"),
        ("/testFiles", json!("tests/**"), "testFiles"),
        ("/test/0/name", json!(5), "test[0].name"),
        (
            "/test/0/timeoutMinutes",
            json!("10"),
            "test[0].timeoutMinutes",
        ),
    ] {
        let r = set(&mut c, &p, &l.hash(&p), &with(pointer, value)).await;
        assert_eq!(code(&r), Some(-32602), "{field}: {r}");
        let want = json!({ "reason": "invalidConfig", "field": field });
        if r["error"]["data"] != want {
            wrong.push(format!("{field}: {}", r["error"]));
        }
    }
    assert_eq!(l.files(&p), before, "nothing was written");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-O1-51, 67 (P2, W3, W4): the project is checked first, then the values, the state and `baseHash`; only `invalidConfig` has a field.
#[tokio::test]
async fn t51_order_of_refusals() {
    let l = L::new("t51");
    let mut c = l.d.client().await;
    let p = l.project();
    l.acked(&mut c, &p, SMALL).await;
    let bad = with("/gateRetries", json!(11));
    let good = values(&full());
    let stale = json!("0");
    let r = set(&mut c, &new_id(), &stale, &bad).await;
    refused(&r, &json!({ "reason": "unknownProject" }));
    let r = set(&mut c, &p, &stale, &good).await;
    refused(&r, &json!({ "reason": "hashMismatch" }));
    l.put(&p, FULL);
    let before = l.files(&p);
    let invalid = json!({ "reason": "invalidConfig", "field": "gateRetries" });
    refused(&set(&mut c, &p, &stale, &bad).await, &invalid);
    let held = json!({ "reason": "configHeld" });
    refused(&set(&mut c, &p, &stale, &good).await, &held);
    refused(&set(&mut c, &p, &l.hash(&p), &good).await, &held);
    let r = ack(&mut c, &p, &stale).await;
    refused(&r, &json!({ "reason": "hashMismatch" }));
    assert_eq!(l.files(&p), before);
    l.put(&p, "v = = 1");
    let unreadable = json!({ "reason": "configUnreadable" });
    refused(&set(&mut c, &p, &stale, &bad).await, &invalid);
    refused(&set(&mut c, &p, &stale, &good).await, &unreadable);
    refused(&ack(&mut c, &p, &l.hash(&p)).await, &unreadable);
    refused(&ack(&mut c, &p, &Value::Null).await, &unreadable);
}

/// T-O1-50, 67 (W5, Z5): values that would make the file too large are `invalidConfig` with no field.
#[tokio::test]
async fn t50_too_large() {
    let l = L::new("t50");
    let mut c = l.d.client().await;
    let p = l.project();
    let text = "v = 1\ntestFiles = [\"a\"]\n";
    l.acked(&mut c, &p, &padded(text, MIB - 100)).await;
    let before = l.files(&p);
    let mut config = values(&ProjectConfig::default());
    config["testFiles"] = json!(["x".repeat(300)]);
    let r = set(&mut c, &p, &l.hash(&p), &config).await;
    refused(&r, &json!({ "reason": "invalidConfig" }));
    assert_eq!(l.files(&p), before);
}

/// T-O1-52, 53 (W4, N5, H8): two windows based on the same hash: the first write wins, one at a time or at once.
#[tokio::test]
async fn t52_two_windows() {
    let l = L::new("t52");
    let (mut a, mut b) = (l.d.client().await, l.d.client().await);
    let p = l.project();
    let mismatch = json!({ "reason": "hashMismatch" });
    let r = set(&mut a, &p, &json!("0"), &values(&small())).await;
    refused(&r, &mismatch);
    assert!(!l.cfg(&p).exists());
    let r = set(&mut a, &p, &Value::Null, &values(&small())).await;
    assert!(r.get("result").is_some(), "{r}");
    let h0 = get(&mut b, &p).await["status"]["hash"].clone();
    let r = set(&mut a, &p, &h0, &values(&full())).await;
    assert!(r.get("result").is_some(), "{r}");
    let before = l.files(&p);
    for base in [&h0, &Value::Null] {
        let r = set(&mut b, &p, base, &values(&small())).await;
        refused(&r, &mismatch);
    }
    assert_eq!(l.files(&p), before);
    for round in 0..10 {
        let base = l.hash(&p);
        let (x, y) = (
            with("/gateRetries", json!(round % 5)),
            with("/gateRetries", json!(5 + round % 5)),
        );
        let (rx, ry) = tokio::join!(set(&mut a, &p, &base, &x), set(&mut b, &p, &base, &y));
        let (winner, loser) = if rx.get("result").is_some() {
            (&x, &ry)
        } else {
            (&y, &rx)
        };
        refused(loser, &mismatch);
        assert_eq!(&get(&mut a, &p).await["config"], winner);
    }
}

/// T-O1-56 (P5, Z24): a failed write is -32603, leaves both files and tells nobody, and the next `set` works.
#[tokio::test]
async fn t56_failed_write() {
    let l = L::new("t56");
    let (mut a, mut b) = (l.d.client().await, l.d.client().await);
    let p = l.project();
    l.acked(&mut a, &p, SMALL).await;
    settle(&mut a, &p, &l.hash(&p)).await;
    settle(&mut b, &p, &l.hash(&p)).await;
    let before = l.files(&p);
    let base = l.hash(&p);
    let held = hold(&l.cfg(&p), 1);
    let r = set(&mut a, &p, &base, &values(&full())).await;
    drop(held);
    assert_eq!(code(&r), Some(-32603), "{r}");
    assert_eq!(l.files(&p), before);
    for c in [&mut a, &mut b] {
        assert_eq!(statuses(c, &p, 0).await, Vec::<Value>::new());
    }
    let got = get(&mut a, &p).await;
    assert_eq!(
        (&got["status"]["state"], &got["status"]["hash"]),
        (&json!("ok"), &base)
    );
    let r = set(&mut a, &p, &base, &values(&full())).await;
    assert!(r.get("result").is_some(), "{r}");
}
