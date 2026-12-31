//! One chat whose answers come from whichever provider is asked, and a user who changes its model on cue.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_agent::{CancelToken, RunOutcome};

use crate::cl::{self, answer, call, overloaded, read, text, thinking};
use crate::gemini;
use crate::gm;
use crate::rig::{Chat, Menu, Ran, Rig, With, lock};
use crate::sound::Sound;
use crate::turns::{broken, cut, down, refusal};

/// What a model answers to one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It reads this many files, each at once.
    Reads(usize),
    /// It reads a file that isn't there, always the same.
    Missing,
    /// It calls a tool with arguments that can't be.
    Wrong,
    /// It says something, which closes the task.
    Says,
    /// `finish_task`.
    Finishes,
    /// It can't be reached, and the run ends.
    Down,
    /// It begins to say something and never ends.
    Hangs,
    /// Claude declines.
    Declines,
    /// It is busy, and svapna may try again at once.
    Busy,
    /// It is busy, and svapna waits for a long time.
    Away,
}

/// When the user picks another model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// As soon as an answer has ended, before its tools run.
    Ended,
    /// In a wait of more than ten seconds.
    Waits,
}

pub type Cues = VecDeque<(Cue, Option<&'static str>)>;

fn is_cue(cue: Cue, event: &Value) -> bool {
    match cue {
        Cue::Ended => event["type"] == "messageEnded" && event["finishReason"] != "modelChanged",
        Cue::Waits => {
            let seconds = event["waitSeconds"].as_f64();
            event["type"] == "retrying" && seconds.is_some_and(|seconds| seconds > 10.0)
        }
    }
}

pub fn is_claude(model: &str) -> bool {
    model.starts_with("claude-")
}

/// Does `act` at the `nth` event of a kind.
pub fn at(
    kind: &'static str,
    nth: usize,
    act: impl Fn(&CancelToken) + Send + Sync + 'static,
) -> With {
    let seen = AtomicUsize::new(0);
    With {
        hook: Some(Box::new(move |event, cancel| {
            if event["type"] == kind && seen.fetch_add(1, Ordering::SeqCst) + 1 == nth {
                act(cancel);
            }
        })),
        stops_in_tool: false,
    }
}

/// Picks a model at each cue that names one; stops at the first piece of a text if `stops`.
fn on_cue(menu: Menu, cues: Cues, stops: bool) -> With {
    let cues = Mutex::new(cues);
    With {
        hook: Some(Box::new(move |event, cancel| {
            if stops && event["type"] == "textDelta" {
                cancel.cancel();
            }
            let mut cues = lock(&cues);
            if cues.front().is_some_and(|(cue, _)| is_cue(*cue, event))
                && let Some((_, Some(model))) = cues.pop_front()
            {
                menu.pick(model);
            }
        })),
        stops_in_tool: false,
    }
}

pub struct Play {
    pub rig: Rig,
    pub chat: Chat,
    pub sound: Sound,
    /// How many requests of the next run Claude refuses for its reasoning.
    pub refusals: usize,
    count: AtomicUsize,
    /// Never opens.
    gate: Arc<tokio::sync::Semaphore>,
}

impl Play {
    pub fn new(label: &str, model: &str) -> Self {
        let rig = Rig::new(label, []);
        let chat = rig.chat_on(model);
        Self::of(rig, chat)
    }

    /// Goes on with a chat; what was sent before is not looked at.
    pub fn of(rig: Rig, chat: Chat) -> Self {
        let sound = Sound::since(&rig);
        Self {
            chat,
            rig,
            sound,
            refusals: 0,
            count: AtomicUsize::new(0),
            gate: gm::gate(),
        }
    }

    pub fn next(&self) -> usize {
        self.count.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// New files, each with a mark of its own.
    fn files(&self, count: usize) -> Vec<String> {
        let file = |_| {
            let n = self.next();
            let name = format!("f{n}.txt");
            self.rig
                .root
                .write(&format!("work/{name}"), format!("HELD-{n}.\n"));
            name
        };
        (0..count).map(file).collect()
    }

    /// `model` gives this answer to its next request.
    pub fn answers(&self, model: &str, given: Answer) {
        let n = self.next();
        if is_claude(model) {
            self.rig.push([self.claudes(n, given)]);
            return;
        }
        let missing = gm::rf("missing.txt");
        let seal = format!("GMSIG-{n}");
        let said = gm::say(&format!("SAID-{n}."));
        self.rig.gm.push([match given {
            Answer::Reads(count) => {
                let files = self.files(count);
                let calls: Vec<gm::C> = files.iter().map(|file| gm::rf(file)).collect();
                gemini::calls(&seal, &calls)
            }
            Answer::Missing => gemini::calls(&seal, &[missing]),
            Answer::Wrong => {
                let wrong = gm::call("read_file", json!({ "wrong": n }));
                gemini::calls(&seal, &[wrong])
            }
            Answer::Says | Answer::Declines => said,
            Answer::Finishes => {
                let summary = json!({ "summary": "All of it." });
                gemini::calls(&seal, &[gm::call("finish_task", summary)])
            }
            Answer::Down => gm::day_limit(),
            Answer::Hangs => said.held(&self.gate),
            Answer::Busy => gm::unavailable(),
            Answer::Away => gemini::waits(40),
        }]);
    }

    fn claudes(&self, n: usize, given: Answer) -> cl::Reply {
        let reasoning = thinking("", &format!("CLSIG-{n}"));
        let id = format!("toolu_{n}");
        let said = text(&format!("SAID-{n}."));
        let with = |call: Value| answer(&[reasoning.clone(), call], "tool_use");
        match given {
            Answer::Reads(count) => {
                let files = self.files(count);
                let calls = files.iter().enumerate();
                let calls = calls.map(|(at, file)| read(&format!("{id}_{at}"), file));
                let blocks: Vec<Value> = [reasoning].into_iter().chain(calls).collect();
                answer(&blocks, "tool_use")
            }
            Answer::Missing => with(read(&id, "missing.txt")),
            Answer::Wrong => with(call(&id, "read_file", &json!({ "wrong": n }))),
            Answer::Says => answer(&[reasoning, said], "end_turn"),
            Answer::Finishes => {
                let summary = json!({ "summary": "All of it." });
                with(call(&id, "finish_task", &summary))
            }
            Answer::Down => down(),
            Answer::Hangs => cut(&[reasoning, said]),
            Answer::Declines => refusal(&[], None),
            Answer::Busy => overloaded(),
            Answer::Away => overloaded().headers(&[("retry-after", "40")]),
        }
    }

    /// Claude's call that ends in the middle of its input.
    pub fn breaks(&self) {
        let id = format!("toolu_{}", self.next());
        self.rig.push([broken(&id)]);
    }

    /// One run, of a new message or of the task that stopped, which leaves everything sound.
    pub async fn run(&mut self, is_new: bool, with: With) -> Ran {
        let text = format!("MSG-{}.", self.next());
        let text = is_new.then_some(text.as_str());
        let ran = self.rig.run(&self.chat, text, with).await;
        self.is_sound();
        ran
    }

    /// Looks at what was sent since the last time.
    pub fn is_sound(&mut self) {
        let want = std::mem::take(&mut self.refusals);
        let refused = self.sound.look(&self.rig, &self.chat, want);
        assert_eq!(refused, Ok(want));
    }

    /// Queues each answer with the model that gives it, and gives the user who switches between them.
    pub fn plan(&self, answers: &[(&'static str, Answer)]) -> With {
        let mut cues = Cues::new();
        for (at, (model, given)) in answers.iter().enumerate() {
            self.answers(model, *given);
            let next = answers.get(at + 1).map(|(next, _)| *next);
            let next = next.filter(|next| next != model);
            match given {
                Answer::Busy => assert!(next.is_none(), "it is asked again at once"),
                Answer::Away => cues.push_back((Cue::Waits, next)),
                _ => cues.push_back((Cue::Ended, next)),
            }
        }
        let stops = answers.iter().any(|(_, given)| *given == Answer::Hangs);
        self.on_cue(cues, stops)
    }

    pub fn on_cue(&self, cues: Cues, stops: bool) -> With {
        on_cue(self.rig.menu(&self.chat), cues, stops)
    }

    /// A new message, answered so.
    pub async fn say(&mut self, answers: &[(&'static str, Answer)]) -> RunOutcome {
        let with = self.plan(answers);
        self.run(true, with).await.outcome
    }

    /// Continue, answered so.
    pub async fn goes_on(&mut self, answers: &[(&'static str, Answer)]) -> RunOutcome {
        let with = self.plan(answers);
        self.run(false, with).await.outcome
    }

    pub fn switch(&self, model: &str) {
        self.rig.switch(&self.chat, model);
    }

    /// The model of each call of the chat's log, in order.
    pub fn asked(&self) -> Vec<String> {
        let calls = self.rig.calls(&self.chat);
        let models = calls.iter().map(|call| call["model"].as_str());
        models
            .map(|model| model.expect("a model").to_owned())
            .collect()
    }

    /// How each answer ended.
    pub fn ends(&self) -> Vec<String> {
        let ends = self.rig.stored(&self.chat, "messageEnded");
        let reasons = ends.iter().map(|end| end["finishReason"].as_str());
        reasons
            .map(|reason| reason.expect("a reason").to_owned())
            .collect()
    }

    /// The newest request to Gemini.
    pub fn last_request(&self) -> Value {
        self.rig.gm.requests().pop().expect("a request")
    }
}
