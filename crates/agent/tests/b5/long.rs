//! A long chat in a few words: a small budget, files of a known size, and what its requests hold.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::summary::REQUEST_NOTE;

use crate::cl::{self, answer, read, thinking};
use crate::gm;
use crate::rig::{Chat, Ran, Rig, With};
use crate::{gemini, turns};

/// The history's budget of these chats: a step with one file is a little over a tenth of it, and a summary comes at 30,000.
pub const B: u64 = 40_000;
/// The files that take a new chat past three quarters.
pub const FIRST: usize = 8;
/// The files that do it again after a short summary.
pub const NEXT: usize = 7;
/// What only a summary's message has.
pub const HEAD: &str = "## Summary, written by the model";

/// The lines of a file, each 105 bytes as read and 120 in a request: the most one result takes here, about 4,100 estimated tokens with its call.
const LINES: usize = 100;
/// A line's characters that take two bytes in a request.
const QUOTES: usize = 13;

pub fn is_claude(model: &str) -> bool {
    model.starts_with("claude-")
}

fn file_text(n: usize) -> String {
    let line = |i: usize| {
        let word = if i == 1 {
            format!("HELD-{n}.")
        } else {
            String::new()
        };
        let width = 103 - i.to_string().len() - QUOTES;
        format!("{word:x<width$}{}", "\"".repeat(QUOTES))
    };
    let lines: Vec<String> = (1..=LINES).map(line).collect();
    lines.join("\n") + "\n"
}

pub struct Long {
    pub rig: Rig,
    pub chat: Chat,
    count: AtomicUsize,
}

impl Long {
    pub fn new(label: &str, model: &str) -> Self {
        let mut rig = Rig::new(label, []);
        rig.budgets.history = B;
        let chat = rig.chat_on(model);
        Self {
            rig,
            chat,
            count: AtomicUsize::new(0),
        }
    }

    /// `model` reads this many new files in one answer.
    pub fn read_many(&self, model: &str, files: usize) {
        let first = self.count.fetch_add(files, Ordering::SeqCst) + 1;
        let names: Vec<String> = (first..first + files)
            .map(|n| format!("f{n}.txt"))
            .collect();
        for (at, name) in names.iter().enumerate() {
            let text = file_text(first + at);
            self.rig.root.write(&format!("work/{name}"), text);
        }
        if is_claude(model) {
            let calls = names.iter().enumerate();
            let calls = calls.map(|(at, name)| read(&format!("toolu_{first}_{at}"), name));
            let reasoning = thinking("", &format!("CLSIG-{first}"));
            let blocks: Vec<Value> = [reasoning].into_iter().chain(calls).collect();
            self.rig.push([answer(&blocks, "tool_use")]);
        } else {
            let calls: Vec<gm::C> = names.iter().map(|name| gm::rf(name)).collect();
            let seal = format!("GMSIG-{first}");
            self.rig.gm.push([gemini::calls(&seal, &calls)]);
        }
    }

    /// `model` reads one new file in each of its next answers.
    pub fn reads(&self, model: &str, times: usize) {
        for _ in 0..times {
            self.read_many(model, 1);
        }
    }

    /// `model` answers with this text, which is a summary if it is asked for one.
    pub fn says(&self, model: &str, text: &str) {
        if is_claude(model) {
            self.rig.push([cl::says(text)]);
        } else {
            self.rig.gm.push([gm::say(text)]);
        }
    }

    /// A new message whose run does `act` at an event.
    pub async fn run(&self, text: Option<&str>, with: With) -> Ran {
        self.rig.run(&self.chat, text, with).await
    }

    pub async fn say(&self, text: &str) -> Ran {
        self.run(Some(text), With::default()).await
    }

    /// The requests Gemini got, each checked against its rules.
    pub fn to_gemini(&self) -> Vec<Value> {
        let all = self.rig.gm.requests();
        for request in &all {
            assert_eq!(gemini::refusal(request), None, "{request}");
        }
        all
    }

    /// How many requests asked for a summary.
    pub fn asked(&self) -> usize {
        let all = self.to_gemini().into_iter().chain(self.rig.bodies());
        all.filter(asks).count()
    }

    pub fn stored(&self, kind: &str) -> Vec<Value> {
        self.rig.stored(&self.chat, kind)
    }

    /// The summaries made, by their models.
    pub fn made(&self) -> Vec<String> {
        let all = self.stored("historySummarised");
        let models = all.iter().map(|record| record["model"].as_str());
        models.map(|m| m.expect("a model").to_owned()).collect()
    }

    /// Every scripted answer was asked for; Claude refused nothing but reasoning from before a summary, at most once for each.
    pub fn done(&self) {
        let refused = self.rig.cl.refused();
        let is_bound = |why: &String| why.contains("bound to a different conversation");
        assert!(refused.iter().all(is_bound), "{refused:?}");
        assert!(refused.len() <= self.made().len(), "{refused:?}");
        self.rig.used();
        self.to_gemini();
    }
}

/// The parts of a request's messages in order, each with who speaks; Claude's without cache marks.
pub fn parts(body: &Value) -> Vec<(String, Value)> {
    if body.get("messages").is_some() {
        let all = cl::blocks(body).filter(|(holder, _)| ["user", "assistant"].contains(holder));
        return all
            .map(|(holder, block)| (holder.to_owned(), cl::bare(block)))
            .collect();
    }
    let contents = body["contents"].as_array().expect("contents");
    let parts = contents.iter().flat_map(|content| {
        let role = content["role"].as_str().expect("a role").to_owned();
        let parts = content["parts"].as_array().expect("parts");
        parts.iter().map(move |part| (role.clone(), part.clone()))
    });
    parts.collect()
}

/// Whether a request asks for a summary.
pub fn asks(body: &Value) -> bool {
    let last = parts(body).pop();
    last.is_some_and(|(_, part)| part["text"] == REQUEST_NOTE)
}

pub fn first_text(body: &Value) -> String {
    let all = parts(body);
    all[0].1["text"].as_str().expect("a text").to_owned()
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

/// The level a request names.
pub fn level(body: &Value) -> Value {
    let of_gemini = &body["generationConfig"]["thinkingConfig"]["thinkingLevel"];
    let of_claude = &body["output_config"]["effort"];
    if of_gemini.is_null() {
        of_claude.clone()
    } else {
        of_gemini.clone()
    }
}

/// All fields of a request but these.
pub fn without(body: &Value, fields: &[&str]) -> Value {
    let mut body = body.clone();
    for field in fields {
        body.as_object_mut().expect("a body").remove(*field);
    }
    body
}

/// Claude's reasoning in a request, by its signatures.
pub fn reasoning(body: &Value) -> Vec<String> {
    turns::seals(body)
}

pub fn too_long() -> Value {
    json!("This chat is too long to continue. Start a new chat.")
}
