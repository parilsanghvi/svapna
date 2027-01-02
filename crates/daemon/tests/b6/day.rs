//! A daemon whose days the test turns, and what its windows are told of the limits.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_protocol::ProviderId;
use svapna_store::{Clock, ModelCall, Store};

use crate::cl::{self, MESSAGES, SONNET};
use crate::h::{BOTH, HELIUM, How, T, until};
use crate::support::{Client, ManualClock, Reply, call, say, turn};

/// Tue 5 Jan 2027, 10:00 at +05:30.
const T0: u64 = 1_799_123_400;
pub const HOUR: u64 = 3_600;
pub const TODAY: &str = "2027-01-05";
/// Long enough for a message that is on its way.
pub const SOON: Duration = Duration::from_secs(20);

/// A wall clock in a zone fixed at +05:30.
pub struct Wall(AtomicU64);

impl Clock for Wall {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        19_800
    }
}

impl Wall {
    pub fn pass(&self, seconds: u64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }

    /// So many seconds from the start of the test's day at 10:00.
    pub fn at(&self, seconds: i64) {
        self.0
            .store(T0.saturating_add_signed(seconds), Ordering::SeqCst);
    }
}

pub struct Day {
    pub t: T,
    pub wall: Arc<Wall>,
    /// What the daemon's own waits go by.
    pub hand: ManualClock,
}

impl std::ops::Deref for Day {
    type Target = T;
    fn deref(&self) -> &T {
        &self.t
    }
}

pub fn how(config: Option<String>, wall: &Arc<Wall>, hand: &ManualClock) -> How {
    How {
        config,
        clock: Some(hand.clone()),
        wall: Some(wall.clone()),
        ..How::default()
    }
}

impl Day {
    /// Both providers have a key, and `config.toml` holds this; none leaves the home without one.
    pub fn new(label: &str, config: Option<&str>) -> Self {
        Self::with_keys(label, config, &BOTH)
    }

    pub fn with_keys(label: &str, config: Option<&str>, keys: &[ProviderId]) -> Self {
        let wall = Arc::new(Wall(AtomicU64::new(T0)));
        let hand = ManualClock::default();
        let t = T::start(label, keys, &how(config.map(str::to_owned), &wall, &hand));
        Self { t, wall, hand }
    }

    /// Starts anew on the home as it is.
    pub async fn again(self) -> Self {
        let config = self.config();
        self.again_with(config).await
    }

    /// Starts anew with this `config.toml`.
    pub async fn again_with(self, config: Option<String>) -> Self {
        let Self { t, wall, hand } = self;
        let t = t.restart(&how(config, &wall, &hand)).await;
        Self { t, wall, hand }
    }

    pub fn config(&self) -> Option<String> {
        std::fs::read_to_string(self.home().join("config.toml")).ok()
    }

    pub fn store(&self) -> Arc<Store> {
        self.daemon.store()
    }

    /// One row of calls that ended now.
    pub fn used(&self, provider: ProviderId, role: &str, calls: u64, tokens: u64) {
        let row = row(provider, role, calls, tokens);
        self.store().record_model_call(&row).expect("a row");
    }

    /// The requests for an answer each provider got.
    pub fn sent(&self, provider: ProviderId) -> usize {
        match provider {
            ProviderId::Gemini => self.tt.model_requests().len(),
            ProviderId::Claude => {
                let seen = self.cl.seen();
                seen.iter().filter(|seen| seen.path == MESSAGES).count()
            }
        }
    }

    /// Everything sent to either, counts of tokens too.
    pub fn all_sent(&self) -> usize {
        self.tt.requests().len() + self.cl.seen().len()
    }

    /// The next answer of this provider: it reads a file, or says that it is done.
    pub fn answers(&self, provider: ProviderId, reads: usize) {
        for (n, file) in FILES.iter().enumerate().take(reads) {
            match provider {
                ProviderId::Gemini => {
                    let read = call("read_file", &json!({ "path": format!("src/{file}") }));
                    self.tt.push(turn(&[read], "STOP"));
                }
                ProviderId::Claude => {
                    let id = format!("toolu_{}_{n}", self.cl.seen().len());
                    let read = cl::read(&id, &format!("src/{file}"));
                    self.cl.push(cl::answer(&[read], "tool_use"));
                }
            }
        }
    }

    pub fn says(&self, provider: ProviderId, words: &str) {
        match provider {
            ProviderId::Gemini => self.tt.push(say(words)),
            ProviderId::Claude => self.cl.push(cl::says(words)),
        }
    }

    pub fn gemini(&self, reply: Reply) {
        self.tt.push(reply);
    }

