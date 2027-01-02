//! One chat with a daily limit, on a clock that only the test moves.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::{ProviderId, StopReason};
use svapna_provider::provider_of;
use svapna_store::layout::config_path;
use svapna_store::{Clock, LimitChange, LimitUnit, ModelCall, Store};

use crate::cl::{MESSAGES, SONNET};
use crate::play::Play;
use crate::rig::{Chat, HELIUM, Ran, Rig, With};

pub const MODELS: [&str; 2] = [HELIUM, SONNET];

/// The tokens of each scripted answer, in and out.
pub const EACH: u64 = 15;

pub const REACHED: RunOutcome = RunOutcome::Stopped(StopReason::DailyLimit);
pub const UNREADABLE: RunOutcome = RunOutcome::Stopped(StopReason::LimitUnreadable);

pub fn other(model: &str) -> &'static str {
    if model == SONNET { HELIUM } else { SONNET }
}

pub fn name(model: &str) -> &'static str {
    if model == SONNET { "Claude" } else { "Gemini" }
}

/// Tue 5 Jan 2027, 10:00 at +05:30, until the test moves it.
pub struct Hand(AtomicU64);

impl Clock for Hand {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        19_800
    }
}

impl Hand {
    pub fn pass(&self, hours: u64) {
        self.0.fetch_add(hours * 3_600, Ordering::SeqCst);
    }
}

pub struct Limited {
    pub play: Play,
    pub clock: Arc<Hand>,
    pub model: &'static str,
}

impl Limited {
    pub fn new(label: &str, model: &'static str) -> Self {
        let clock = Arc::new(Hand(AtomicU64::new(1_799_123_400)));
        let mut rig = Rig::new(label, []);
        rig.store = Arc::new(Store::with_clock(home(&rig), clock.clone()));
        let chat = rig.chat_on(model);
        Self {
            play: Play::of(rig, chat),
            clock,
            model,
        }
    }

    pub fn rig(&self) -> &Rig {
        &self.play.rig
    }

    pub fn chat(&self) -> &Chat {
        &self.play.chat
    }

    /// The daemon starts again, and reads `config.toml` anew.
    pub fn restart(&mut self) {
        let chat = Chat {
            id: self.play.chat.id.clone(),
            first: self.play.chat.first.clone(),
        };
        self.play.rig.restart(&chat);
        let store = Store::with_clock(home(&self.play.rig), self.clock.clone());
        let config = store.load_config().config;
        store.set_daily_limits(config.daily_limits().clone());
        self.play.rig.store = Arc::new(store);
    }

    pub fn start_with(&mut self, config: &str) {
        std::fs::write(config_path(&home(self.rig())), config).expect("config.toml");
        self.restart();
    }

    pub fn limit(&self, model: &str, calls: Option<u64>, tokens: Option<u64>) {
        limit(&self.rig().store, model, calls, tokens);
    }

    /// The limits at the chat's own provider.
    pub fn lim(&self, calls: impl Into<Option<u64>>, tokens: impl Into<Option<u64>>) {
        self.limit(self.model, calls.into(), tokens.into());
    }

    /// Calls of others today at this model's provider.
    pub fn others(&self, model: &str, calls: u64, tokens: u64) {
        let call = ModelCall {
            provider: provider_of(model).into(),
            model: model.to_owned(),
            calls,
            attempts: calls,
            input_tokens: Some(tokens),
            output_tokens: Some(0),
            cached_input_tokens: None,
            cache_write_tokens: None,
            tokens_complete: true,
            role: "wake".to_owned(),
            owner: "task-1".to_owned(),
            chat_id: None,
            tier: None,
        };
        self.rig().store.record_model_call(&call).expect("a row");
    }

    /// Today's calls and tokens at this model's provider, and the calls without a row.
    pub fn used(&self, model: &str) -> (u64, u64, u64) {
        let today = self.rig().store.used_today(provider_of(model).into());
        let today = today.expect("the meter can be read");
        (today.used.calls, today.used.tokens, today.not_recorded)
    }

    /// The requests each provider got: Gemini's, Claude's, and Claude's counts.
    pub fn sent(&self) -> (usize, usize, usize) {
        let seen = self.rig().cl.seen();
        let asked = seen.iter().filter(|seen| seen.path == MESSAGES).count();
        (self.rig().gm.raw().len(), asked, seen.len() - asked)
    }

    /// The next run without a script of its own.
    pub async fn goes(&mut self, is_new: bool) -> Ran {
        self.play.run(is_new, With::default()).await
    }

    /// Everything stored of the chat.
    pub fn records(&self) -> Vec<Value> {
        let all = self.rig().records(self.chat()).into_iter();
        all.map(Value::Object).collect()
    }
}

pub fn home(rig: &Rig) -> PathBuf {
    rig.root.path.join("home")
}

pub fn limit(store: &Store, model: &str, calls: Option<u64>, tokens: Option<u64>) {
    let change = |unit, value| LimitChange {
        provider: provider_of(model).into(),
        unit,
        value,
    };
    let saved = store.save_daily_limits(&[
        change(LimitUnit::Calls, calls),
        change(LimitUnit::Tokens, tokens),
    ]);
    saved.expect("the limits are saved");
}

/// TC and TT of the cases.
pub fn words(model: &str, unit: &str, amount: &str) -> String {
    let plural = if amount == "1" { "" } else { "s" };
    format!(
        "You've reached your limit of {amount} {} {unit}{plural} for today. Finished steps are kept. The count starts over at midnight.",
        name(model)
    )
}

fn wire(model: &str) -> &'static str {
    match provider_of(model) {
        ProviderId::Gemini => "gemini",
        ProviderId::Claude => "claude",
    }
}

/// STOPPED: one error with these words and this limit, then the task's state, and nothing of an answer after `answers` of them.
#[track_caller]
pub fn stopped(ran: &Ran, answers: usize, model: &str, stop: Option<(&str, u64)>, text: &str) {
    let kind = if stop.is_some() {
        "dailyLimit"
    } else {
        "limitUnreadable"
    };
    assert_eq!(ran.stop(), (kind.to_owned(), text.to_owned()));
    let mut limit = json!({ "provider": wire(model) });
    if let Some((unit, amount)) = stop {
        (limit["unit"], limit["amount"]) = (json!(unit), json!(amount));
    }
    assert_eq!(ran.of("error")[0]["limit"], limit);
    let last = ran.sent.last().expect("an event");
    assert_eq!(last["type"], "taskState");
    assert_eq!(
        (&last["state"], &last["reason"]),
        (&json!("stopped"), &json!(kind))
    );
    assert_eq!(ran.of("messageStarted").len(), answers);
    assert_eq!(ran.of("outcome").len(), 0);
}
