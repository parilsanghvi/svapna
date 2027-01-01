//! `chat.find` in chats that used MCP tools (CB10, T-B2-83 to 88, 91 and 92), on the examples that the window's tests read too; a call that a restart really cut off is in `mcp5/b_crash.rs`.

use std::io::Write as _;

use serde_json::{Value, json};

use crate::a_find::counts;
use crate::x::*;

/// An example in a chat of its own: the chat, the seq of its result, and the example.
type Row = (String, u64, Value);

fn examples_of(group: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(include_str!(
        "../../../../app/src/tests/fixtures/b2-mcp-uses.json"
    ))
    .expect("the examples");
    all[group].as_array().expect("a group").clone()
}

/// Writes a use as svapna stores it: the note that it began, how it ended, and its result in the chat, whose seq it gives.
fn used(chat: &mut Writer<'_>, call: &str, example: &Value) -> u64 {
    let how = example["how"].as_str();
    let is_look = matches!(how, Some("lookup" | "search" | "read"));
    let is_ok = is_look || matches!(how, None | Some("done"));
    let (name, outcome) = (
        if is_look { "find_tool" } else { "call_tool" },
        if is_ok { "ok" } else { "error" },
    );
    let input = &example["input"];
    let line = json!({
        "how": how, "server": "Tracker", "tool": "create_comment",
        "sent": !is_look, "byRule": false, "isEmpty": example["isEmpty"] == true,
    });
    if !is_look {
        let mut began = json!({
            "type": "started", "callId": call, "taskId": "t1", "outside": true,
            "serverId": "server-id", "server": "Tracker", "tool": "create_comment",
        });
        if !input.is_null() {
            began["input"] = input.clone();
        }
        chat.log(&began);
    }
    if example["isCutOff"] != true {
        let mut facts = line.clone();
        facts["serverId"] = json!("server-id");
        for field in ["fault", "serverText"] {
            if !example[field].is_null() {
                facts[field] = example[field].clone();
            }
        }
        let mut args = json!({ "server": "Tracker", "tool": "create_comment" });
        if !input.is_null() {
            args["input"] = input.clone();
        }
        let has_answer = example["answer"].is_string();
        let full = &example[if has_answer { "answer" } else { "given" }];
        let mut ended = json!({
            "type": "toolCall", "taskId": "t1", "callId": call, "name": name,
            "args": args, "outcome": outcome, "fullResult": full,
        });
        if how.is_some() {
            ended["outside"] = facts;
        }
        chat.log(&ended);
    }
    let given = example["given"].as_str().expect("what the agent got");
    let mut result = json!({
        "type": "toolResult", "callId": call, "name": name, "outcome": outcome,
        "display": "outsideword", "modelCopy": ok(given),
    });
    if how.is_some() {
        result["outside"] = line;
    }
    chat.record(&result)
}

fn rows_of(seed: &Seed, group: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for example in examples_of(group) {
        let mut chat = seed.chat("a use", 1);
        let seq = used(&mut chat, "use_0", &example);
        rows.push((chat.done(), seq, example));
    }
    rows
}

/// Every find of the examples whose number isn't the one that the window shows.
async fn wrong_counts(w: &mut Win, rows: &[Row]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (chat, seq, example) in rows {
        for find in example["finds"].as_array().expect("finds") {
            let query = find[0].as_str().expect("a query");
            let wanted = match find[1].as_u64().expect("a number") {
                0 => Vec::new(),
                n => vec![(*seq, n)],
            };
            let found = counts(w, chat, query).await;
            if found != wanted {
                let name = &example["name"];
                wrong.push(format!("{name}, {query}: {found:?}, not {wanted:?}"));
            }
        }
    }
    wrong
}

/// The texts that the window's tests draw are those that `chat.toolResult` gives.
async fn same_as_opened(w: &mut Win, rows: &[Row]) {
    for (chat, seq, example) in rows {
        let params = json!({ "chatId": chat, "seq": seq, "withKept": true });
        let opened = w.good("chat.toolResult", params).await;
        let name = &example["name"];
        assert_eq!(opened["modelCopy"]["output"], example["given"], "{name}");
        if example["how"].is_null() {
            assert!(opened["outside"].is_null(), "{name}: {opened}");
            continue;
        }
        let outside = &opened["outside"];
        for field in ["input", "fault", "serverText"] {
            assert_eq!(outside[field], example[field], "{name}: {field}");
        }
        if example["how"] == "done" {
            assert_eq!(outside["kept"], example["answer"], "{name}");
        } else {
            assert!(outside["kept"].is_null(), "{name}: {opened}");
        }
    }
}

/// A chat of 1,001 results, ordinary ones and uses in turns, and their seqs; all hold "all", and all but the oldest "most".
fn mixed(seed: &Seed, oldest_is_use: bool) -> (String, Vec<u64>) {
    let mut chat = seed.chat("mixed", 2);
    let mut seqs = Vec::new();
    for n in 0..1_001 {
        let words = if n == 0 { "all" } else { "all most" };
        let call = format!("use_{n}");
        let seq = if (n % 2 == 0) == oldest_is_use {
            let example =
                json!({ "how": "done", "input": { "text": words }, "answer": "x", "given": "x" });
            used(&mut chat, &call, &example)
        } else {
            chat.result(&call, "list", "ok", &ok(words))
        };
        seqs.push(seq);
    }
    (chat.done(), seqs)
}

