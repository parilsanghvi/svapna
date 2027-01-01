//! `chat.find` on one daemon: D-FIND of the test cases.

use serde_json::{Value, json};
use svapna_store::ChatId;

use crate::support::{code, reason};
use crate::x::*;

/// The chats of D-FIND.
struct Chats {
    pairs: String,
    random: String,
    chars: String,
    words: String,
    flags: Vec<u64>,
    small: String,
    small_seqs: Vec<u64>,
    damaged: String,
    going: String,
    gone: String,
}

const MARGIN: usize = 64 * 1024;

fn seeded(seed: &Seed, examples: &Value) -> Chats {
    let mut pairs = seed.chat("pairs", 1);
    for pair in examples["pairs"].as_array().expect("pairs") {
        pairs.output(pair["text"].as_str().expect("text"));
    }
    let mut random = seed.chat("random", 2);
    for text in examples["texts"].as_array().expect("texts") {
        random.output(text.as_str().expect("text"));
    }
    let mut chars = seed.chat("characters", 3);
    chars.output(&edges(examples).0);

    let mut words = seed.chat("words", 4);
    words.says(&["flag, needle and onlysaid"]);
    let mut flags: Vec<u64> = (0..5)
        .map(|n| words.output(&format!("a FLAG and a flag{n}")))
        .collect();
    words.answers("flag, needle and onlysaid");
    let mut long = "edge".to_owned();
    long.push_str(&"x".repeat(MARGIN - 6));
    long.push_str("edge");
    long.push_str(&"y ".repeat(500_000));
    long.push_str("\nedge");
    flags.push(words.output(&long));
    flags.push(words.tool(
        "run_shell",
        &json!({ "command": "echo commandword" }),
        "error",
        &json!({ "type": "error", "message": "needle in a failure" }),
    ));
    flags.push(words.output(&format!("{}[truncated]", "many ".repeat(1_200))));
    flags.push(words.tool(
        "read_file",
        &json!({}),
        "ok",
        &json!({ "type": "other", "why": "oddshape" }),
    ));

    let mut small = seed.chat("small", 5);
    let mut small_seqs = vec![small.result("call_0", "list", "ok", &ok("all"))];
    for n in 1..=1_000 {
        small_seqs.push(small.result(&format!("call_{n}"), "list", "ok", &ok("all most")));
    }
    let mut damaged = seed.chat("damaged", 6);
    damaged.says(&["one"]);
    damaged.output("flag");
    let mut going = seed.chat("going", 7);
    going.says(&["one"]);
    for _ in 0..5 {
        going.output("flag");
    }
    let mut gone = seed.chat("gone", 8);
    gone.output("flag");
    let chats = Chats {
        pairs: pairs.done(),
        random: random.done(),
        chars: chars.done(),
        words: words.done(),
        flags,
        small: small.done(),
        small_seqs,
        damaged: damaged.done(),
        going: going.done(),
        gone: gone.done(),
    };
    seed.damage(&chats.damaged);
    chats
}

/// The characters at both ends of every hidden range and their neighbours, and how many of them are hidden.
fn edges(examples: &Value) -> (String, usize) {
    let ranges: Vec<(u32, u32)> =
        serde_json::from_value(examples["escaped"].clone()).expect("the ranges");
    let is_hidden = |c: u32| ranges.iter().any(|&(from, to)| (from..=to).contains(&c));
    let mut all: Vec<u32> = ranges
        .iter()
        .flat_map(|&(from, to)| [from.saturating_sub(1), from, to, to + 1])
        .collect();
    all.sort_unstable();
    all.dedup();
    all.retain(|&c| char::from_u32(c).is_some());
    let hidden = all.iter().filter(|&&c| is_hidden(c)).count();
    (all.into_iter().filter_map(char::from_u32).collect(), hidden)
}

pub async fn counts(w: &mut Win, chat: &str, query: &str) -> Vec<(u64, u64)> {
    let found = w
        .good("chat.find", json!({ "chatId": chat, "query": query }))
        .await;
    assert_eq!(found["cut"], false, "{query}");
    let hits = found["hits"].as_array().expect("hits");
    let number = |hit: &Value, name: &str| hit[name].as_u64().expect("a number");
    hits.iter()
        .map(|hit| (number(hit, "seq"), number(hit, "count")))
        .collect()
}

