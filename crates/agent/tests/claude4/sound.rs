//! SOUND: every request is one its provider takes, holds all that was said and done, and nothing of the other provider's reasoning.

use std::collections::HashSet;

use serde_json::Value;

use crate::cl;
use crate::gemini::{PLACEHOLDER, refusal, signatures};
use crate::rig::{Chat, Rig};
use crate::turns::seals;

/// Why Claude refuses reasoning that stands in another conversation than the one it was made in.
const BOUND: &str = "bound to a different conversation";

/// What may never reach Gemini.
const CLAUDES: [&str; 6] = [
    "CLSIG",
    "CLTHINK",
    "CLNOTE",
    "toolu_",
    "redacted_thinking",
    "modelChanged",
];

/// What may never reach Claude.
const GEMINIS: [&str; 4] = [
    "GMSIG",
    "thoughtSignature",
    "skip_thought_signature",
    "modelChanged",
];

/// The words a case plants, in order: `MSG-3.` in a message, `SAID-3.` in an answer and `HELD-3.` in a file.
pub fn marks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('-') {
        let mut words = ["MSG", "SAID", "HELD"].into_iter();
        let word = words.find(|word| text[..at].ends_with(word));
        let rest = &text[at + 1..];
        let end = rest.find(|c: char| !c.is_ascii_digit());
        let (number, after) = rest.split_at(end.unwrap_or(rest.len()));
        if let Some(word) = word
            && !number.is_empty()
            && after.starts_with('.')
        {
            found.push(format!("{word}-{number}"));
        }
    }
    found
}

fn seq(record: &Value) -> u64 {
    record["seq"].as_u64().unwrap_or(0)
}

/// The place of the message that opened the task.
fn start_of(records: &[Value], task: &str) -> u64 {
    let is_first = |r: &Value| r["type"] == "taskState" && r["taskId"] == task;
    let at = records.iter().position(is_first).unwrap_or(records.len());
    let mut before = records[..at].iter().rev();
    before
        .find(|record| record["type"] == "userMessage")
        .map_or(0, seq)
}

fn is_claudes(model: &Value) -> bool {
    model
        .as_str()
        .is_some_and(|name| name.starts_with("claude-"))
}

/// What Gemini should find beside each stored call: its own signature, or the placeholder on the first call of each step Claude made in the task that began at `start`.
fn beside_calls(records: &[Value], start: u64) -> Vec<Option<String>> {
    let (mut by_claude, mut is_first) = (false, false);
    let mut beside = Vec::new();
    for record in records {
        if record["type"] == "messageStarted" {
            (by_claude, is_first) = (is_claudes(&record["model"]), true);
        }
        if record["type"] != "toolCall" {
            continue;
        }
        let own = record["provider"]["thoughtSignature"].as_str();
        let is_due = by_claude && is_first && seq(record) > start;
        beside.push(if by_claude {
            is_due.then(|| PLACEHOLDER.to_owned())
        } else {
            own.map(str::to_owned)
        });
        is_first = false;
    }
    beside
}

/// The marks of each entry a request made after these records should hold; results of earlier tasks may be shortened.
fn told(records: &[Value], start: u64) -> Vec<String> {
    let mut all = Vec::new();
    for record in records {
        let holder = match record["type"].as_str() {
            Some("userMessage") => &record["spans"],
            Some("partEnd") => &record["text"],
            Some("toolResult") if seq(record) > start => &record["modelCopy"],
            _ => continue,
        };
        all.extend(marks(&holder.to_string()));
    }
    all
}

fn old_results(records: &[Value], start: u64) -> HashSet<String> {
    let old = records
        .iter()
        .filter(|record| record["type"] == "toolResult" && seq(record) <= start);
    old.flat_map(|record| marks(&record["modelCopy"].to_string()))
        .collect()
}

/// Claude's reasoning in these records since `start`.
fn reasoned(records: &[Value], start: u64) -> Vec<String> {
    let since = records.iter().filter(|record| seq(record) > start);
    let parts = since.filter(|record| record["type"] == "partEnd");
    parts
        .filter_map(|part| cl::seal(&part["provider"]["claude"]).map(str::to_owned))
        .collect()
}

fn leaks(body: &Value, words: &[&str]) -> Result<(), String> {
    let text = body.to_string();
    let leaked = words.iter().find(|word| text.contains(**word));
    leaked.map_or(Ok(()), |word| Err(format!("{word} went over: {text}")))
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: &T, want: &T) -> Result<(), String> {
    if got == want {
        return Ok(());
    }
    Err(format!("{what}\n  got  {got:?}\n  want {want:?}"))
}

