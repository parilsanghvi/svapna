//! Which model a chat has, from its birth on (T-C3-09, 10, 12, 13, 46).

use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::a3::World;
use crate::cl::{self, FABLE, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, HYDROGEN, How, T, model_of, remove_key, set_key, until};
use crate::support::{Client, F0, Reply, all_files, jsonl, say};
use crate::turns::cut;

const GEMINI: ProviderId = ProviderId::Gemini;
const CLAUDE: ProviderId = ProviderId::Claude;

fn on(model: &str) -> (Value, Value) {
    let provider = if model.starts_with("claude-") {
        "claude"
    } else {
        "gemini"
    };
    (json!(model), json!(provider))
}

/// Runs one message and asserts that it went to `model` and nowhere else.
async fn goes_to(t: &T, c: &mut Client, chat: &str, model: &str) {
    let before = (t.bodies().len(), t.tt.requests().len());
    let is_claude = model.starts_with("claude-");
    if is_claude {
        t.push([says("Hello.")]);
    } else {
        t.tt.push(say("Hello."));
    }
    t.say(c, chat, "hello").await;
    let after = (t.bodies().len(), t.tt.requests().len());
    if is_claude {
        assert_eq!(after, (before.0 + 1, before.1), "{model}");
        assert_eq!(t.last_body()["model"], model);
    } else {
        assert_eq!(after, (before.0, before.1 + 1), "{model}");
        let request = t.tt.requests().pop().expect("a request");
        assert!(request.path.contains(model), "{}", request.path);
    }
    assert_eq!(model_of(c, chat).await, on(model));
}

/// The model a chat's records name: the open tasks', the calls' and the meter rows', with the rows' provider.
fn recorded(t: &T, chat: &str) -> Vec<(Value, Value)> {
    let tasks = t.tasks(chat).into_iter();
    let opened = tasks.filter(|record| record.get("systemPromptVersion").is_some());
    let calls = t.log(chat).into_iter().filter(|r| r["type"] == "modelCall");
    let named = opened.chain(calls).map(|record| {
        let model = record["model"].as_str().expect("a model").to_owned();
        on(&model)
    });
    let rows = t.meter().into_iter().filter(|row| row["chatId"] == chat);
    named
        .chain(rows.map(|row| (row["model"].clone(), row["provider"].clone())))
        .collect()
}

async fn start_model(c: &mut Client, chat: &str) -> Value {
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    got["result"]["startModel"].clone()
}

#[tokio::test]
async fn t09_a_chat_keeps_the_model_it_was_born_with() {
    let f = F0::new("c3t09");
    let t = T::start("c3t09", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let one = t.create(&mut c, &f.repo).await;
    drop(c);
    let t = t.restart(&How::wake(HELIUM)).await;
    let mut c = t.client().await;
    let two = t.create(&mut c, &f.repo).await;
    goes_to(&t, &mut c, &one, SONNET).await;
    goes_to(&t, &mut c, &two, HELIUM).await;
    drop(c);
    let t = t.restart(&How::wake(HYDROGEN)).await;
    let mut c = t.client().await;
    goes_to(&t, &mut c, &one, SONNET).await;
    goes_to(&t, &mut c, &two, HELIUM).await;
    for (chat, model) in [(&one, SONNET), (&two, HELIUM)] {
        assert_eq!(recorded(&t, chat), vec![on(model); 6], "two tasks");
        assert_eq!(start_model(&mut c, chat).await, Value::Null);
    }
    t.done();
}

#[tokio::test]
async fn t09_a_name_the_menu_doesnt_have() {
    for born in [HYDROGEN, FABLE] {
        let f = F0::new("c3t09b");
        let t = T::start("c3t09b", &BOTH, &How::wake(born));
        let mut c = t.client().await;
        let chat = t.create(&mut c, &f.repo).await;
        assert_eq!(start_model(&mut c, &chat).await, born);
        goes_to(&t, &mut c, &chat, born).await;
        t.pick(&chat, OPUS);
        drop(c);
        let t = t.restart(&How::default()).await;
        let mut c = t.client().await;
        assert_eq!(start_model(&mut c, &chat).await, born, "after a switch");
        goes_to(&t, &mut c, &chat, OPUS).await;
        t.done();
    }
}

/// Makes the home one of the version before: no chat has a model, and svapna has kept no name.
fn old_home(home: &Path) {
    let _ = std::fs::remove_file(home.join("models.state.json"));
    for (file, bytes) in all_files(&home.join("chats")) {
        if file.ends_with("meta.json") {
            let mut meta: Value = serde_json::from_slice(&bytes).expect("a meta");
            meta.as_object_mut().expect("an object").remove("model");
            std::fs::write(&file, meta.to_string()).expect("the old meta");
        }
    }
}

/// The files that hold the chats, with their bytes; a chat's workspace record is checked anew at each start.
fn chat_files(t: &T) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let all = all_files(&t.still_home().join("chats")).into_iter();
    let mut kept: Vec<_> = all
        .filter(|(file, _)| {
            let is_lines = file.extension().is_some_and(|end| end == "jsonl");
            is_lines || file.ends_with("meta.json")
        })
        .collect();
    kept.sort();
    kept
}