/// T-B2-88 (`CB10a`, FC7): the newest 1,000 in the order of the chat, whichever kind the oldest is.
async fn t88_limit(w: &mut Win, chats: &[(String, Vec<u64>)]) {
    for (chat, seqs) in chats {
        for (query, is_cut) in [("all", true), ("most", false)] {
            let params = json!({ "chatId": chat, "query": query });
            let found = w.good("chat.find", params).await;
            let hits = found["hits"].as_array().expect("hits");
            let told: Vec<u64> = hits.iter().filter_map(|h| h["seq"].as_u64()).collect();
            assert_eq!(told, seqs[1..], "{query}");
            assert!(hits.iter().all(|h| h["count"] == 1), "{query}");
            assert_eq!(found["cut"], is_cut, "{query}");
        }
    }
}

/// The chats of T-B2-91.
struct Logs {
    chat: String,
    seqs: [u64; 2],
    namesake: String,
    namesake_seq: u64,
}

fn logs(seed: &Seed) -> Logs {
    let with = |text: &str| json!({ "how": "failed", "input": { "text": text }, "given": "x" });
    let mut chat = seed.chat("logs", 3);
    let ordinary = chat.output("okapi");
    let used_one = used(&mut chat, "use_0", &with("okapi"));
    chat.log(&json!({
        "type": "toolCall", "callId": "nobody", "name": "call_tool", "outcome": "error",
        "args": { "input": { "text": "stranger okapi" } }, "outside": { "how": "failed" },
    }));
    let mut namesake = seed.chat("namesake", 4);
    let namesake_seq = used(&mut namesake, "use_0", &with("stranger"));
    Logs {
        chat: chat.done(),
        seqs: [ordinary, used_one],
        namesake: namesake.done(),
        namesake_seq,
    }
}

/// T-B2-91 (`CB10a`, `CB10b`): only this chat's own results count; a torn, a damaged and a missing log.
async fn t91_logs(on: &On, w: &mut Win, logs: &Logs) {
    let both = [(logs.seqs[0], 1), (logs.seqs[1], 1)];
    assert_eq!(counts(w, &logs.chat, "okapi").await, both);
    assert_eq!(
        counts(w, &logs.chat, "stranger").await,
        [] as [(u64, u64); 0]
    );
    let found = counts(w, &logs.namesake, "stranger").await;
    assert_eq!(found, [(logs.namesake_seq, 1)]);

    let file = on.dir(&logs.chat).join("log.jsonl");
    let text = std::fs::read_to_string(&file).expect("the log");
    let good = text.lines().next().expect("a record").to_owned();
    let add = |more: &str| {
        let open = std::fs::OpenOptions::new().append(true).open(&file);
        let mut open = open.expect("the log");
        open.write_all(more.as_bytes()).expect("more of the log");
    };
    add("{\"v\":1,\"type\":\"toolCall\",\"callId\":\"use_0\"");
    assert_eq!(counts(w, &logs.chat, "okapi").await, both, "a torn line");

    add(&format!("\n{good}\n"));
    let params = json!({ "chatId": logs.chat, "query": "okapi" });
    let r = w.call("chat.find", params).await;
    assert!(r["error"].is_object(), "damaged in the middle: {r}");
    assert!(on.d.daemon.is_running());

    std::fs::remove_file(&file).expect("no log");
    let found = counts(w, &logs.chat, "okapi").await;
    assert_eq!(found, [(logs.seqs[0], 1)], "without a log");
}

/// T-B2-83 to 88, 91 and 92: what counts in a use, the limit over both kinds, and only reading.
#[tokio::test(flavor = "multi_thread")]
async fn t83_to_t92_find_in_uses() {
    let seed = Seed::new("uses");
    let rows = rows_of(&seed, "uses");
    let chats = [mixed(&seed, false), mixed(&seed, true)];
    let logs = logs(&seed);
    let on = seed.start("uses");
    let mut w = Win::new(&on.d).await;
    let before = on.chats();
    same_as_opened(&mut w, &rows).await;
    let wrong = wrong_counts(&mut w, &rows).await;
    assert!(wrong.is_empty(), "{wrong:#?}");
    t88_limit(&mut w, &chats).await;
    assert!(on.chats() == before, "a reading changed a file");
    t91_logs(&on, &mut w, &logs).await;
}

/// T-B2-83 f (FC2, CB10): the text is the one that the window shows, where it spells it otherwise than the log.
#[tokio::test(flavor = "multi_thread")]
async fn t83_spelled_as_the_window_does() {
    let seed = Seed::new("spelled");
    let rows = rows_of(&seed, "spelled");
    let on = seed.start("spelled");
    let mut w = Win::new(&on.d).await;
    same_as_opened(&mut w, &rows).await;
    let wrong = wrong_counts(&mut w, &rows).await;
    assert!(wrong.is_empty(), "{wrong:#?}");
}
