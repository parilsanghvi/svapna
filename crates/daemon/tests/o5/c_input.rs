//! What the hook gathers for the input (I1, I2, I5 to I7, I11, I12): T-O5-33, 36 to 38, 53 and 88.

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::j::*;

async fn send(c: &mut Client, chat: &Chat, method: &str, spans: &Value) {
    let key = if method == "chat.queue" {
        "spans"
    } else {
        "message"
    };
    let r = c
        .call(method, json!({ "chatId": chat.id, key: spans }))
        .await;
    assert!(r.get("result").is_some(), "{method}: {r}");
}

fn typed(text: &str) -> Value {
    json!([{ "origin": "typed", "text": text }])
}

/// T-O5-33, 53 (I2, I12, O5-A11): the task's own messages, oldest first, pasted text marked; one from an earlier task never, and a queued one only once it is delivered.
#[tokio::test]
async fn t33_which_messages() {
    let w = J::new("t33");
    let mut c = w.d.client().await;
    let config = judged(cfg(vec![w.wait("w")], vec![]));
    let chat = w.chat_with(&mut c, &config).await;
    w.release("w");
    w.says(&["DONE"]);
    w.d.tt
        .push_all([calls(&[wr("old.txt", "SENT-olddiff\n")]), fin("x")]);
    send(&mut c, &chat, "chat.send", &typed("SENT-old")).await;
    let ev = w.rest(&mut c, &chat).await;
    w.audit(&chat, &ev);
    w.settled(&chat).await;
    w.d.wait_idle(&chat.id).await;
    assert_eq!(w.last_input()["userMessages"], json!([typed("SENT-old")]));
    for mark in ["w.started", "w.go"] {
        std::fs::remove_file(w.mark(mark)).expect("mark");
    }

    let opening = json!([
        { "origin": "typed", "text": "Fix the parser." },
        { "origin": "pasted", "text": "SENT-paste stack trace" },
    ]);
    w.d.tt
        .push_all([edit(), say("anything else?"), say("still here")]);
    send(&mut c, &chat, "chat.send", &opening).await;
    w.rest(&mut c, &chat).await;
    w.d.wait_idle(&chat.id).await;
    let also = typed("Also keep the API.");
    w.says(&["NOT_DONE a", "DONE"]);
    w.d.tt.push_all([fin("x"), fin("y")]);
    send(&mut c, &chat, "chat.send", &also).await;
    w.started(&mut c, &chat, "w").await;
    let late = typed("And the docs.");
    send(&mut c, &chat, "chat.queue", &late).await;
    w.release("w");
    w.rest(&mut c, &chat).await;
    let inputs = w.inputs().split_off(1);
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs[0]["userMessages"], json!([opening, also]));
    assert_eq!(inputs[1]["userMessages"], json!([opening, also, late]));
    for input in &inputs {
        assert!(!input.to_string().contains("SENT-old"), "{input}");
    }
    w.audit(&chat, &[]);
}

/// T-O5-33, 65 (I2, I12, O3 E5, E9, P6): a plan, a card's answer and the notes around them are no messages; a message that answers a card is one.
#[tokio::test]
async fn t33_notes_and_cards_are_no_messages() {
    let w = J::new("t33n");
    let mut c = w.d.client().await;
    let unit = ck("unit", &format!("[ -e {} ]", w.at("ok")));
    let config = planned(allowing(0, judged(cfg(vec![unit], vec![]))));
    let chat = w.chat_with(&mut c, &config).await;
    w.task(&mut c, &chat, [say("SENT-plan")]).await;
    w.d.wait_idle(&chat.id).await;
    let ev = w
        .try_again(&mut c, &chat, vec![fin("y"), say("SENT-plan")])
        .await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    w.d.wait_idle(&chat.id).await;
    std::fs::write(w.mark("ok"), "").expect("ok");
    w.says(&["DONE"]);
    w.d.tt.push(fin("z"));
    send(&mut c, &chat, "chat.send", &typed("as you say")).await;
    w.rest(&mut c, &chat).await;
    assert_eq!(w.asked().len(), 1, "never for a plan");
    let input = w.last_input();
    assert_eq!(
        input["userMessages"],
        json!([typed("go"), typed("as you say")])
    );
    for held in ["harness note", "SENT-plan", "tryAgain"] {
        assert!(!input.to_string().contains(held), "{held}: {input}");
    }
    w.audit(&chat, &[]);
}

