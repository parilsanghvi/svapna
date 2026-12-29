//! When layer 5 runs, its place in the gate, and its model (G, R4, L6): T-O5-08 to 14 and 17.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_protocol::{AutoAvailability, ProjectConfig};

use crate::j::*;

/// T-O5-09 (G1, N10, O5-A3): one request in every mode, whatever this build says of Auto.
#[tokio::test]
async fn t09_every_mode_and_build() {
    let mut w = J::new("t09");
    for (available, elevated, modes) in [
        (
            Some(AutoAvailability::Off),
            false,
            &["ask", "acceptEdits"][..],
        ),
        (
            Some(AutoAvailability::Dev),
            false,
            &["ask", "acceptEdits", "auto"],
        ),
        (Some(AutoAvailability::Dev), true, &["auto"]),
    ] {
        w.g.auto.available = available;
        w.g.auto.elevated = elevated;
        w = w.restart(|_| {}).await;
        let mut c = w.d.client().await;
        for mode in modes {
            let row = format!("{available:?} {elevated} {mode}");
            let chat = w
                .chat_with(&mut c, &judged(cfg(vec![pass("unit")], vec![])))
                .await;
            if *mode != "ask" {
                w.mode(&mut c, &chat, mode).await;
            }
            let before = w.asked().len();
            w.says(&["DONE"]);
            let ev = w.task(&mut c, &chat, []).await;
            assert_eq!(w.asked().len(), before + 1, "{row}: {ev:#?}");
            w.closes(&chat);
            w.settled(&chat).await;
        }
    }
}

/// T-O5-10 (G2, N1, O5-A1, O3 B5, O1 I2): one request per gate run that reaches layer 5, and only with criteria left after trimming.
#[tokio::test]
async fn t10_only_with_criteria() {
    let w = J::new("t10");
    let mut c = w.d.client().await;
    let checks = || cfg(vec![pass("unit")], vec![pass("lint")]);
    let none = || cfg(vec![], vec![]);
    for (criteria, config, gate, asked) in [
        ("", checks(), true, None),
        ("   \n\r\n\t ", checks(), true, None),
        ("", none(), false, None),
        ("\u{3000}", none(), false, None),
        ("x", checks(), true, Some("x")),
        (" x ", none(), true, Some("x")),
    ] {
        let chat = w.chat_with(&mut c, &with_criteria(criteria, config)).await;
        let before = w.asked().len();
        if asked.is_some() {
            w.says(&["DONE"]);
        }
        let ev = w.task(&mut c, &chat, []).await;
        let row = format!("{criteria:?} {gate}");
        assert_eq!(w.finished(&chat).len(), usize::from(gate), "{row}");
        let after = w.inputs().split_off(before);
        assert_eq!(after.len(), usize::from(asked.is_some()), "{row}");
        if let Some(text) = asked {
            assert_eq!(after[0]["criteria"], text, "{row}");
        } else if gate {
            assert_eq!(w.completion(&chat), [Value::Null], "{row}");
        } else {
            assert_eq!(w.task_finished(&chat)["checks"], "noneRan", "{row}");
        }
        w.audit(&chat, &ev);
    }
}

/// T-O5-11 (G2, O3 B6): a run keeps the criteria it started with; the next run has the new ones, and is one more request.
#[tokio::test]
async fn t11_one_snapshot_per_run() {
    let w = J::new("t11");
    let mut c = w.d.client().await;
    let config = judged(cfg(vec![w.wait("w")], vec![]));
    let chat = w.chat_with(&mut c, &config).await;
    w.says(&["NOT_DONE a", "DONE"]);
    w.begin(&mut c, &chat, vec![edit(), fin("x"), fin("y")])
        .await;
    let mut ev = w.started(&mut c, &chat, "w").await;
    w.set(&mut c, &chat, &with_criteria("Second.", config))
        .await;
    w.release("w");
    ev.extend(w.rest(&mut c, &chat).await);
    let criteria: Vec<Value> = w.inputs().iter().map(|i| i["criteria"].clone()).collect();
    assert_eq!(criteria, [CRITERIA, "Second."]);
    w.audit(&chat, &ev);
}

