//! `chat.search` and `chat.stopSearch` on one daemon: D-SEARCH of the test cases.

use std::io::Write as _;

use serde_json::{Value, json};
use svapna_protocol::ChatKind;
use svapna_store::ChatId;

use crate::support::{code, reason, say};
use crate::x::*;

/// The chats of SEARCHHOME that a row names.
struct Chats {
    title: String,
    user: String,
    answer: String,
    finish: String,
    tools: String,
    pasted: String,
    both: String,
    apart: String,
    deleted: String,
    /// The chats with "common", oldest first.
    common: Vec<String>,
    three: String,
    four: String,
    edges: String,
    long_word: String,
    far: String,
    garbled: String,
    locked: String,
    torn: String,
    newer: String,
    /// Each example's chat with its words and places.
    examples: Vec<(String, String, Vec<u64>)>,
    /// The three newest chats, newest first, and an old one, all with "heron".
    herons: [String; 4],
}

const EXAMPLES: [&str; 7] = [
    "accents",
    "composed isn't decomposed",
    "Cyrillic",
    "final sigma isn't sigma",
    "sharp s",
    "dotted capital I",
    "Kelvin sign",
];

fn one(seed: &Seed, minute: u32, said: &str) -> String {
    let mut chat = seed.chat("plain", minute);
    chat.says(&[said]);
    chat.done()
}

fn long_word() -> String {
    "longword".repeat(25)
}

fn seeded(seed: &Seed) -> Chats {
    let common = (1..=56)
        .map(|n| one(seed, n, if n <= 6 { "common" } else { "Common and fifty" }))
        .collect();
    let old_heron = one(seed, 60, "a heron");
    let mut title = seed.chat("Zebrafish plans", 100);
    title.says(&["greetings"]);
    let user = one(seed, 101, "the walrus sings");
    let mut answer = seed.chat("plain", 102);
    answer.answers("a **narwhal** dives");
    let mut finish = seed.chat("plain", 103);
    finish.tool(
        "finish_task",
        &json!({ "summary": "caught the ocelot" }),
        "ok",
        &ok("fine"),
    );
    let mut tools = seed.chat("plain", 104);
    tools.tool(
        "run_shell",
        &json!({ "command": "echo okapi", "summary": "okapi" }),
        "ok",
        &ok("okapi"),
    );
    tools.record(&json!({ "type": "harnessNote", "taskId": "t1", "text": "okapi" }));
    let mut pasted = seed.chat("plain", 105);
    pasted.says(&["look at ", "a quokka", ", please"]);
    let mut both = seed.chat("plain", 106);
    both.says(&["ALPHA beta gamma alphabet"]);
    let mut apart = seed.chat("Sea lemur", 107);
    apart.says(&["one lemur"]);
    apart.says(&["two tapir"]);
    let mut hidden = seed.of_kind("ibex", 108, ChatKind::Onboarding);
    hidden.says(&["an ibex"]);
    hidden.done();
    let deleted = one(seed, 109, "an ibex");
    let mut three = seed.chat("plain", 110);
    let mut four = seed.chat("plain", 111);
    for n in 0..4 {
        four.says(&[&format!("quad {n}")]);
        if n < 3 {
            three.answers(&format!("triple {n}"));
        }
    }
    let faces = "\u{1F600}".repeat(1_250);
    let mut edges = seed.chat("plain", 112);
    edges.says(&[&format!("startword {faces}{faces}{faces}")]);
    edges.answers(&format!("{faces}{faces} middleword\n{faces}"));
    edges.says(&[&format!("{faces}{faces}{faces} endword")]);
    let mut long = seed.chat("plain", 113);
    long.says(&[&format!(
        "{} {} {}",
        "a".repeat(300),
        long_word(),
        "b".repeat(300)
    )]);
    let far = one(
        seed,
        114,
        &format!("firstfar {} secondfar", "x ".repeat(500)),
    );
    let mut garbled = seed.chat("plain", 120);
    garbled.says(&["a sturgeon"]);
    garbled.answers("more");
    let garbled = garbled.done();
    seed.damage(&garbled);
    seed.chat("plain", 121).done();
    let mut newer = seed.chat("plain", 122);
    newer.record(&json!({ "type": "notKnownYet", "text": "a sturgeon", "spans": 5 }));
    newer.says(&["a sturgeon"]);
    let listed = examples();
    let listed = listed["pairs"].as_array().expect("pairs");
    let examples = EXAMPLES
        .iter()
        .zip(200..)
        .map(|(name, minute)| {
            let pair = listed.iter().find(|p| p["name"] == *name);
            let pair = pair.unwrap_or_else(|| panic!("no example {name}"));
            let text = |field: &str| pair[field].as_str().expect("text").to_owned();
            let at = serde_json::from_value(pair["at"].clone()).expect("places");
            (one(seed, minute, &text("text")), text("query"), at)
        })
        .collect();
    let new_heron = |minute: u32| one(seed, minute, "a heron");
    Chats {
        title: title.done(),
        user,
        answer: answer.done(),
        finish: finish.done(),
        tools: tools.done(),
        pasted: pasted.done(),
        both: both.done(),
        apart: apart.done(),
        deleted,
        common,
        three: three.done(),
        four: four.done(),
        edges: edges.done(),
        long_word: long.done(),
        far,
        garbled,
        locked: one(seed, 123, "a sturgeon"),
        torn: one(seed, 124, "a sturgeon"),
        newer: newer.done(),
        examples,
        herons: [new_heron(303), new_heron(302), new_heron(301), old_heron],
    }
}