fn kept_state(t: &T) -> Value {
    let text = std::fs::read_to_string(t.home().join("models.state.json"));
    serde_json::from_str(&text.expect("what svapna keeps")).expect("JSON")
}

#[tokio::test]
async fn t10_chats_from_before() {
    for (label, first, want) in [
        ("a name", How::wake(HYDROGEN), HYDROGEN),
        ("none", How::default(), HELIUM),
        ("no valid one", How::wake("../bad name"), HELIUM),
        ("Claude's", How::wake(OPUS), HELIUM),
    ] {
        let f = F0::new("c3t10");
        let t = T::start("c3t10", &BOTH, &How::wake(HELIUM));
        let mut c = t.client().await;
        let chats = [
            t.create(&mut c, &f.repo).await,
            t.create(&mut c, &f.repo).await,
        ];
        goes_to(&t, &mut c, &chats[0], HELIUM).await;
        drop(c);
        let t = t.restart_after(&first, old_home).await;
        let files = chat_files(&t);
        let state = json!({ "v": 1, "chats": want });
        assert_eq!(kept_state(&t), state, "{label}: before any chat is opened");
        let mut t = t.restart(&How::wake(SONNET)).await;
        for _ in 0..2 {
            assert_eq!(chat_files(&t), files, "{label}: no old file is rewritten");
            assert_eq!(kept_state(&t), state, "{label}");
            t = t.restart(&How::wake(SONNET)).await;
        }
        let mut c = t.client().await;
        for chat in &chats {
            goes_to(&t, &mut c, chat, want).await;
        }
        let new = t.create(&mut c, &f.repo).await;
        goes_to(&t, &mut c, &new, SONNET).await;
        t.done();
    }
}

