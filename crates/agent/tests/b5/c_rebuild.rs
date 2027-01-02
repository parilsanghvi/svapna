//! T-B5-17: requests rebuilt from random records with summaries at any step, held against the same chat without them (SU2, SU7, SU12).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::ChatHistory;
use svapna_provider::claude::request::body as claude_body;
use svapna_provider::gemini::request::request_body;
use svapna_provider::{CacheUse, CallOptions, CallRequest, ProviderId, RetryPolicy, provider_of};

use crate::book::{Book, told};
use crate::cl::{self, MESSAGES, OPUS, SONNET};
use crate::gemini::refusal;
use crate::long::parts;
use crate::rig::HELIUM;

const LEAST: u64 = 300;
const MOST: u64 = 20_000;
const TIME: Duration = Duration::from_secs(3);
const MODELS: [&str; 3] = [HELIUM, SONNET, OPUS];

/// Splitmix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides).expect("a small number")
    }
}

/// A message of the history.
#[derive(Clone)]
struct Entry {
    /// The seq it began with.
    seq: u64,
    is_result: bool,
    is_model: bool,
    /// What the user typed of it.
    typed: Option<String>,
}

struct Day {
    dice: Dice,
    book: Book,
    entries: Vec<Entry>,
    count: usize,
    model: &'static str,
    task: usize,
    is_open: bool,
    start: u64,
    previous: u64,
    /// The place from which on Claude takes its own reasoning of this task again.
    refused: usize,
    /// How many of the entries the last summary replaced.
    cut: usize,
}

impl Day {
    fn new(seed: u64) -> Self {
        Self {
            dice: Dice(seed),
            book: Book::default(),
            entries: Vec::new(),
            count: 0,
            model: HELIUM,
            task: 0,
            is_open: false,
            start: 0,
            previous: 0,
            refused: 0,
            cut: 0,
        }
    }

    fn next(&mut self) -> usize {
        self.count += 1;
        self.count
    }

    fn enters(&mut self, seq: u64, is_model: bool, typed: Option<String>) {
        self.entries.push(Entry {
            seq,
            is_result: false,
            is_model,
            typed,
        });
    }

    fn message(&mut self) {
        let n = self.next();
        let (typed, pasted) = (format!("WORD-{n}. "), format!("PASTE-{n}\nmore"));
        let seq = match self.dice.roll(3) {
            0 => self.book.user(&[(&typed, true)]),
            1 => self.book.user(&[(&pasted, false)]),
            _ => self.book.user(&[(&typed, true), (&pasted, false)]),
        };
        let has_typed = self.book.records.last().expect("it")["spans"][0]["origin"] == "typed";
        self.enters(seq, false, has_typed.then(|| format!("WORD-{n}.")));
        if !self.is_open {
            (self.previous, self.start) = (self.start, seq);
            (self.is_open, self.refused) = (true, 0);
            self.task += 1;
            self.book.state(&format!("t{}", self.task), "running");
        }
    }

    fn note(&mut self) {
        let n = self.next();
        let seq = self.book.note("reminder", &format!("NOTE-{n}"));
        self.enters(seq, false, None);
    }

    fn can_answer(&self) -> bool {
        self.entries.last().is_some_and(|last| !last.is_model)
    }

    /// An answer with its calls and their results, as the model's provider signs it.
    fn answer(&mut self) {
        if !self.can_answer() {
            return self.message();
        }
        let n = self.next();
        let is_claude = provider_of(self.model) == ProviderId::Claude;
        let id = format!("m{n}");
        let seq = self.book.push(json!({ "type": "messageStarted", "messageId": id, "role": "model", "model": self.model }));
        let mut place = 0;
        if is_claude {
            let sealed = json!({ "claude": cl::thinking("", &format!("CLSIG-{n}")) });
            self.book.push(json!({ "type": "partEnd", "messageId": id, "partIndex": 0, "text": "", "provider": sealed }));
            place = 1;
        }
        let calls = self.dice.roll(5);
        if calls == 0 || self.dice.roll(2) == 0 {
            self.book.push(json!({ "type": "partEnd", "messageId": id, "partIndex": place, "text": format!("SAID-{n}") }));
            place += 1;
        }
        for i in 0..calls {
            let provider = match (is_claude, i) {
                (true, _) => json!({ "claude": { "id": format!("toolu_{n}_{i}") } }),
                (false, 0) => json!({ "thoughtSignature": format!("GMSIG-{n}") }),
                (false, _) => Value::Null,
            };
            self.book.push(json!({ "type": "toolCall", "messageId": id, "partIndex": place + i, "callId": format!("call_{n}_{i}"), "name": "read_file", "args": { "path": format!("{n}.txt") }, "provider": provider }));
        }
        self.book
            .push(json!({ "type": "messageEnded", "messageId": id, "finishReason": "STOP" }));
        self.enters(seq, true, None);
        for i in 0..calls {
            let copy = match self.dice.roll(3) {
                0 => json!({ "type": "error", "message": format!("FAILED-{n}") }),
                _ => json!({ "type": "ok", "output": format!("HELD-{n}") }),
            };
            let outcome = copy["type"].clone();
            let seq = self.book.push(json!({ "type": "toolResult", "callId": format!("call_{n}_{i}"), "name": "read_file", "outcome": outcome, "modelCopy": copy, "display": "read" }));
            if i == 0 {
                self.enters(seq, false, None);
                self.entries.last_mut().expect("it").is_result = true;
            }
        }
    }