async fn search(w: &mut Win, query: &str) -> Value {
    w.good("chat.search", json!({ "query": query })).await
}

fn ids(found: &Value) -> Vec<&str> {
    let chats = found["chats"].as_array().expect("chats");
    chats.iter().filter_map(|c| c["chatId"].as_str()).collect()
}

fn hits<'a>(found: &'a Value, chat: &str) -> &'a [Value] {
    let chats = found["chats"].as_array().expect("chats");
    let chat = chats.iter().find(|c| c["chatId"] == chat);
    chat.and_then(|c| c["hits"].as_array())
        .map_or(&[], Vec::as_slice)
}

/// The words of a line's ranges.
fn parts(hit: &Value) -> Vec<String> {
    let line = hit["line"].as_str().expect("line");
    let ranges = hit["ranges"].as_array().expect("ranges");
    ranges.iter().map(|range| part(line, range)).collect()
}

/// T-B2-56 (SE2, SE5): what is searched.
async fn t56_what(w: &mut Win, c: &Chats) {
    let none: Vec<&str> = Vec::new();
    let rows: [(&str, Vec<&str>); 16] = [
        ("zebrafish", vec![c.title.as_str()]),
        ("walrus", vec![&c.user]),
        ("narwhal", vec![&c.answer]),
        ("ocelot", vec![&c.finish]),
        ("okapi", none.clone()),
        ("quokka", vec![&c.pasted]),
        ("look please", vec![&c.pasted]),
        ("GAMMA Alpha", vec![&c.both]),
        ("alpha alpha", vec![&c.both]),
        ("alpha alphabet", vec![&c.both]),
        ("lemur tapir", none.clone()),
        ("sea tapir", none.clone()),
        ("ibex", none.clone()),
        ("messageStarted", none.clone()),
        ("storedAt", none.clone()),
        (c.user.as_str(), none),
    ];
    for (query, wanted) in rows {
        let found = search(w, query).await;
        assert_eq!(ids(&found), wanted, "{query}: {found}");
        assert_eq!(found["unread"], 1, "only the garbled chat: {query}");
        assert_eq!(found["stopped"], false);
    }
    let found = search(w, "zebrafish").await;
    assert_eq!(found["chats"][0]["hits"], json!([]), "a title has no line");
    let by = |found: &Value| found["chats"][0]["hits"][0]["byUser"].clone();
    assert_eq!(by(&search(w, "walrus").await), true);
    assert_eq!(by(&search(w, "narwhal").await), false);
    assert_eq!(by(&search(w, "ocelot").await), false);

    for (chat, query, at) in &c.examples {
        let found = search(w, query).await;
        let hit = hits(&found, chat).first();
        let ranges = hit.map(|hit| hit["ranges"].as_array().expect("ranges").as_slice());
        let starts: Vec<u64> = ranges
            .unwrap_or_default()
            .iter()
            .filter_map(|range| range["start"].as_u64())
            .collect();
        assert_eq!(&starts, at, "{query}: {found}");
    }
}