    /// A new chat on this provider's model.
    pub async fn chat(
        &self,
        c: &mut Client,
        provider: ProviderId,
        folder: &std::path::Path,
    ) -> String {
        let chat = self.create(c, folder).await;
        let on = json!({ "chatId": chat, "model": model_of(provider) });
        let set = c.call("chat.setModel", on).await;
        assert!(set.get("result").is_some(), "chat.setModel: {set}");
        chat
    }

    /// Waits until the run of this chat is over and nothing more is written.
    pub async fn rests(&self, chat: &str) {
        until("the end of the run", || {
            let records = self.messages(chat);
            let last = records.iter().rfind(|r| r["type"] == "taskState");
            last.is_some_and(|last| last["state"] != "running")
        })
        .await;
        self.wait_idle(chat).await;
    }

    /// The records of this type, in order.
    pub fn of(&self, chat: &str, kind: &str) -> Vec<Value> {
        let records = self.messages(chat).into_iter();
        records.filter(|record| record["type"] == kind).collect()
    }

    /// STOPPED by a limit: the last two records say so, and with what words.
    #[track_caller]
    pub fn stopped(
        &self,
        chat: &str,
        provider: ProviderId,
        unit: Option<(&str, u64)>,
        words: &str,
    ) {
        let records = self.messages(chat);
        let [.., error, state] = records.as_slice() else {
            panic!("no stop: {records:?}");
        };
        let kind = if unit.is_some() {
            "dailyLimit"
        } else {
            "limitUnreadable"
        };
        let mut limit = json!({ "provider": provider.as_str() });
        if let Some((unit, amount)) = unit {
            (limit["unit"], limit["amount"]) = (json!(unit), json!(amount));
        }
        assert_eq!(
            (&error["type"], &error["kind"]),
            (&json!("error"), &json!(kind))
        );
        assert_eq!(
            (&error["limit"], &error["message"]),
            (&limit, &json!(words))
        );
        assert_eq!(
            (&state["state"], &state["reason"]),
            (&json!("stopped"), &json!(kind))
        );
    }
}

const FILES: [&str; 2] = ["main.rs", "lib.rs"];

pub fn model_of(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::Gemini => HELIUM,
        ProviderId::Claude => SONNET,
    }
}

pub fn other(provider: ProviderId) -> ProviderId {
    match provider {
        ProviderId::Gemini => ProviderId::Claude,
        ProviderId::Claude => ProviderId::Gemini,
    }
}

pub fn name(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::Gemini => "Gemini",
        ProviderId::Claude => "Claude",
    }
}

pub fn row(provider: ProviderId, role: &str, calls: u64, tokens: u64) -> ModelCall {
    ModelCall {
        provider: provider.into(),
        model: model_of(provider).to_owned(),
        calls,
        attempts: calls,
        input_tokens: Some(tokens),
        output_tokens: Some(0),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: true,
        role: role.to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
        tier: None,
    }
}

/// TC of the cases.
pub fn reached(provider: ProviderId, calls: u64) -> String {
    let plural = if calls == 1 { "" } else { "s" };
    format!(
        "You've reached your limit of {calls} {} call{plural} for today. Finished steps are kept. The count starts over at midnight.",
        name(provider)
    )
}

pub fn change(provider: ProviderId, unit: &str, value: impl Into<Value>) -> Value {
    json!({ "provider": provider.as_str(), "unit": unit, "value": value.into() })
}

pub async fn set(c: &mut Client, changes: &[Value]) -> Value {
    c.call("usage.setLimits", json!({ "changes": changes }))
        .await
}

/// Sets the limits of a provider, or takes them out.
pub async fn limit(c: &mut Client, provider: ProviderId, calls: Option<u64>, tokens: Option<u64>) {
    let both = [
        change(provider, "calls", calls),
        change(provider, "tokens", tokens),
    ];
    let saved = set(c, &both).await;
    assert_eq!(saved["result"], json!({}), "{saved}");
}

pub async fn get(c: &mut Client) -> Value {
    let page = c.call("usage.get", json!({})).await;
    assert!(page.get("result").is_some(), "usage.get: {page}");
    page["result"].clone()
}

/// What a page or a message says of one provider.
#[track_caller]
pub fn of(all: &Value, provider: ProviderId) -> Value {
    let mut all = all["providers"].as_array().expect("providers").iter();
    let found = all.find(|one| one["provider"] == provider.as_str());
    found
        .unwrap_or_else(|| panic!("no {}", provider.as_str()))
        .clone()
}

/// The next `usage.totals` within this time.
pub async fn totals(c: &mut Client, wait: Duration) -> Option<Value> {
    loop {
        let note = c.next_note(wait).await?;
        if note["method"] == "usage.totals" {
            return Some(note["params"].clone());
        }
    }
}

pub async fn next(c: &mut Client) -> Value {
    totals(c, SOON).await.expect("the totals")
}