/// The seq of every tool result of a chat, in order.
fn results_of(on: &On, chat: &str) -> Vec<u64> {
    on.d.messages(chat)
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .map(|r| r["seq"].as_u64().expect("seq"))
        .collect()
}

/// T-B2-37 (FC2, SE2, PA4), the daemon's half: the window's tests read the same examples.
async fn t37_examples(on: &On, w: &mut Win, chats: &Chats, examples: &Value) {
    let seqs = results_of(on, &chats.pairs);
    for (pair, seq) in examples["pairs"]
        .as_array()
        .expect("pairs")
        .iter()
        .zip(seqs)
    {
        let wanted = pair["at"].as_array().expect("places").len() as u64;
        let found = counts(w, &chats.pairs, pair["query"].as_str().expect("query")).await;
        let count = found.iter().find(|(at, _)| *at == seq).map_or(0, |f| f.1);
        assert_eq!(count, wanted, "{pair}");
    }
    let seqs = results_of(on, &chats.random);
    for asked in examples["queries"].as_array().expect("queries") {
        let query = asked["query"].as_str().expect("query");
        let wanted: Vec<(u64, u64)> = seqs
            .iter()
            .enumerate()
            .filter_map(|(i, seq)| Some((*seq, asked["counts"][i.to_string()].as_u64()?)))
            .collect();
        assert_eq!(counts(w, &chats.random, query).await, wanted, "{query}");
    }
    let (_, hidden) = edges(examples);
    let found = counts(w, &chats.chars, "<u+").await;
    assert_eq!(
        found[0].1, hidden as u64,
        "the two lists of hidden characters"
    );
}

/// T-B2-42 (FC7, FC2): each tool result once, in order, with the count on the text that the window shows.
async fn t42_numbers(w: &mut Win, chats: &Chats) {
    let at = &chats.flags;
    let flags: Vec<(u64, u64)> = at[..5].iter().map(|seq| (*seq, 2)).collect();
    let rows = [
        ("flag", flags),
        ("edge", vec![(at[5], 3)]),
        ("needle", vec![(at[6], 1)]),
        ("truncated", vec![(at[7], 1)]),
        ("oddshape", vec![(at[8], 1)]),
        ("onlysaid", vec![]),
        ("outsideword", vec![]),
        ("commandword", vec![]),
        ("call_", vec![]),
        ("nowhere", vec![]),
    ];
    for (query, wanted) in rows {
        assert_eq!(counts(w, &chats.words, query).await, wanted, "{query}");
    }
}

/// T-B2-43 (FC7, FC1a, Q5): the 1,000 newest results, each with its whole count.
async fn t43_limit(w: &mut Win, chats: &Chats) {
    assert_eq!(
        counts(w, &chats.words, "many").await,
        [(chats.flags[7], 1_200)]
    );
    for (query, is_cut) in [("all", true), ("most", false)] {
        let found = w
            .good(
                "chat.find",
                json!({ "chatId": chats.small, "query": query }),
            )
            .await;
        let hits = found["hits"].as_array().expect("hits");
        let seqs: Vec<u64> = hits.iter().filter_map(|h| h["seq"].as_u64()).collect();
        assert_eq!(seqs, chats.small_seqs[1..], "{query}");
        assert_eq!(found["cut"], is_cut, "{query}");
    }
}

/// T-B2-44 (FC7): bad questions.
async fn t44_bad(on: &On, w: &mut Win, chats: &Chats) {
    let chat = &chats.words;
    on.being_deleted(&chats.gone);
    let long = "ZqMark".repeat(34);
    assert!(long.chars().count() > 200);
    let invalid = json!({ "chatId": chat, "query": "" });
    for params in [invalid, json!({ "chatId": chat, "query": long })] {
        let r = w.call("chat.find", params).await;
        assert_eq!(reason(&r), Some("invalidQuery"), "{r}");
        assert!(!r.to_string().contains("ZqMark"), "{r}");
    }
    for query in ["a", &"\u{1F600}".repeat(200), "   "] {
        let _ = counts(w, chat, query).await;
    }
    for params in [
        json!({ "chatId": chat }),
        json!({ "chatId": chat, "query": 5 }),
        json!({ "chatId": chat, "query": null }),
        json!({ "query": "a" }),
        json!({ "chatId": "ZqMark", "query": "a" }),
        json!(["ZqMark"]),
    ] {
        let r = w.call("chat.find", params).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{r}");
        assert!(!r.to_string().contains("ZqMark"), "{r}");
    }
    for chat in [NO_CHAT, &chats.gone] {
        let r = w
            .call("chat.find", json!({ "chatId": chat, "query": "flag" }))
            .await;
        assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    }
    let usual = w.call("chat.get", json!({ "chatId": chats.damaged })).await;
    let r = w
        .call(
            "chat.find",
            json!({ "chatId": chats.damaged, "query": "flag" }),
        )
        .await;
    assert!(r["error"].is_object(), "{r}");
    assert_eq!(r["error"], usual["error"]);
    assert!(on.d.daemon.is_running());
}