    /// A call that was no good, and svapna's second question.
    fn broken(&mut self) {
        if !self.can_answer() {
            return;
        }
        let n = self.next();
        self.book.push(json!({ "type": "messageStarted", "messageId": "b", "role": "model", "model": self.model }));
        self.book.push(json!({ "type": "messageEnded", "messageId": "b", "finishReason": "MALFORMED_FUNCTION_CALL" }));
        let seq = self.book.push(json!({ "type": "layer1Reask", "taskId": "t", "attempt": 1, "error": format!("BAD-{n}") }));
        self.enters(seq, false, None);
    }

    /// Claude declines what came last.
    fn declines(&mut self) {
        if provider_of(self.model) != ProviderId::Claude || !self.can_answer() {
            return;
        }
        self.book.push(json!({ "type": "messageStarted", "messageId": "d", "role": "model", "model": self.model }));
        self.book
            .push(json!({ "type": "messageEnded", "messageId": "d", "finishReason": "declined" }));
    }

    fn summary(&mut self) {
        let places: Vec<usize> = (self.cut + 1..self.entries.len())
            .filter(|at| !self.entries[*at].is_result)
            .collect();
        if places.is_empty() {
            return;
        }
        let sides = u64::try_from(places.len()).expect("small");
        self.cut = places[self.dice.roll(sides)];
        let n = self.next();
        let up_to = self.entries[self.cut].seq;
        self.book
            .summary(up_to, self.start, 10_000, &format!("SUMMARY-{n}"));
    }

    fn step(&mut self) {
        match self.dice.roll(20) {
            0..=3 => self.message(),
            4..=10 => self.answer(),
            11 => self.broken(),
            12 => self.note(),
            13 if self.is_open => {
                let task = format!("t{}", self.task);
                self.book.finish(&task);
                self.is_open = false;
            }
            14..=15 => {
                self.model = MODELS[self.dice.roll(3)];
                self.book
                    .push(json!({ "type": "modelChanged", "model": self.model }));
            }
            16 => self.declines(),
            17 => self.refused = self.entries.len(),
            18..=19 => {
                self.summary();
                self.looks();
            }
            _ => {}
        }
    }

    /// The request of this history, with the places the run gives it.
    fn request(&self, history: &ChatHistory, model: &str) -> CallRequest {
        let place = |place: usize| history.request_place(place);
        let current_task = place(history.place_of(Some(self.start)));
        let options = if provider_of(model) == ProviderId::Gemini {
            CallOptions {
                signed_from: Some(current_task),
                ..CallOptions::default()
            }
        } else {
            CallOptions {
                reasoning_from: current_task.max(place(self.refused)),
                cache: CacheUse::Conversation {
                    previous_task: place(history.place_of(Some(self.previous))),
                    current_task,
                },
                ..CallOptions::default()
            }
        };
        CallRequest {
            model: model.to_owned(),
            system: "The system text.".to_owned(),
            messages: history.messages_for(provider_of(model), Some(self.start)),
            tools: Vec::new(),
            retry: RetryPolicy::Standard,
            deadline: None,
            thinking_level: None,
            no_tool_calls: false,
            options,
        }
    }

    /// Holds both providers' requests against those of the chat without its summaries.
    fn looks(&self) {
        let with = self.book.history();
        let mut live = ChatHistory::new();
        for record in &self.book.records {
            live.apply(record);
        }
        assert!(
            live == with,
            "the running history differs from the stored one"
        );
        let is_summary = |r: &&serde_json::Map<String, Value>| r["type"] == "historySummarised";
        let records = self.book.records.iter().filter(|r| !is_summary(r));
        let plain = ChatHistory::from_records(&records.cloned().collect::<Vec<_>>());
        assert_eq!(plain.messages().len(), self.entries.len());
        assert!(with.auto() == plain.auto() && with.gate() == plain.gate());
        if self.cut == 0 || !self.can_answer() {
            return;
        }
        self.looks_at_gemini(&with, &plain);
        self.looks_at_claude(&with, &plain);
    }