/// T-O5-11 (G2, O3 B4, O1 I1): a config changed outside or unreadable holds the run before any request; acknowledged, its criteria are judged.
#[tokio::test]
async fn t11_a_held_config() {
    let w = J::new("t11h");
    let mut c = w.d.client().await;
    for broken in [false, true] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        let file = w.config_file(&chat);
        let first = std::fs::read_to_string(&file).expect("config");
        let next = first.replace(CRITERIA, "Outside.");
        assert_ne!(first, next);
        std::fs::write(&file, if broken { "v = [" } else { &next }).expect("edit");
        let before = w.asked().len();
        let ev = w.task(&mut c, &chat, []).await;
        assert_eq!(w.answers(&chat), [("error".to_owned(), HELD.to_owned())]);
        assert_eq!(w.gates(&chat), Vec::<Value>::new());
        assert_eq!(w.asked().len(), before);
        w.audit(&chat, &ev);
        std::fs::write(&file, &next).expect("mend");
        w.acknowledge(&mut c, &chat).await;
        w.says(&["DONE"]);
        w.d.tt.push(fin("again"));
        let ev = w.go(&mut c, &chat).await;
        assert_eq!(w.asked().len(), before + 1);
        assert_eq!(w.last_input()["criteria"], "Outside.");
        w.audit(&chat, &ev);
    }
}

/// T-O5-12, 62 (G3, H1, H5, N1, O5-A2, O3 B3, T5): with no change, before the checks or after them, nothing is asked, no layer is recorded and nothing reaches the floor.
#[tokio::test]
async fn t12_only_with_changes() {
    let w = J::new("t12");
    let mut c = w.d.client().await;
    let undo = ck("undo", "rm -f tmp.txt");
    for (row, turns, gate) in [
        ("nothing", vec![], false),
        (
            "reverted",
            vec![edit(), calls(&[ed("src/a.txt", "A2", "a2")])],
            false,
        ),
        ("undone", vec![calls(&[wr("tmp.txt", "t\n")])], true),
    ] {
        let config = judged(cfg(vec![undo.clone()], vec![]));
        let chat = w.chat_with(&mut c, &config).await;
        w.d.tt.push_all(turns);
        w.d.tt.push(fin("x"));
        let ev = w.go(&mut c, &chat).await;
        assert_eq!(w.finished(&chat).len(), usize::from(gate), "{row}");
        if gate {
            assert_eq!(w.ends(&chat), ["passed"], "{row}");
            assert_eq!(w.completion(&chat), [Value::Null], "{row}");
            assert_eq!(w.floor(&chat), [], "{row}");
        }
        assert!(w.task_finished(&chat)["commit"].is_null(), "{row}");
        assert_eq!(w.asked().len(), 0, "{row}");
        w.audit(&chat, &ev);
    }
}