/// T-B2-45 (FC7): replaced, left, and only reading.
async fn t45_replaced(on: &On, w: &mut Win, chats: &Chats) {
    let chat = &chats.going;
    let ask = |chat: &str| json!({ "chatId": chat, "query": "flag" });
    let held_at = format!("record {chat} 3");
    let before = on.chats();
    let mut other = Win::new(&on.d).await;
    for next in [chat, &chats.words] {
        on.seam.hold(&held_at);
        let first = w.ask("chat.find", ask(chat)).await;
        on.seam.held().await;
        assert_eq!(counts(&mut other, chat, "flag").await.len(), 5);
        let _ = w.good("chat.list", json!({})).await;
        let _ = w
            .good("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
            .await;
        assert_eq!(counts(w, next, "flag").await.len(), 5, "the later one");
        assert!(!w.has(first));
        on.seam.go();
        let r = w.answer(first).await;
        assert_eq!(reason(&r), Some("superseded"), "{r}");
    }

    on.seam.hold(&held_at);
    let first = other.ask("chat.find", ask(chat)).await;
    on.seam.held().await;
    let _ = counts(w, chat, "flag").await;
    on.seam.go();
    let r = other.answer(first).await;
    assert_eq!(r["result"]["hits"].as_array().map(Vec::len), Some(5), "{r}");

    on.seam.hold(&held_at);
    let _ = other.ask("chat.find", ask(chat)).await;
    on.seam.held().await;
    other.c.close();
    pause(500).await;
    let read = on.seam.count("record ");
    on.seam.go();
    pause(500).await;
    assert!(
        on.seam.count("record ") <= read + 1,
        "it read on for nobody"
    );
    assert!(on.chats() == before, "a reading changed a file");

    on.seam.hold(&held_at);
    let first = w.ask("chat.find", ask(chat)).await;
    on.seam.held().await;
    let id = ChatId::parse(chat).expect("the id");
    let added = json!({ "type": "toolResult", "callId": "late", "name": "list", "outcome": "ok", "display": "d", "modelCopy": ok("flag") });
    let store = on.d.daemon.store();
    let added = store.append_message(&id, added.as_object().expect("a record"));
    added.expect("a record while the chat is read");
    on.seam.go();
    let r = w.answer(first).await;
    let hits = r["result"]["hits"].as_array().map(Vec::len);
    assert!(matches!(hits, Some(5 | 6)), "{r}");

    on.seam.hold(&held_at);
    let first = w.ask("chat.find", ask(chat)).await;
    on.seam.held().await;
    let _ = w.good("chat.delete", json!({ "chatId": chat })).await;
    assert!(!w.has(first), "the delete waited for the reading");
    on.seam.go();
    let _ = w.answer(first).await;
    let _ = w
        .good("chat.delete", json!({ "chatId": chats.words }))
        .await;
    let left = |chat: &str| -> Vec<String> {
        let names = std::fs::read_dir(on.dir(chat)).into_iter().flatten();
        let mut names: Vec<String> = names
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(left(chat), left(&chats.words), "as any deleted chat");
}

/// D-FIND: T-B2-37, 42, 43, 44 and 45.
#[tokio::test(flavor = "multi_thread")]
async fn t37_t42_to_t45_find_in_a_chat() {
    let examples = examples();
    let seed = Seed::new("find");
    let chats = seeded(&seed, &examples);
    let on = seed.start("find");
    let mut w = Win::new(&on.d).await;
    t37_examples(&on, &mut w, &chats, &examples).await;
    t42_numbers(&mut w, &chats).await;
    t43_limit(&mut w, &chats).await;
    t44_bad(&on, &mut w, &chats).await;
    t45_replaced(&on, &mut w, &chats).await;
}