    fn looks_at_gemini(&self, with: &ChatHistory, plain: &ChatHistory) {
        let body = request_body(&self.request(with, HELIUM));
        assert_eq!(refusal(&body), None, "{body}");
        let whole = request_body(&self.request(plain, HELIUM));
        let list = |body: &Value| body["contents"].as_array().expect("contents").clone();
        let (now, before) = (list(&body), list(&whole));
        assert_eq!(now.len(), 1 + self.entries.len() - self.cut);
        assert_eq!(now[1..], before[self.cut..], "the kept messages");
        self.words(now[0]["parts"][0]["text"].as_str().expect("a text"), &[]);
    }

    fn looks_at_claude(&self, with: &ChatHistory, plain: &ChatHistory) {
        let json_of = |history: &ChatHistory| {
            let request = self.request(history, SONNET);
            serde_json::to_value(claude_body(&request)).expect("a body")
        };
        let (body, whole) = (json_of(with), json_of(plain));
        let checked = cl::check(MESSAGES, None, &body);
        assert!(checked.is_ok(), "{checked:?}: {body}");
        let (now, before) = (parts(&body), parts(&whole));
        assert!(
            before.ends_with(&now[1..]),
            "the kept blocks\n{now:?}\n{before:?}"
        );
        // Marks are told by their distance from the end, which the cut leaves alone.
        let marks = |body: &Value| -> Vec<usize> {
            let all: Vec<&Value> = cl::blocks(body)
                .filter(|(holder, _)| ["user", "assistant"].contains(holder))
                .map(|(_, block)| block)
                .collect();
            let marked = all.iter().rev().enumerate();
            let marked = marked.filter(|(_, block)| block.get("cache_control").is_some());
            marked.map(|(at, _)| at).collect()
        };
        let kept = now.len() - 1;
        let only = |all: Vec<usize>| all.into_iter().filter(|at| *at < kept).collect::<Vec<_>>();
        assert_eq!(only(marks(&body)), only(marks(&whole)), "the cache marks");
        let entries = self.entries.iter().enumerate();
        let declined: Vec<usize> = entries
            .filter(|(at, _)| plain.declines().has_message(*at))
            .map(|(at, _)| at)
            .collect();
        self.words(now[0].1["text"].as_str().expect("a text"), &declined);
    }

    /// The summary's message has each word the user typed before the cut, in order, but what was declined.
    fn words(&self, text: &str, declined: &[usize]) {
        let lines = told(text);
        let words = lines.iter().flat_map(|line| line.split_whitespace());
        let got: Vec<&str> = words.filter(|word| word.starts_with("WORD-")).collect();
        let older = self.entries[..self.cut].iter().enumerate();
        let want: Vec<&str> = older
            .filter(|(at, _)| !declined.contains(at))
            .filter_map(|(_, entry)| entry.typed.as_deref())
            .collect();
        assert_eq!(got, want, "what the user typed");
    }
}

/// Why the sequence of this seed fails within its first `steps`.
fn fault(seed: u64, steps: usize) -> Option<String> {
    let run = || {
        let mut day = Day::new(seed);
        day.message();
        for _ in 0..steps {
            day.step();
        }
        day.message();
        day.looks();
    };
    let panic = catch_unwind(AssertUnwindSafe(run)).err()?;
    let text = panic.downcast_ref::<String>().cloned();
    Some(text.unwrap_or_else(|| "a panic".to_owned()))
}

#[test]
fn t17_random_records() {
    let start = Instant::now();
    let next = AtomicU64::new(0);
    let failed = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    if seed >= MOST || (seed >= LEAST && start.elapsed() > TIME) {
                        return;
                    }
                    let steps = 5 + Dice(seed).roll(40);
                    if fault(seed, steps).is_some() {
                        let mut failed = failed.lock().unwrap_or_else(PoisonError::into_inner);
                        failed.get_or_insert((seed, steps));
                        next.store(MOST, Ordering::SeqCst);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some((seed, most)) = failed {
        let shortest = (0..=most).find_map(|steps| fault(seed, steps).map(|why| (steps, why)));
        let (steps, why) = shortest.expect("it fails again");
        panic!("seed {seed}, {steps} steps: {why}");
    }
}
