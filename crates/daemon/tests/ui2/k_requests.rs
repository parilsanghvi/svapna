//! What no model sees, a home from before, and the version step (N5): U2-82 (the daemon's half), 84 and 86.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::j::{J, judged};
use crate::w::*;

const OUT: &str = "OUT-CANARY-51c9";
const FILE: &str = "src/PATH-CANARY-51c9.txt";
const COMMAND: &str = "echo COMMAND-CANARY-51c9 >> k.log";
const TITLE: &str = "TITLE-CANARY-51c9 go";

/// Every place in the request that holds the check's output is `finish_task`'s result.
#[track_caller]
fn only_through_finish_task(request: &Value) -> usize {
    let mut found = 0;
    for part in request["contents"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| c["parts"].as_array().into_iter().flatten())
    {
        let held = part.to_string().matches(OUT).count();
        if held > 0 {
            assert_eq!(part["functionResponse"]["name"], "finish_task", "{part}");
            found += held;
        }
    }
    let all = request.to_string().matches(OUT).count();
    assert_eq!(all, found, "outside the contents: {request}");
    found
}

/// U2-86, 52, 59: over a run with the action judge, a failed gate, its plan, another try, the completion judge and a next task, no request holds a new field, a label or a stored time, and the check's output reaches a model only as `finish_task`'s result.
#[tokio::test]
async fn u86_no_model_sees_any_of_it() {
    let j = J::new("u86");
    let mut c = j.d.client().await;
    let chat = j.chat(&mut c).await;
    j.mode(&mut c, &chat, "auto").await;
    let command = format!("printf 'OUT-CANARY-%s\\n' 51c9; [ -e {} ]", j.at("ok"));
    let config = planned(allowing(0, judged(cfg(vec![ck("lint", &command)], vec![]))));
    j.set(&mut c, &chat, &config).await;
    j.auto.fj.out(allow_l());
    j.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2"), wr(FILE, "new\n")]),
        calls(&[sh(COMMAND)]),
        fin("first"),
        say("my plan"),
    ]);
    let r = j.d.send(&mut c, &chat.id, TITLE).await;
    assert!(r.get("result").is_some(), "{r}");
    j.rest(&mut c, &chat).await;
    idle(&mut c, &chat.id).await;
    let card = j.card(&chat);
    assert_eq!(card["plan"], "shown", "{card}");
    j.auto.fj.done();
    assert_eq!(j.auto.fj.calls(), 1);

    std::fs::write(j.mark("ok"), "").expect("ok");
    j.says(&["DONE"]);
    j.try_again(&mut c, &chat, vec![fin("again")]).await;
    j.closes(&chat);
    j.settled(&chat).await;
    idle(&mut c, &chat.id).await;
    j.d.tt.push(say("hello"));
    j.go(&mut c, &chat).await;

    let records = j.d.messages(&chat.id);
    let failed = &j.finished(&chat)[0];
    assert_eq!(failed["failedOutput"]["text"], OUT, "{failed}");
    let requests = j.d.tt.requests();
    assert_eq!(j.asked().len(), 1, "one completion call");
    body(&requests, &records);
    let holds: Vec<usize> = requests
        .iter()
        .map(|r| only_through_finish_task(&r.body))
        .collect();
    assert!(holds.iter().any(|n| *n > 0), "{holds:?}");
    let made = made(&records);
    for input in j.auto.fj.inputs.lock().expect("inputs").iter() {
        let input = serde_json::to_value(input).expect("json");
        clean(&input, &made, "the action judge's input");
        assert!(!input.to_string().contains(OUT), "{input}");
        assert!(input.to_string().contains("COMMAND-CANARY"), "{input}");
    }
}

/// The chats of a home from before.
struct Old {
    card: Chat,
    done: Chat,
    unused: Chat,
    stopped: Chat,
    queued: Chat,
}

impl Old {
    fn all(&self) -> [&Chat; 5] {
        [
            &self.card,
            &self.done,
            &self.unused,
            &self.stopped,
            &self.queued,
        ]
    }

    /// Takes every new field out of the home, and the counts of the finished task's usage, as main summed them.
    fn age(&self, home: &Path) {
        for chat in self.all() {
            if records_file(home, chat).exists() {
                aged(home, &chat.id);
            }
        }
        rewrite(home, &self.done.id, "messages.jsonl", |r| {
            if r["type"] == "taskFinished" {
                r["usage"]["agent"]["inputTokens"] = Value::Null;
            }
        });
    }
}