/// T-B2-57 (SE4): the answer's form.
async fn t57_form(on: &On, w: &mut Win, c: &Chats) {
    let newest: Vec<&str> = c.common.iter().rev().take(50).map(String::as_str).collect();
    for (query, is_cut) in [("common", true), ("fifty", false)] {
        let found = search(w, query).await;
        assert_eq!(ids(&found), newest, "{query}");
        assert_eq!(found["cut"], is_cut, "{query}");
    }
    for (query, chat, more) in [("triple", &c.three, false), ("quad", &c.four, true)] {
        let found = search(w, query).await;
        assert_eq!(hits(&found, chat).len(), 3, "{query}");
        assert_eq!(found["chats"][0]["more"], more, "{query}");
    }
    let records = on.d.messages(&c.edges);
    for word in ["startword", "middleword", "endword"] {
        let found = search(w, word).await;
        let [hit] = hits(&found, &c.edges) else {
            panic!("{word}: {found}");
        };
        let line = hit["line"].as_str().expect("line");
        assert_eq!(line.chars().count(), 200, "{word}");
        assert!(!line.contains('\n'), "{word}");
        assert_eq!(parts(hit), [word]);
        let of = records.iter().find(|r| r["seq"] == hit["seq"]);
        let record = of.expect("the message's own record").to_string();
        assert!(record.contains(word), "{word}");
    }
    let word = long_word();
    let found = search(w, &word).await;
    let [hit] = hits(&found, &c.long_word) else {
        panic!("{found}");
    };
    assert_eq!(
        (hit["line"].as_str(), parts(hit)),
        (Some(word.as_str()), vec![word.clone()])
    );
    let found = search(w, "secondfar firstfar").await;
    let [hit] = hits(&found, &c.far) else {
        panic!("{found}");
    };
    assert_eq!(parts(hit), ["firstfar"]);
}

/// T-B2-58 (SE5): damaged chats; nothing is changed or repaired.
async fn t58_damaged(on: &On, w: &mut Win, c: &Chats) {
    let mut torn = std::fs::OpenOptions::new()
        .append(true)
        .open(on.dir(&c.torn).join("messages.jsonl"))
        .expect("open");
    write!(torn, "{{\"v\":1,\"seq\":2,\"type\":\"userMe").expect("half a record");
    drop(torn);
    let before = on.chats();
    let shut = held_shut(&on.dir(&c.locked).join("messages.jsonl"));
    let found = search(w, "sturgeon").await;
    drop(shut);
    assert_eq!(ids(&found), [c.torn.as_str(), &c.newer], "{found}");
    assert_eq!(found["unread"], 2, "{found}");
    let found = search(w, "sturgeon").await;
    assert_eq!(ids(&found), [c.torn.as_str(), &c.locked, &c.newer]);
    assert!(!ids(&found).contains(&c.garbled.as_str()));
    assert!(on.chats() == before, "a search changed a file");
}

/// T-B2-59 (SE4): bad questions, and `chat.stopSearch` with nothing to stop.
async fn t59_bad(w: &mut Win) {
    let eleven = "a b c d e f g h i j k";
    for query in ["", " \t\n ", &"x".repeat(201), eleven] {
        let r = w.call("chat.search", json!({ "query": query })).await;
        assert_eq!(reason(&r), Some("invalidQuery"), "{query:?}: {r}");
    }
    for query in ["a\tb\nc  d e f g h i j", &"\u{1F600}".repeat(200), "x"] {
        let _ = search(w, query).await;
    }
    for params in [json!({}), json!({ "query": 5 }), json!({ "query": null })] {
        let r = w.call("chat.search", params).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{r}");
    }
    for params in [json!({}), json!({}), json!({ "extra": 1 })] {
        assert_eq!(w.good("chat.stopSearch", params).await, json!({}));
    }
}