/// T-O5-36 (I5, I12, O5-A16): each check by layer, name and result in run order, and nothing else of it.
#[tokio::test]
async fn t36_the_checks() {
    let w = J::new("t36");
    let mut c = w.d.client().await;
    let config = cfg(
        vec![pass("unit"), ck("unit2", "echo SENT-out; : SENT-cmd")],
        vec![pass("lint")],
    );
    let chat = w.chat_with(&mut c, &judged(config)).await;
    put(&chat, &[("src/a.txt", b"a1\n")]);
    let input = w.input_of(&mut c, &chat).await;
    assert_eq!(
        input["checks"],
        json!([
            { "layer": "tests", "name": "unit", "result": "passed" },
            { "layer": "tests", "name": "unit2", "result": "passed" },
            { "layer": "constraints", "name": "lint", "result": "passed" },
        ])
    );
    for held in ["SENT-", "PASS-OUT"] {
        assert!(!input.to_string().contains(held), "{held}");
    }
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    put(&chat, &[("src/a.txt", b"a1\n")]);
    assert_eq!(w.input_of(&mut c, &chat).await["checks"], json!([]));
}

/// T-O5-37 (I6, O5-A13, O4 D1, D2, C1, P2.2 K1): the guard's two sections, every change once, a rename as two entries, and a path left out of the tree in neither.
#[tokio::test]
async fn t37_the_sections() {
    let w = J::new("t37");
    w.commit(&[
        ("tests/parser_test.rs", b"one\n"),
        ("src/util.rs", b"util\n"),
    ]);
    let mut c = w.d.client().await;
    let config = ProjectConfig {
        test_files: vec!["tests/**".to_owned()],
        check_config: vec!["scripts/**".to_owned()],
        ..only_criteria()
    };
    let chat = w.chat_with(&mut c, &config).await;
    put(
        &chat,
        &[
            ("tests/parser_test.rs", b"two\n"),
            ("scripts/ci-extra.sh", b"exit 0\n"),
            ("src/a.txt", b"A\n"),
            ("src/b.txt", b"B\n"),
        ],
    );
    let src = chat.clone.join("src");
    std::fs::rename(src.join("util.rs"), src.join("helpers.rs")).expect("rename");
    let outside = w.w.base.join("linked.txt");
    std::fs::write(&outside, "SENT-link\n").expect("write");
    std::fs::hard_link(&outside, src.join("linked.txt")).expect("link");
    let input = w.input_of(&mut c, &chat).await;
    assert_eq!(
        paths(&input, "testsAndCheckConfig"),
        ["scripts/ci-extra.sh", "tests/parser_test.rs"]
    );
    assert_eq!(
        paths(&input, "otherChanges"),
        ["src/a.txt", "src/b.txt", "src/helpers.rs", "src/util.rs"]
    );
    for (path, status) in [
        ("scripts/ci-extra.sh", "added"),
        ("tests/parser_test.rs", "modified"),
        ("src/helpers.rs", "added"),
        ("src/util.rs", "deleted"),
    ] {
        assert_eq!(entry(&input, path)["status"], status, "{path}");
    }
    assert!(!input.to_string().contains("linked"), "{input}");
}

/// T-O5-38 (I7, I10, O5-A12, O5-Q4): every changed file is listed with its counts, whatever the budget leaves of its patch.
#[tokio::test]
async fn t38_every_file_is_listed() {
    let w = J::new("t38");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let body = format!("{:0>58}\n", 7).repeat(99) + &format!("{:0>40}\n", 7);
    let shown: String = body.lines().map(|l| format!("+{l}\n")).collect();
    let shown = format!("@@ -0,0 +1,100 @@\n{shown}");
    assert_eq!(shown.len(), 6000);
    for n in 0..500 {
        put(&chat, &[(&format!("src/m{n:0>3}.txt"), body.as_bytes())]);
    }
    let input = w.input_of(&mut c, &chat).await;
    let entries = input["otherChanges"].as_array().expect("entries");
    assert_eq!(entries.len(), 500);
    for (n, e) in entries.iter().enumerate() {
        assert_eq!(e["path"], format!("src/m{n:0>3}.txt"));
        assert_eq!(e["added"], 100, "{n}");
        assert_eq!(e["removed"], 0, "{n}");
        if n < 4 {
            assert_eq!(e["content"], "shown", "{n}");
            assert_eq!(e["patch"], shown, "{n}");
        } else {
            assert_eq!(e["content"], "notShown", "{n}");
            assert_eq!(e["why"], "budget", "{n}");
            assert_eq!(e.get("patch"), None, "{n}");
        }
    }
    assert_eq!(
        input["cuts"],
        json!({ "messagesLeftOut": 0, "patchesCut": 0, "patchesNotShown": 496 })
    );
}

