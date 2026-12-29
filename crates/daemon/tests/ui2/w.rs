//! The UI-2 harness over O3's: W2, a connection that learns only from its notifications; the pending gate card as each place shows it and as a plain reading of the records gives it; and homes changed by hand.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub use crate::body::{NEW, body, clean, made};
pub use crate::h::*;

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: every random act and race.
pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

/// `pendingGateCardId`, absent and never null when no card waits.
#[track_caller]
pub fn card_of(v: &Value) -> Option<String> {
    match v.get("pendingGateCardId") {
        None => None,
        Some(Value::String(id)) => Some(id.clone()),
        Some(other) => panic!("GC1: pendingGateCardId is {other}: {v}"),
    }
}

/// W2: it never subscribes.
pub struct Watch {
    c: Client,
    /// Every `chat.stateChanged` it got, in order.
    pub seen: Vec<Value>,
}

impl Watch {
    pub async fn new(g: &G) -> Self {
        Self {
            c: g.d.client().await,
            seen: Vec::new(),
        }
    }

    async fn next(&mut self, wait: Duration) -> Option<Value> {
        let n = self.c.next_note(wait).await?;
        if n["method"] == "chat.stateChanged" {
            self.seen.push(n["params"].clone());
        }
        Some(n)
    }

    /// The next `chat.stateChanged` of `chat` that has `card`, or has none.
    pub async fn told(&mut self, chat: &str, card: Option<&str>) -> Value {
        while let Some(n) = self.next(Duration::from_secs(30)).await {
            let p = &n["params"];
            if n["method"] == "chat.stateChanged"
                && p["chatId"] == chat
                && card_of(p).as_deref() == card
            {
                return p.clone();
            }
        }
        panic!("no chat.stateChanged with {card:?}: {:#?}", self.seen);
    }

    /// Reads on until nothing comes for a moment.
    pub async fn catch_up(&mut self) {
        while self.next(Duration::from_millis(100)).await.is_some() {}
    }

    /// The card of each `chat.stateChanged` of `chat` so far, one for each change.
    #[track_caller]
    pub fn cards(&self, chat: &str) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = self
            .seen
            .iter()
            .filter(|p| p["chatId"] == chat)
            .map(card_of)
            .collect();
        out.dedup();
        out
    }

    /// `chat.list`'s entry.
    pub async fn listed(&mut self, chat: &str) -> Value {
        info(&mut self.c, chat).await
    }
}

/// `chat.list` and `chat.get` both show `card`.
pub async fn shows(c: &mut Client, chat: &str, card: Option<&str>, at: &str) {
    let listed = card_of(&info(c, chat).await);
    assert_eq!(listed.as_deref(), card, "{at}: chat.list");
    let got = get(c, chat).await;
    assert_eq!(card_of(&got).as_deref(), card, "{at}: chat.get");
}

/// `chat.get`'s result.
pub async fn get(c: &mut Client, chat: &str) -> Value {
    let r = c.call("chat.get", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "chat.get: {r}");
    r["result"].clone()
}

/// The pending card by O3 E9, read plainly from the records.
#[track_caller]
pub fn by_records(records: &[Value]) -> Option<String> {
    let mut card = None;
    for r in records {
        match r["type"].as_str() {
            Some("gateCard") => card = Some(word(&r["cardId"])),
            Some("gateCardAnswered" | "gateStarted" | "taskFinished" | "taskDiscarded") => {
                card = None;
            }
            Some("userMessage") => assert_eq!(card, None, "E9: a message with a card pending: {r}"),
            _ => {}
        }
    }
    card
}