/// T-B2-60 (SE3, SE4): replaced, stopped and left, each held after the third chat.
async fn t60_ended(on: &On, w: &mut Win, c: &Chats) {
    let [first, second, third, old] = &c.herons;
    let held_at = format!("searched {third}");
    let heron = json!({ "query": "heron" });
    let mut other = Win::new(&on.d).await;

    on.seam.hold(&held_at);
    let asked = w.ask("chat.search", heron.clone()).await;
    on.seam.held().await;
    assert_eq!(ids(&search(w, "walrus").await), [&c.user]);
    on.seam.go();
    let r = w.answer(asked).await;
    assert_eq!(reason(&r), Some("superseded"), "{r}");

    on.seam.hold(&held_at);
    let asked = w.ask("chat.search", heron.clone()).await;
    on.seam.held().await;
    let find = json!({ "chatId": c.tools, "query": "okapi" });
    let found = w.good("chat.find", find).await;
    assert_eq!(found["hits"].as_array().map(Vec::len), Some(1));
    assert_eq!(w.good("chat.stopSearch", json!({})).await, json!({}));
    on.seam.go();
    let r = w.answer(asked).await;
    assert_eq!(ids(&r["result"]), [first, second, third], "{r}");
    assert_eq!(
        (&r["result"]["stopped"], &r["result"]["cut"]),
        (&json!(true), &json!(false))
    );

    on.seam.hold(&held_at);
    let asked = w.ask("chat.search", heron.clone()).await;
    on.seam.held().await;
    let _ = other.good("chat.stopSearch", json!({})).await;
    assert_eq!(ids(&search(&mut other, "walrus").await), [&c.user]);
    on.seam.go();
    let r = w.answer(asked).await;
    assert_eq!(ids(&r["result"]), [first, second, third, old], "{r}");
    assert_eq!(r["result"]["stopped"], false, "{r}");

    on.seam.hold(&held_at);
    let _ = other.ask("chat.search", heron.clone()).await;
    on.seam.held().await;
    other.c.close();
    pause(500).await;
    let read = on.seam.count("searched ");
    on.seam.go();
    pause(500).await;
    assert_eq!(on.seam.count("searched "), read, "it read on for nobody");

    on.seam.hold(&held_at);
    let asked = w.ask("chat.search", heron).await;
    on.seam.held().await;
    for chat in [third, old] {
        let _ = w.good("chat.delete", json!({ "chatId": chat })).await;
    }
    assert!(!w.has(asked), "the deletes waited for the search");
    on.seam.go();
    let r = w.answer(asked).await;
    assert_eq!(ids(&r["result"]), [first, second, third], "{r}");
    assert_eq!(r["result"]["unread"], 1, "a deleted chat isn't unread: {r}");
}

/// T-B2-61 (SE4, FC7): a task runs to its end while a search is held, and nothing is kept for the next one.
async fn t61_beside_a_task(on: &On, w: &mut Win, c: &Chats) {
    let folder = crate::support::Root::new("b2-search-task");
    let chat = on.d.create(&mut w.c, &folder.path).await;
    let mut w2 = Win::new(&on.d).await;
    let ours = |all: Vec<(std::path::PathBuf, Vec<u8>)>| -> Vec<_> {
        let mine = on.dir(&chat);
        all.into_iter()
            .filter(|(p, _)| !p.starts_with(&mine))
            .collect()
    };
    let before = ours(on.chats());
    on.d.tt.push(say("Done."));
    on.seam.hold(&format!("searched {}", c.herons[0]));
    let asked = w2.ask("chat.search", json!({ "query": "capybara" })).await;
    on.seam.held().await;
    let _ = on.d.run(&mut w.c, &chat, "go").await;
    assert!(!w2.has(asked));
    let known = ChatId::parse(&c.user).expect("the id");
    on.seam.go();
    let r = w2.answer(asked).await;
    assert_eq!(ids(&r["result"]), Vec::<&str>::new(), "{r}");
    assert!(ours(on.chats()) == before, "a search changed a file");
    let said =
        json!({ "type": "partEnd", "messageId": "late", "partIndex": 0, "text": "a capybara" });
    let store = on.d.daemon.store();
    let added = store.append_message(&known, said.as_object().expect("a record"));
    added.expect("a record");
    assert_eq!(ids(&search(&mut w2, "capybara").await), [&c.user]);
}

/// D-SEARCH: T-B2-56 to 61.
#[tokio::test(flavor = "multi_thread")]
async fn t56_to_t61_search_all_chats() {
    let seed = Seed::new("search");
    let chats = seeded(&seed);
    let on = seed.start("search");
    on.being_deleted(&chats.deleted);
    let mut w = Win::ready(&on.d).await;
    t56_what(&mut w, &chats).await;
    t57_form(&on, &mut w, &chats).await;
    t58_damaged(&on, &mut w, &chats).await;
    t59_bad(&mut w).await;
    t60_ended(&on, &mut w, &chats).await;
    t61_beside_a_task(&on, &mut w, &chats).await;
}