/// T-O5-13, 71 (G4, H8, I6, O3 C1, P3, T2, W1): the last check, the guard, the progress record, the request, the end, then the commit, all of the one tree.
#[tokio::test]
async fn t13_its_place() {
    let w = J::new("t13");
    let mut c = w.d.client().await;
    let writes = ck(
        "unit",
        "mkdir -p snapshots; echo snap > snapshots/a.snap; printf 'a1\\nA2 formatted\\na3\\n' > src/a.txt",
    );
    let chat = w
        .chat_with(&mut c, &judged(cfg(vec![writes], vec![pass("lint")])))
        .await;
    let start = tip(&chat.clone);
    let order: Arc<Mutex<Vec<String>>> = Arc::default();
    let at = |what: &'static str| {
        let (order, dir, clone) = (
            Arc::clone(&order),
            w.d.chat_dir(&chat.id),
            chat.clone.clone(),
        );
        let start = start.clone();
        move || {
            let count = |file: &str, kind: &str| {
                jsonl(&dir.join(file))
                    .iter()
                    .filter(|r| r["type"] == kind)
                    .count()
            };
            let last = jsonl(&dir.join("messages.jsonl")).pop().expect("a record");
            assert_eq!(tip(&clone), start, "{what}: no commit yet");
            order.lock().expect("lock").push(format!(
                "{what}: {} checks logged, {} ended, last {} {}",
                count("log.jsonl", "gateCheck"),
                count("messages.jsonl", "gateFinished"),
                last["type"],
                last["layer"],
            ));
        }
    };
    w.seams.after_t1(Some(Box::new(at("guard"))));
    w.on_ask(Some(Box::new(at("request"))));
    w.says(&["DONE"]);
    let ev = w.task(&mut c, &chat, []).await;
    assert_eq!(
        *order.lock().expect("lock"),
        [
            r#"guard: 2 checks logged, 0 ended, last "gateProgress" "constraints""#,
            r#"request: 2 checks logged, 0 ended, last "gateProgress" "completion""#,
        ]
    );
    let records = w.d.messages(&chat.id);
    let progress = records
        .iter()
        .find(|r| r["layer"] == "completion" && r["type"] == "gateProgress")
        .expect("progress");
    assert_eq!(
        *progress,
        json!({ "v": 1, "seq": progress["seq"], "storedAt": progress["storedAt"], "type": "gateProgress",
            "taskId": task_of(&ev), "run": 1, "layer": "completion" })
    );
    assert!(ev.iter().any(|(_, e)| e["layer"] == "completion"), "sent");
    let input = w.last_input();
    assert_eq!(
        paths(&input, "otherChanges"),
        ["snapshots/a.snap", "src/a.txt"]
    );
    let formatted = entry(&input, "src/a.txt")["patch"].as_str().expect("patch");
    assert!(formatted.contains("+A2 formatted\n"), "{formatted}");
    let commit = word(&w.task_finished(&chat)["commit"]);
    assert_eq!(tree(&chat.clone, &commit), w.seams.judged()[0].tree);
    w.on_ask(None);
    w.seams.after_t1(None);
    w.audit(&chat, &ev);
}

/// T-O5-13 (G4, O3 C1): a failed check in either layer means no request.
#[tokio::test]
async fn t13_not_after_a_failure() {
    let w = J::new("t13f");
    let mut c = w.d.client().await;
    for config in [
        cfg(vec![fail("unit")], vec![pass("lint")]),
        cfg(vec![pass("unit")], vec![fail("lint")]),
    ] {
        let chat = w.chat_with(&mut c, &judged(config)).await;
        let ev = w.task(&mut c, &chat, [say("it failed")]).await;
        assert_eq!(w.ends(&chat), ["failed"]);
        assert_eq!(w.completion(&chat), [Value::Null]);
        assert_eq!(w.asked().len(), 0);
        let result = recs(&w.d, &chat.id, "toolResult").pop().expect("result");
        assert_eq!(result.get("gateFailure"), None, "H2a: {result}");
        w.audit(&chat, &ev);
    }
}

/// T-O5-14 (G6, N1, O3 M1): Mark done, Mark done anyway and Discard ask nothing.
#[tokio::test]
async fn t14_not_at_a_users_close() {
    let w = J::new("t14");
    let mut c = w.d.client().await;
    for row in ["markDone", "card", "discard"] {
        let config = judged(cfg(vec![fail("unit")], vec![]));
        let chat = w.chat(&mut c).await;
        if row == "card" {
            w.to_card(&mut c, &chat, config).await;
            let r = w.answer_card(&mut c, &chat, "markDone").await;
            assert!(r.get("result").is_some(), "{r}");
        } else {
            w.set(&mut c, &chat, &config).await;
            w.d.tt.push_all([edit(), say("a"), say("b")]);
            w.go(&mut c, &chat).await;
            w.d.wait_idle(&chat.id).await;
            let r = act(&mut c, row, &chat.id).await;
            assert!(r.get("result").is_some(), "{r}");
        }
        assert_eq!(w.asked().len(), 0, "{row}");
        assert_eq!(w.rows(&chat).len(), 0, "{row}");
    }
}

/// T-O5-08, 16 (L6, Q12, N1, R3): no key switches the judge off; a wrong type gives a warning and the default model.
#[tokio::test]
async fn t08_no_knob() {
    let config = "completionJudge = false\n[gate]\ncompletionJudge = false\n[models]\ncompletionJudge = { enabled = false }\n";
    let w = J::with("t08", with_config(config));
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.input_of_edit(&mut c, &chat).await;
    assert_eq!(model_of(&w.asked()[0]), MODEL);
    let keys = warned(&mut c).await;
    assert!(
        keys.iter().any(|k| k == "models.completionJudge"),
        "{keys:?}"
    );
}