/// The changes of model are events like any other: each window hears them once, in order.
#[tokio::test]
async fn t12_changes_of_model_are_replayed() {
    let f = F0::new("c3t12");
    let t = T::start("c3t12", &BOTH, &How::wake(SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    goes_to(&t, &mut c, &chat, SONNET).await;
    let models = [OPUS, HELIUM, SONNET];
    for model in models {
        t.pick(&chat, model);
    }
    drop(c);
    let t = t.restart(&How::default()).await;
    let (mut a, mut b) = (t.client().await, t.client().await);
    let got = a.call("chat.get", json!({ "chatId": chat })).await;
    let events = got["result"]["events"].as_array().expect("events").clone();
    let changes = |events: &[Value]| {
        let changes = events
            .iter()
            .filter(|e| e["event"]["type"] == "modelChanged");
        let changes = changes.map(|e| {
            let model = e["event"]["model"].as_str().expect("a model").to_owned();
            (e["seq"].as_u64().expect("a seq"), model)
        });
        changes.collect::<Vec<(u64, String)>>()
    };
    let told = changes(&events);
    let names: Vec<&str> = told.iter().map(|(_, model)| model.as_str()).collect();
    assert_eq!(names, models);
    assert!(told.windows(2).all(|two| two[0].0 < two[1].0), "{told:?}");

    let params = json!({ "chatId": chat, "afterSeq": told[0].0 });
    let subscribed = b.call("chat.subscribe", params).await;
    assert!(subscribed.get("result").is_some(), "{subscribed}");
    let mut heard = Vec::new();
    for _ in 0..2 {
        let wait = std::time::Duration::from_secs(30);
        heard.push(b.chat_event(&chat, wait).await.expect("a change"));
    }
    assert_eq!(changes(&heard), told[1..]);
    goes_to(&t, &mut a, &chat, SONNET).await;
    t.done();
}

/// Adds a record to a chat as the daemon would have before it was killed.
fn add(home: &Path, chat: &str, mut record: Value) {
    let file = home.join("chats").join(chat).join("messages.jsonl");
    let seq = jsonl(&file).len() + 1;
    record["v"] = json!(1);
    record["seq"] = json!(seq);
    let text = std::fs::read_to_string(&file).expect("the records");
    std::fs::write(&file, format!("{text}{record}\n")).expect("one more");
}

#[tokio::test]
async fn t13_repair_writes_the_chats_own_model() {
    for changes in [false, true] {
        let f = F0::new("c3t13");
        let t = T::start("c3t13", &BOTH, &How::wake(SONNET));
        let mut c = t.client().await;
        let chat = t.create(&mut c, &f.repo).await;
        t.push([cut(&[cl::text("Half a")])]);
        t.send(&mut c, &chat, "hello").await;
        until("the text", || {
            let records = t.messages(&chat);
            records.iter().any(|record| record["type"] == "partEnd")
        })
        .await;
        let script = (!changes).then(|| says("Done."));
        let change = |home: &Path| {
            if changes {
                add(
                    home,
                    &chat,
                    json!({ "type": "modelChanged", "model": HELIUM }),
                );
            }
        };
        let after = t.killed(&How::wake(HELIUM), script, change);
        let repaired = |t: &T| {
            let rows = t.meter().into_iter();
            let mut rows = rows.filter(|row| row["tokensComplete"] == false);
            rows.next()
        };
        until("the repair's row", || repaired(&after).is_some()).await;
        let row = repaired(&after).expect("a row");
        let whose = (row["model"].clone(), row["provider"].clone());
        assert_eq!(whose, on(SONNET), "changes: {changes}");
    }
}

/// The rows of T-C3-46 that need no restart: what was there before the second key came.
#[tokio::test]
async fn t46_two_keys_and_no_name_in_config() {
    for (row, first, model) in [
        ("a", CLAUDE, SONNET),
        ("b", GEMINI, HELIUM),
        ("h", CLAUDE, HELIUM),
    ] {
        let f = F0::new("c3t46");
        let t = T::start("c3t46", &[first], &How::default());
        let mut c = t.client().await;
        let old = t.create(&mut c, &f.repo).await;
        let born = model_of(&mut c, &old).await;
        assert_eq!(born, on(if first == CLAUDE { SONNET } else { HELIUM }));
        set_key(&mut c, GEMINI, &t.key).await;
        set_key(&mut c, CLAUDE, &t.claude).await;
        if row == "h" {
            remove_key(&mut c, CLAUDE).await;
        }
        let new = t.create(&mut c, &f.repo).await;
        assert_eq!(model_of(&mut c, &new).await, on(model), "{row}");
        assert_eq!(model_of(&mut c, &old).await, born, "{row}");
        assert!(t.bodies().is_empty() && t.tt.requests().is_empty(), "{row}");
        goes_to(&t, &mut c, &new, model).await;
        t.done();
    }

    let f = F0::new("c3t46e");
    let t = T::start("c3t46e", &BOTH, &How::default());
    let mut c = t.client().await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await, on(HELIUM), "e");
}

#[tokio::test]
async fn t46_the_newest_chat_decides() {
    let f = F0::new("c3t46b");
    let t = T::start("c3t46b", &[CLAUDE], &How::default());
    let mut c = t.client().await;
    let moved = t.create(&mut c, &f.repo).await;
    set_key(&mut c, GEMINI, &t.key).await;
    t.pick(&moved, OPUS);
    drop(c);
    let t = t.restart(&How::default()).await;
    let mut c = t.client().await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await, on(OPUS), "c");
    drop(c);
    let t = t.restart(&How::wake(HELIUM)).await;
    let mut c = t.client().await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await, on(HELIUM), "g");
    assert_eq!(model_of(&mut c, &moved).await, on(OPUS), "g");

    let t = T::start("c3t46d", &[GEMINI], &How::default());
    let mut c = t.client().await;
    let older = t.create(&mut c, &f.repo).await;
    remove_key(&mut c, GEMINI).await;
    set_key(&mut c, CLAUDE, &t.claude).await;
    t.create(&mut c, &f.repo).await;
    set_key(&mut c, GEMINI, &t.key).await;
    goes_to(&t, &mut c, &older, HELIUM).await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(
        model_of(&mut c, &new).await,
        on(SONNET),
        "d: the newest made"
    );

    let t = T::start("c3t46f", &BOTH, &How::default());
    let mut c = t.client().await;
    t.create(&mut c, &f.repo).await;
    drop(c);
    let t = t.restart_after(&How::wake(HYDROGEN), old_home).await;
    let t = t.restart(&How::default()).await;
    let mut c = t.client().await;
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await, on(HYDROGEN), "f");
}

/// The first reading of a project asks the model a new chat would start on (M6).
#[tokio::test]
async fn t09_t46_the_first_reading_of_a_project() {
    for (how, want) in [(How::default(), SONNET), (How::wake(HELIUM), HELIUM)] {
        let w = World::new("c3t09r");
        let t = T::start("c3t09r", &[CLAUDE], &how.on(&w));
        let mut c = t.client().await;
        set_key(&mut c, GEMINI, &t.key).await;
        t.push([cl::error(404, "not_found_error", "no such model")]);
        let gone = json!({ "code": 404, "status": "NOT_FOUND", "message": "no" });
        t.tt.push(Reply::error(404, &json!({ "error": gone })));
        if want == SONNET {
            remove_key(&mut c, GEMINI).await;
            crate::a3::new_chat(&mut c, &w.repo).await;
            set_key(&mut c, GEMINI, &t.key).await;
        }
        let folder = w.repo.display().to_string();
        let started = c
            .call("onboarding.start", json!({ "folder": folder }))
            .await;
        let chat = started["result"]["chatId"].as_str().expect("a chat");
        assert_eq!(t.meta(chat)["model"], want);
        until("the reading's request", || {
            t.bodies().len() + t.tt.requests().len() == 1
        })
        .await;
        if want == SONNET {
            assert_eq!(t.last_body()["model"], SONNET);
        } else {
            assert!(t.tt.requests()[0].path.contains(HELIUM));
        }
        until("the end", || {
            let records = t.messages(chat);
            let mut states = records.iter().filter(|r| r["type"] == "taskState");
            states.any(|r| r["state"] != "running")
        })
        .await;
    }
}
