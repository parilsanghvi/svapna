//! The repeated-failure breaker (P1.4 A12, K2, G4, H7, H8) and no
//! model-call cap (P3 final): T-P1.4-127 to 133.

use serde_json::{Value, json};

use crate::support::{D, F0, call, grammar, of_type, say, turn, types};

fn bad_read() -> Value {
    call("read_file", &json!({ "path": "missing.txt" }))
}

async fn run_script(
    label: &str,
    script: Vec<crate::support::Reply>,
) -> (D, String, Vec<(u64, Value)>) {
    let f = F0::new(label);
    let d = D::start(label);
    d.tt.push_all(script);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    // Keep the fixture alive until the run is over.
    drop(f);
    (d, chat, ev)
}

fn reason(ev: &[(u64, Value)]) -> Value {
    ev.last().map_or(Value::Null, |e| e.1["reason"].clone())
}

/// T-P1.4-127 and 128: three identical failing calls across turns stop the
/// run, naming the call; arguments compare canonically.
#[tokio::test]
async fn t127_t128_breaker() {
    let f = F0::new("t127");
    let d = D::start("t127");
    d.tt.push_all([
        turn(
            &[call("read_file", &json!({ "path": "m.txt", "limit": 5 }))],
            "STOP",
        ),
        turn(
            &[call("read_file", &json!({ "limit": 5, "path": "m.txt" }))],
            "STOP",
        ),
        turn(&[bad_read()], "STOP"),
        turn(&[bad_read()], "STOP"),
        turn(&[bad_read()], "STOP"),
        say("never"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    assert_eq!(
        reason(&ev),
        json!("repeatedToolFailure"),
        "{:?}",
        types(&ev)
    );
    assert_eq!(d.tt.model_requests().len(), 5);
    let msg = ev[ev.len() - 2].1["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        msg.contains("read_file") && msg.contains("missing.txt"),
        "{msg}"
    );
    let r = d.send(&mut c, &chat, "go on").await;
    assert_eq!(r["result"]["taskId"], ev[1].1["taskId"]);
    let ev2 = d.collect(&mut c, &chat).await;
    assert_eq!(
        ev2.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
    d.check_all(&chat, &ev2);
    let _ = d.tt.remaining();
}

/// T-P1.4-129 (K2, G4, H8): what resets the count and what is skipped.
#[tokio::test]
async fn t129_resets() {
    let ok = || turn(&[call("list", &json!({}))], "STOP");
    let other_args = || {
        turn(
            &[call("read_file", &json!({ "path": "other.txt" }))],
            "STOP",
        )
    };
    let other_tool = || turn(&[call("search", &json!({ "pattern": "(" }))], "STOP");
    let layer1 = || turn(&[call("nope", &json!({}))], "STOP");
    let mixed = || {
        turn(
            &[
                call("read_file", &json!({ "path": "README.md" })),
                call("nope", &json!({})),
            ],
            "STOP",
        )
    };
    let b = || turn(&[bad_read()], "STOP");
    let cases: Vec<(&str, Vec<crate::support::Reply>, &str)> = vec![
        (
            "ok resets",
            vec![b(), b(), ok(), b(), b(), say("x")],
            "waiting",
        ),
        (
            "other args reset",
            vec![b(), b(), other_args(), b(), b(), say("x")],
            "waiting",
        ),
        (
            "other tool resets",
            vec![b(), b(), other_tool(), b(), say("x")],
            "waiting",
        ),
        (
            "layer 1 is skipped",
            vec![b(), b(), layer1(), b(), say("x")],
            "repeatedToolFailure",
        ),
        (
            "notRun is skipped",
            vec![b(), b(), mixed(), b(), say("x")],
            "repeatedToolFailure",
        ),
        (
            "schema failures never count",
            vec![layer1(), layer1(), layer1(), say("x")],
            "layer1RetriesExhausted",
        ),
    ];
    for (label, script, want) in cases {
        let (_d, _chat, ev) = run_script("t129", script).await;
        let got = ev.last().map(|e| {
            if e.1["state"] == "waiting" {
                json!("waiting")
            } else {
                e.1["reason"].clone()
            }
        });
        assert_eq!(got, Some(json!(want)), "{label}: {:?}", types(&ev));
    }
}

/// T-P1.4-130: three identical failures in one turn; the next call is
/// `notRun`.
#[tokio::test]
async fn t130_in_one_turn() {
    let (d, chat, ev) = run_script(
        "t130",
        vec![turn(
            &[bad_read(), bad_read(), bad_read(), call("list", &json!({}))],
            "STOP",
        )],
    )
    .await;
    assert_eq!(reason(&ev), json!("repeatedToolFailure"));
    let outcomes: Vec<Value> = of_type(&ev, "toolResult")
        .iter()
        .map(|r| r["outcome"].clone())
        .collect();
    assert_eq!(
        outcomes,
        [
            json!("error"),
            json!("error"),
            json!("error"),
            json!("notRun")
        ]
    );
    let copy = d
        .messages(&chat)
        .into_iter()
        .rfind(|r| r["type"] == "toolResult")
        .expect("r")["modelCopy"]["message"]
        .clone();
    assert!(
        copy.as_str()
            .unwrap_or_default()
            .starts_with("not run: the task stopped because"),
        "{copy}"
    );
    assert_eq!(
        d.log(&chat)
            .iter()
            .filter(|l| l["type"] == "toolCall")
            .count(),
        3
    );
}

/// T-P1.4-131 (H7): the count restarts on continue.
#[tokio::test]
async fn t131_restart_on_continue() {
    let f = F0::new("t131");
    let d = D::start("t131");
    let b = || turn(&[bad_read()], "STOP");
    d.tt.push_all([b(), b(), b(), b(), say("fine")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    assert_eq!(
        reason(&d.run(&mut c, &chat, "one").await),
        json!("repeatedToolFailure")
    );
    let ev = d.run(&mut c, &chat, "two").await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting")),
        "{:?}",
        types(&ev)
    );
}

/// T-P1.4-132 (P3 final): no model-call cap; the old key is an ignored
/// unknown key.
#[tokio::test]
async fn t132_no_cap() {
    let f = F0::new("t132");
    let d = D::with_config("t132", "[agent]\nmax_model_calls_per_task = 1\n");
    for i in 0..60 {
        d.tt.push(turn(
            &[call("list", &json!({ "glob": format!("*.x{i}") }))],
            "STOP",
        ));
    }
    d.tt.push(say("done"));
    let mut c = d.ready().await;
    assert!(
        !c.notes
            .iter()
            .any(|n| n["method"] == "daemon.configWarning")
    );
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
    assert_eq!(d.tt.model_requests().len(), 61);
    assert!(
        !serde_json::to_string(&d.messages(&chat))
            .unwrap_or_default()
            .contains("modelCallCap")
    );
    let cfg = std::fs::read_to_string(d.home().join("config.toml")).unwrap_or_default();
    assert!(cfg.contains("max_model_calls_per_task = 1"));
}

/// T-P1.4-133 [S]: no `modelCallCap` or `max_model_calls_per_task` is left
/// in the code or the generated types.
#[test]
fn t133_no_cap_in_code() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let mut stack = vec![
        root.join("crates"),
        root.join("app").join("src").join("generated"),
    ];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if !p.ends_with("tests") && !p.ends_with("target") {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "rs" || x == "ts") {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                for bad in ["modelCallCap", "ModelCallCap", "max_model_calls_per_task"] {
                    assert!(!text.contains(bad), "{bad} in {}", p.display());
                }
            }
        }
    }
}