fn records_file(home: &Path, chat: &Chat) -> PathBuf {
    home.join("chats").join(&chat.id).join("messages.jsonl")
}

fn bytes(home: &Path, chat: &Chat) -> Vec<u8> {
    std::fs::read(records_file(home, chat)).unwrap_or_default()
}

/// One chat of each kind, the last with a run going and a message queued.
async fn a_home(g: &G, c: &mut Client) -> Old {
    let card = g.chat(c).await;
    g.to_card(c, &card, cfg(vec![fail("lint")], vec![])).await;
    let done = g.chat(c).await;
    g.set(c, &done, &cfg(vec![], vec![])).await;
    g.task(c, &done, []).await;
    g.settled(&done).await;
    let unused = g.chat(c).await;
    let stopped = g.chat(c).await;
    let held = || say("never").with_step(1, Step::Gate(gate()));
    let started = |chat: &Chat| {
        let records = g.d.messages(&chat.id);
        records.iter().any(|r| r["type"] == "messageStarted")
    };
    g.begin(c, &stopped, vec![held()]).await;
    eventually("the first words", || started(&stopped)).await;
    g.stop(c, &stopped).await;
    idle(c, &stopped.id).await;
    let queued = g.chat(c).await;
    g.begin(c, &queued, vec![held()]).await;
    eventually("the first words", || started(&queued)).await;
    let p = json!({ "chatId": queued.id, "spans": typed("later") });
    let r = c.call("chat.queue", p).await;
    assert!(r.get("result").is_some(), "{r}");
    Old {
        card,
        done,
        unused,
        stopped,
        queued,
    }
}

/// U2-84: a home with none of the new fields starts, lists, opens, goes on and closes, and no old line changes.
#[tokio::test]
async fn u84_a_home_from_before() {
    let g = G::with("u84", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let old = a_home(&g, &mut c).await;
    drop(c);
    let mut was = Vec::new();
    let g = g
        .restart(|home| {
            old.age(home);
            was = old.all().map(|chat| bytes(home, chat)).to_vec();
        })
        .await;
    let mut c = g.d.client().await;
    by_message(&g);
    for chat in old.all() {
        let listed = info(&mut c, &chat.id).await;
        let got = get(&mut c, &chat.id).await;
        assert_eq!(card_of(&listed), card_of(&got));
        for e in got["events"].as_array().expect("events") {
            for key in NEW {
                assert!(e.get(key).is_none(), "{key}: {e}");
                assert!(e["event"].get(key).is_none(), "{key}: {e}");
            }
        }
    }
    let card = word(&g.card(&old.card)["cardId"]);
    shows(&mut c, &old.card.id, Some(&card), "the old card").await;
    let usage = g.task_finished(&old.done)["usage"]["agent"].clone();
    assert_eq!(usage["inputTokens"], Value::Null);
    assert_eq!(info(&mut c, &old.stopped.id).await["state"], "stopped");
    let queue = g.d.chat_dir(&old.queued.id).join("queue.json");
    let queue = std::fs::read_to_string(queue).expect("the queue");
    assert!(queue.contains("later"), "{queue}");

    let r = g.answer_card(&mut c, &old.card, "markDone").await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    for chat in [&old.done, &old.stopped, &old.queued] {
        let ev = g.go(&mut c, chat).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
        idle(&mut c, &chat.id).await;
    }
    for (chat, was) in old.all().iter().zip(&was) {
        assert!(bytes(g.d.home(), chat).starts_with(was), "an old line");
    }
    let p = json!({ "chatId": old.unused.id, "ifUnused": true });
    let r = c.call("chat.delete", p).await;
    assert_eq!(r["result"]["deleted"], true, "{r}");
}

/// U2-82: the daemon refuses a window of the version before, and says its own version.
#[tokio::test]
async fn u82_an_older_window_is_refused() {
    let g = G::new("u82");
    let pipe = svapna_ipc::home::pipe_name_for_home(g.d.home()).expect("pipe");
    let token = g.d.home().join("daemon").join("token");
    let token = std::fs::read_to_string(token).expect("token");
    let mut c = Client::open(&pipe).await;
    let version = json!({
        "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID"),
    });
    let hello = json!({
        "protocolVersion": PROTO - 1, "clientVersion": version, "token": token.trim(),
    });
    let r = c.call("daemon.hello", hello).await;
    assert_eq!(code(&r), Some(-32003), "{r}");
    assert_eq!(r["error"]["data"]["protocolVersion"], PROTO, "{r}");
}