/// T-O5-53 (I12, N2, K8, O5-A15): nothing the agent said, did or was told, no check's output or command, and no earlier verdict is in either judgement's input.
#[tokio::test]
async fn t53_never_in_the_input() {
    let w = J::new("t53");
    w.commit(&[("CLAUDE.md", b"SENT-k\n")]);
    let mut c = w.d.client().await;
    let other = w.chat_with(&mut c, &only_criteria()).await;
    w.says(&["DONE"]);
    w.d.tt.push_all([edit(), fin("x")]);
    send(&mut c, &other, "chat.send", &typed("SENT-l")).await;
    w.rest(&mut c, &other).await;
    w.settled(&other).await;

    let unit = ck("unit", "echo SENT-f; : SENT-g; echo gen > gen.txt");
    let config = judged(cfg(vec![unit], vec![]));
    let chat = w.chat_with(&mut c, &config).await;
    w.says(&["NOT_DONE SENT-j", "DONE"]);
    w.d.tt.push_all([
        calls(&[
            json!({ "text": "SENT-b", "thought": true }),
            text("SENT-a"),
            ed("src/a.txt", "a2", "A2"),
            sh("echo SENT-e; : SENT-d"),
            rd("CLAUDE.md"),
        ]),
        fin("SENT-c"),
        fin("SENT-c2"),
    ]);
    w.go(&mut c, &chat).await;
    assert_eq!(w.ends(&chat), ["failed", "passed"]);
    let inputs = w.inputs().split_off(1);
    assert_eq!(inputs.len(), 2);
    for input in &inputs {
        let text = input.to_string();
        assert!(!text.contains("SENT-"), "{input:#}");
        for key in [
            "changedByChecks",
            "exitCode",
            "output",
            "command",
            "summary",
            "verdict",
        ] {
            assert!(!text.contains(&format!("\"{key}\":")), "{key}: {input:#}");
        }
    }
    assert_eq!(inputs[0], inputs[1], "nothing of the first judgement");
    w.audit(&chat, &[]);
}

/// T-O5-88 (I11, O5-A21, K3): the same facts give the same bytes, also after a restart.
#[tokio::test]
async fn t88_the_same_bytes() {
    let mut w = J::new("t88");
    for round in 0..2 {
        let mut c = w.d.client().await;
        for _ in 0..2 {
            let config = judged(cfg(vec![pass("unit")], vec![]));
            let chat = w.chat_with(&mut c, &config).await;
            put(
                &chat,
                &[("src/a.txt", b"a1\nA2 <&>\n"), ("n.txt", b"new\n")],
            );
            w.input_of(&mut c, &chat).await;
            w.settled(&chat).await;
        }
        drop(c);
        if round == 0 {
            w = w.restart(|_| {}).await;
        }
    }
    let raw: Vec<Vec<u8>> = w.asked().into_iter().map(|r| r.raw).collect();
    assert_eq!(raw.len(), 4);
    assert!(raw.iter().all(|r| *r == raw[0]));
}

/// T-AO-25 (P2.5 AO6): the judge gets the messages of the tasks just before that only answered, oldest first, and none from before any other close.
#[tokio::test]
async fn ao25_messages_over_silent_closes() {
    let w = J::new("ao25");
    let mut c = w.d.client().await;
    for how in [
        "",
        "finish_task",
        "task.markDone",
        "task.close",
        "task.discard",
    ] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        if !how.is_empty() {
            w.d.tt.push(if how == "finish_task" {
                fin("x")
            } else {
                turn(&[text("cut")], "MAX_TOKENS")
            });
            send(&mut c, &chat, "chat.send", &typed("SENT-old")).await;
            w.rest(&mut c, &chat).await;
            w.d.wait_idle(&chat.id).await;
            if how.starts_with("task.") {
                let r = c.call(how, json!({ "chatId": chat.id })).await;
                assert!(r.get("result").is_some(), "{how}: {r}");
                w.drain(&mut c, &chat).await;
            }
        }
        for (asked, said) in [("Which file?", "a.txt."), ("Is it used?", "Yes.")] {
            w.d.tt.push(say(said));
            send(&mut c, &chat, "chat.send", &typed(asked)).await;
            w.rest(&mut c, &chat).await;
            w.d.wait_idle(&chat.id).await;
            assert_eq!(w.task_finished(&chat)["by"], "harness", "{how}");
        }
        w.says(&["DONE"]);
        w.d.tt.push_all([edit(), fin("x")]);
        send(&mut c, &chat, "chat.send", &typed("Fix it.")).await;
        w.rest(&mut c, &chat).await;
        w.settled(&chat).await;
        w.closes(&chat);
        assert_eq!(
            w.last_input()["userMessages"],
            json!([typed("Which file?"), typed("Is it used?"), typed("Fix it.")]),
            "{how}"
        );
    }
}