/// ONCE: every call has one result.
fn once(records: &[Value]) -> Result<(), String> {
    let ids = |kind: &str| {
        let of_kind = records.iter().filter(|record| record["type"] == kind);
        let ids = of_kind.map(|record| record["callId"].to_string());
        let mut ids: Vec<String> = ids.collect();
        ids.sort();
        ids
    };
    same("each call's result", &ids("toolResult"), &ids("toolCall"))
}

/// What was looked at so far in one chat.
#[derive(Default)]
pub struct Sound {
    bodies: usize,
    requests: usize,
    refused: usize,
    /// The marks of answered requests, which no later decline takes back.
    accepted: HashSet<String>,
    /// The marks Claude may be told of with a short text only.
    declined: HashSet<String>,
    /// The tasks of which Claude refused some reasoning.
    without: HashSet<String>,
}

impl Sound {
    /// Looks at nothing sent until now.
    pub fn since(rig: &Rig) -> Self {
        Self {
            bodies: rig.bodies().len(),
            requests: rig.gm.requests().len(),
            refused: rig.cl.refused().len(),
            ..Self::default()
        }
    }

    /// Looks at what was sent since the last time, by one run; Claude may have refused `most` of it for its reasoning. Gives how many it refused.
    pub fn look(&mut self, rig: &Rig, chat: &Chat, most: usize) -> Result<usize, String> {
        let records: Vec<Value> = rig.records(chat).into_iter().map(Value::Object).collect();
        let last_task = rig
            .history(chat)
            .last_task()
            .map(|task| task.task_id.clone());
        let task = last_task.ok_or("no task")?;
        let start = start_of(&records, &task);
        let bodies = rig.bodies().split_off(self.bodies);
        let requests = rig.gm.requests().split_off(self.requests);
        self.bodies += bodies.len();
        self.requests += requests.len();
        let refused = self.refusals(rig, most)?;
        if refused > 0 {
            self.without.insert(task.clone());
        }
        for record in &records {
            if record.to_string().contains(PLACEHOLDER) {
                return Err(format!("the placeholder is stored: {record}"));
            }
        }
        for body in &bodies {
            leaks(body, &GEMINIS)?;
        }
        let beside = beside_calls(&records, start);
        for request in &requests {
            leaks(request, &CLAUDES)?;
            if request.get("cacheControl").is_some() {
                return Err(format!("a chat without cache writes: {request}"));
            }
            if let Some(why) = refusal(request) {
                return Err(format!("Gemini refuses: {why}\n{request}"));
            }
            let got = signatures(request);
            let want = beside.get(..got.len()).unwrap_or_default().to_vec();
            same("beside the calls", &got, &want)?;
        }
        once(&records)?;
        if !bodies.is_empty() || !requests.is_empty() {
            let last = (bodies.last(), requests.last());
            self.story(&records, start, last, !self.without.contains(&task))?;
        }
        Ok(refused)
    }

    fn refusals(&mut self, rig: &Rig, most: usize) -> Result<usize, String> {
        let all = rig.cl.refused();
        let new = &all[self.refused..];
        if new.len() > most || new.iter().any(|why| !why.contains(BOUND)) {
            return Err(format!("Claude refused, and may {most} times: {new:?}"));
        }
        self.refused = all.len();
        Ok(new.len())
    }

    /// The newest request holds all that the records before it tell.
    fn story(
        &mut self,
        records: &[Value],
        start: u64,
        (body, request): (Option<&Value>, Option<&Value>),
        has_all_reasoning: bool,
    ) -> Result<(), String> {
        let started = |record: &Value| record["type"] == "messageStarted";
        let at = records.iter().rposition(started).ok_or("no message")?;
        let (before, after) = records.split_at(at);
        let by_claude = is_claudes(&after[0]["model"]);
        let sent = if by_claude { body } else { request };
        let sent = sent.ok_or_else(|| format!("nothing went to {}", after[0]["model"]))?;
        let entries = &sent[if by_claude { "messages" } else { "contents" }];
        let old = old_results(before, start);
        let mut got = marks(&entries.to_string());
        got.retain(|mark| !old.contains(mark));
        let mut want = told(before, start);
        let ended = after.iter().find(|r| r["type"] == "messageEnded");
        let reason = ended.and_then(|ended| ended["finishReason"].as_str());
        if reason == Some("declined") {
            let new = got.iter().filter(|mark| !self.accepted.contains(*mark));
            self.declined.extend(new.cloned());
        } else if matches!(reason, Some("end_turn" | "tool_use" | "STOP")) {
            self.accepted.extend(got.iter().cloned());
        }
        if by_claude {
            want.retain(|mark| got.contains(mark) || !self.declined.contains(mark));
        }
        same("what was said and done", &got, &want)?;
        if by_claude && has_all_reasoning {
            same(
                "the task's reasoning",
                &seals(sent),
                &reasoned(before, start),
            )?;
        }
        Ok(())
    }
}