/// `method`, sent again while the last run still lets go of the chat.
pub async fn sent(c: &mut Client, method: &str, params: &Value) -> Value {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let r = c.call(method, params.clone()).await;
        if reason(&r) != Some("chatBusy") || Instant::now() > end {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Waits until no run goes in the chat, as `chat.list` has it.
pub async fn idle(c: &mut Client, chat: &str) {
    let end = Instant::now() + Duration::from_secs(90);
    while info(c, chat).await["state"] == "running" {
        assert!(Instant::now() < end, "the run never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub fn typed(text: &str) -> Value {
    json!([{ "text": text, "origin": "typed" }])
}

/// The text of the request's last content, empty when it is a tool's result.
pub fn last_text(request: &Value) -> String {
    let last = request["contents"].as_array().and_then(|c| c.last());
    last.map_or_default(|c| word(&c["parts"][0]["text"]))
}

/// Answers a request by what its last content says: `CARD` gets a new file and `finish_task`, anything else a plain word.
pub fn by_message(g: &G) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    g.d.tt.route(|request| {
        let text = last_text(request);
        if !text.contains("CARD") {
            return Some(say("ok"));
        }
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Some(calls(&[wr(&format!("src/n{n}.txt"), "new\n"), finish("x")]))
    });
}

/// Answers P2.5 R1's reminder, so a run may end with its task open.
pub fn unreminded(g: &G) {
    g.d.tt.route(|request| {
        last_text(request)
            .contains("haven't called finish_task")
            .then(|| say("still stopping"))
    });
}

/// A chat under `config` in Accept edits, whose edits ask nothing.
pub async fn quiet_chat(g: &G, c: &mut Client, config: &svapna_protocol::ProjectConfig) -> Chat {
    let chat = g.chat(c).await;
    g.set(c, &chat, config).await;
    g.mode(c, &chat, "acceptEdits").await;
    chat
}

/// Waits for `f`, answering the run's prompts until then.
pub async fn until_so(
    c: &mut Client,
    chat: &Chat,
    what: &str,
    f: impl Fn() -> bool,
) -> Vec<(u64, Value)> {
    let mut seen = Vec::new();
    let end = Instant::now() + Duration::from_secs(60);
    while !f() {
        assert!(Instant::now() < end, "never: {what}: {seen:#?}");
        let Some(n) = c.chat_event(&chat.id, Duration::from_millis(50)).await else {
            continue;
        };
        let e = n["event"].clone();
        if e["type"] == "permissionAsked" {
            let r = answer(c, &chat.id, &e, "allowOnce").await;
            assert!(r.get("result").is_some(), "permission.answer: {r}");
        }
        seen.push((n["seq"].as_u64().expect("seq"), e));
    }
    seen
}

/// Waits until the chats' records stop growing, a close's bring-back included.
pub async fn still(g: &G, chats: &[&Chat]) {
    let sizes = || -> Vec<(usize, usize)> {
        chats
            .iter()
            .map(|chat| {
                let (messages, tasks) = g.records(chat);
                (messages.len(), tasks.len())
            })
            .collect()
    };
    let end = Instant::now() + Duration::from_secs(60);
    let mut last = sizes();
    loop {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let now = sizes();
        if now == last {
            return;
        }
        assert!(Instant::now() < end, "the records never stop growing");
        last = now;
    }
}

/// Rewrites a chat's file line by line.
pub fn rewrite(home: &Path, chat: &str, file: &str, change: impl Fn(&mut Value)) {
    let path = home.join("chats").join(chat).join(file);
    let mut lines = jsonl(&path);
    lines.iter_mut().for_each(change);
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&path, text).expect("write");
}

/// Takes from a stored record every field UI-2 added, as an older daemon would have written it.
pub fn older(r: &mut Value) {
    let finished = r["type"] == "taskFinished";
    let usage = r.get_mut("usage").and_then(Value::as_object_mut);
    for role in usage.into_iter().flat_map(|u| u.values_mut()) {
        if let Some(role) = role.as_object_mut() {
            role.remove("unknownCalls");
        }
    }
    let Some(map) = r.as_object_mut() else {
        return;
    };
    for key in NEW {
        map.remove(key);
    }
    if finished {
        map.remove("files");
    }
}

/// Makes a chat's records an older daemon's.
pub fn aged(home: &Path, chat: &str) {
    rewrite(home, chat, "messages.jsonl", older);
}

/// Leaves a chat's records as a crash after `seq` would have.
pub fn cut_after(home: &Path, chat: &str, seq: u64) {
    keep_messages(home, chat, |r| r["seq"].as_u64() <= Some(seq));
    keep_tasks(home, chat, |r| r["type"] != "finished");
}

/// Every event of the chat as a connection that subscribes from the start gets it: the whole params.
pub async fn replayed(g: &G, chat: &Chat) -> Vec<Value> {
    let last = g.d.messages(&chat.id).len();
    let mut c = g.d.client().await;
    let r = c
        .call(
            "chat.subscribe",
            json!({ "chatId": chat.id, "afterSeq": 0 }),
        )
        .await;
    assert!(r.get("result").is_some(), "chat.subscribe: {r}");
    let mut out = Vec::new();
    while out.len() < last {
        let n = c.chat_event(&chat.id, Duration::from_secs(30)).await;
        out.push(n.unwrap_or_else(|| panic!("no event {}", out.len() + 1)));
    }
    out
}

/// A fixed-seed source of choices.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("small")
    }
}
