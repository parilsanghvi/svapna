//! Try again during an outage, over a real private copy: T-POL1-06.

use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

const PN: &str = "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped.";
const TW1: &str = "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.";

fn outage() -> Vec<Reply> {
    (0..5).map(|_| quick_503()).collect()
}

/// Try again, read to the end of the run it starts.
async fn press(d: &D, c: &mut Client, chat: &str, replies: Vec<Reply>) {
    d.wait_idle(chat).await;
    d.tt.push_all(replies);
    let mut r = c.call("chat.resume", json!({ "chatId": chat })).await;
    while reason(&r) == Some("chatBusy") {
        tokio::time::sleep(Duration::from_millis(10)).await;
        r = c.call("chat.resume", json!({ "chatId": chat })).await;
    }
    assert!(r["result"]["taskId"].is_string(), "chat.resume: {r}");
    d.collect_answering(c, chat, always("allowOnce")).await;
    assert_eq!(d.tt.remaining(), 0, "unused replies");
}

/// C3: `b` is `a` with contents added at its end, byte for byte.
#[track_caller]
fn starts_with(b: &Value, a: &Value, what: &str) {
    for (key, value) in a.as_object().expect("a body") {
        if key != "contents" {
            assert_eq!(value.to_string(), b[key].to_string(), "{what}: {key}");
        }
    }
    let contents = |v: &Value| -> Vec<String> {
        let list = v["contents"].as_array().expect("contents");
        list.iter().map(Value::to_string).collect()
    };
    let (a, b) = (contents(a), contents(b));
    assert!(b.starts_with(&a), "{what}: {a:#?} then {b:#?}");
}

/// T-POL1-06 (TB3, TN1 to TN3, acceptance 4): three presses into the outage and one after it: one note, three more stops, one task, the same request each time, and the edit isn't made again; also with a restart between two presses.
#[tokio::test]
async fn pol1_t06_three_failed_presses() {
    for restarts in [false, true] {
        let w = world(if restarts { "pol1t06r" } else { "pol1t06" });
        let opts = Opts::default();
        let mut d = start(&w, "pol1t06", &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
        d.tt.push_all(outage());
        let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
        assert_eq!(end_state(&ev)["reason"], "transient", "{ev:#?}");
        let task = task_of(&ev);
        let edited = std::fs::read_to_string(clone.join("src/a.txt")).expect("a.txt");
        assert!(edited.contains("A2"), "{edited}");

        press(&d, &mut c, &chat, outage()).await;
        press(&d, &mut c, &chat, outage()).await;
        if restarts {
            let before = (d.messages(&chat), d.tt.model_requests().len());
            drop(c);
            d = restart(&w, d, &opts).await;
            c = d.client().await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let now = (d.messages(&chat), d.tt.model_requests().len());
            assert_eq!(now, before, "nothing resumes by itself");
            let after = json!({ "chatId": chat, "afterSeq": before.0.len() });
            let r = c.call("chat.subscribe", after).await;
            assert!(r.get("result").is_some(), "{r}");
        }
        press(&d, &mut c, &chat, outage()).await;
        press(&d, &mut c, &chat, vec![fin("did it")]).await;

        let msgs = d.messages(&chat);
        let resumed: Vec<usize> = (0..msgs.len())
            .filter(|&i| msgs[i]["type"] == "resumed")
            .collect();
        assert_eq!(resumed.len(), 4);
        for &i in &resumed {
            assert_eq!(msgs[i]["cause"], "providerError", "{}", msgs[i]);
            let running = &msgs[i + 1];
            assert_eq!(
                (&running["type"], &running["state"]),
                (&json!("taskState"), &json!("running"))
            );
        }
        let told: Vec<usize> = (0..msgs.len())
            .filter(|&i| msgs[i]["type"] == "harnessNote" && msgs[i]["text"] == PN)
            .collect();
        assert_eq!(told, [resumed[0] + 2], "one note, at the first press");
        let mirrored = trecs(&d, &chat, "resumed");
        assert_eq!(mirrored.len(), 4);
        assert!(mirrored.iter().all(|r| r["cause"] == "providerError"));
        let stops = recs(&d, &chat, "error");
        assert_eq!(stops.len(), 4, "the first stop and three more");
        assert!(stops.iter().all(|e| e["message"] == TW1), "{stops:#?}");
        let states = recs(&d, &chat, "taskState");
        assert!(states.iter().all(|s| s["taskId"] == task.as_str()));
        assert_eq!(trecs(&d, &chat, "").len(), 1, "one task");
        assert_eq!(recs(&d, &chat, "taskFinished").len(), 1);
        assert_eq!(recs(&d, &chat, "userMessage").len(), 1);

        let edits = recs(&d, &chat, "toolCall");
        let edits = edits.iter().filter(|r| r["name"] == "edit_file").count();
        assert_eq!(edits, 1);
        let now = std::fs::read_to_string(clone.join("src/a.txt")).expect("a.txt");
        assert_eq!(now, edited);

        let sent: Vec<Value> = d.tt.model_requests().into_iter().map(|r| r.body).collect();
        assert_eq!(sent.len(), 1 + 4 * 5 + 1);
        for (i, pair) in sent.windows(2).enumerate() {
            starts_with(&pair[1], &pair[0], &format!("request {}", i + 2));
        }
        let pressed = &sent[6..];
        for body in pressed {
            assert_eq!(
                body["contents"].to_string(),
                pressed[0]["contents"].to_string()
            );
            let last = body["contents"].as_array().and_then(|c| c.last());
            assert_eq!(
                last,
                Some(&json!({ "role": "user", "parts": [{ "text": PN }] }))
            );
        }
        let rows = d.meter();
        let attempts: Vec<u64> = rows.iter().filter_map(|r| r["attempts"].as_u64()).collect();
        assert_eq!(attempts, [1, 5, 5, 5, 5, 1], "{rows:#?}");
        d.check_all(&chat, &[]);
    }
}