fn model_of(req: &Req) -> String {
    let name = req.path.rsplit("models/").next().unwrap_or_default();
    name.split(':').next().unwrap_or_default().to_owned()
}

/// The keys of every config warning the connection got.
async fn warned(c: &mut Client) -> Vec<String> {
    let _ = c.call("chat.list", json!({})).await;
    c.notes
        .iter()
        .filter(|n| n["method"] == "daemon.configWarning")
        .flat_map(|n| n["params"]["keys"].as_array().cloned().unwrap_or_default())
        .map(|k| word(&k))
        .collect()
}

/// T-O5-17 (R4, A2 R4): the model is read when the daemon starts.
#[tokio::test]
async fn t17_the_model_is_read_at_start() {
    let named = |m: &str| format!("[models]\ncompletionJudge = \"{m}\"\n");
    let mut w = J::with("t17", with_config(&named("gemini-4-flash")));
    let mut c = w.d.client().await;
    std::fs::write(w.d.home().join("config.toml"), named(MODEL)).expect("config");
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.input_of_edit(&mut c, &chat).await;
    drop(c);
    w.g.opts = with_config(&named(MODEL));
    let w = w.restart(|_| {}).await;
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.input_of_edit(&mut c, &chat).await;
    let models: Vec<String> = w.asked().iter().map(model_of).collect();
    assert_eq!(models, ["gemini-4-flash", MODEL]);
}

/// T-O5-17 (R3, R4, P1.2 S14, A3 U5): each connection gets the store's, Auto's and the completion judge's warnings, each once.
#[tokio::test]
async fn t17_warnings_once_per_connection() {
    let config = "[agent]\nlayer1_retries = 99\n[models]\njudgeLight = \"../bad\"\ncompletionJudge = \"gemini-decision-1\"\n";
    let w = J::with("t17w", with_config(config));
    for _ in 0..2 {
        let mut c = w.d.client().await;
        let mut keys = warned(&mut c).await;
        keys.sort();
        assert_eq!(
            keys,
            [
                "agent.layer1_retries",
                "models.completionJudge",
                "models.judgeLight"
            ]
        );
    }
}

impl J {
    /// TASK in one gate run the judge calls done.
    async fn input_of_edit(&self, c: &mut Client, chat: &Chat) -> Value {
        put(chat, &[("src/a.txt", b"a1\nA2\na3\n")]);
        self.input_of(c, chat).await
    }
}

/// T-O5-13, 36 (G4, I5, O5-A16, O3 U4): after a deny in layer 3 the next layer runs, then the judge, told which checks didn't.
#[tokio::test]
async fn t13_after_a_deny() {
    let w = J::new("t13d");
    w.commit(&[("scripts/test.sh", b"#!/bin/sh\n# v1\nexit 0\n")]);
    let mut c = w.d.client().await;
    let chat = w.chat(&mut c).await;
    w.mode(&mut c, &chat, "auto").await;
    let config: ProjectConfig = cfg(
        vec![ck("unit", "./scripts/test.sh"), pass("unit2")],
        vec![pass("lint")],
    );
    w.set(&mut c, &chat, &judged(config)).await;
    w.says(&["DONE"]);
    w.d.tt
        .push_all([calls(&[ed("scripts/test.sh", "# v1", "# v2")]), fin("x")]);
    let r = w.d.send(&mut c, &chat.id, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev =
        w.d.collect_answering(&mut c, &chat.id, always("deny"))
            .await;
    assert_eq!(w.ends(&chat), ["passed"], "{ev:#?}");
    assert_eq!(
        w.last_input()["checks"],
        json!([
            { "layer": "tests", "name": "unit", "result": "notRun" },
            { "layer": "tests", "name": "unit2", "result": "notRun" },
            { "layer": "constraints", "name": "lint", "result": "passed" },
        ])
    );
    assert_eq!(w.asked().len(), 1);
    w.closes(&chat);
    w.audit_asked(&chat, &ev);
}
