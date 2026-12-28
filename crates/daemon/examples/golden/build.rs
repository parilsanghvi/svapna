//! A made-up task as the records svapna writes of it (V2.5 D11 CH2).

use std::time::Duration;

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use svapna_agent::memory::{Shown, StartMemory, StartState};
use svapna_agent::records::record_body;
use svapna_agent::task_record;
use svapna_protocol::ChatEvent;

use crate::set::{Chat, End, Task, Turn, Words, hex};

/// The model the made-up tasks ran on.
const MODEL: &str = "gemini-helium";
/// The version of the instructions they had.
const PROMPT: u32 = 9;
/// The time between two records.
const TICK: Duration = Duration::from_secs(2);

/// One thing to be stored, or done, for a task.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A record of `messages.jsonl`, with the name of the message in the set.
    Message(Option<String>, Map<String, Value>),
    /// The record that opens the task in `tasks.jsonl`; it lacks the `seq` of the first message.
    Open(Map<String, Value>),
    /// A record of `log.jsonl`.
    Log(Map<String, Value>),
    /// The end: the message, and the record of `tasks.jsonl`, which lacks the message's `seq`.
    Close(Map<String, Value>, Map<String, Value>),
    /// The user sends `/remember`, with the name of the message in the set.
    Remember(Option<String>, String),
}

/// An id that looks like svapna's own and is the same in every run; ids made later sort after those made before.
pub fn id_of(at_ms: u64, what: &str) -> String {
    let hash = hex(&Sha256::digest(what.as_bytes()));
    let time = format!("{at_ms:012x}");
    format!(
        "{}-{}-7{}-8{}-{}",
        &time[..8],
        &time[8..],
        &hash[..3],
        &hash[3..6],
        &hash[6..18]
    )
}

/// A commit's id, the same in every run.
fn commit_of(what: &str) -> String {
    hex(&Sha256::digest(what.as_bytes()))[..40].to_owned()
}

fn map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// The task's steps, each [`TICK`] after the one before; `live` is memory's commit when it starts.
pub struct Scribe<'a> {
    chat: &'a str,
    task: String,
    at_ms: u64,
    made: u32,
    steps: Vec<Step>,
    call: Option<String>,
}

/// How long a step takes on the set's clock.
pub const fn tick() -> Duration {
    TICK
}

/// The steps of the `n`th task of a chat, which starts `at_ms` after 1970.
/// # Errors
/// What of it svapna couldn't have written.
pub fn steps(
    (chat, n): (&Chat, usize),
    at_ms: u64,
    live: &str,
    is_users: &dyn Fn(&str) -> bool,
) -> Result<(String, Vec<Step>), String> {
    let task = &chat.tasks[n];
    let id = id_of(at_ms + 1, &format!("{} task {n}", chat.id));
    let mut scribe = Scribe {
        chat: &chat.id,
        task: id.clone(),
        at_ms,
        made: 0,
        steps: Vec::new(),
        call: None,
    };
    let memory = memory_of(task, live, is_users);
    scribe.write(task, &memory)?;
    Ok((id, scribe.steps))
}

fn memory_of(task: &Task, live: &str, is_users: &dyn Fn(&str) -> bool) -> StartMemory {
    let (user, project) = task.shown.iter().cloned().partition(|id| is_users(id));
    StartMemory {
        state: StartState::Ok,
        reason: None,
        commit: Some(live.to_owned()),
        shown: Shown { user, project },
        cut: false,
        offered: true,
    }
}

impl Scribe<'_> {
    fn id(&mut self, what: &str) -> String {
        self.made += 1;
        let name = format!("{} {} {what} {}", self.chat, self.task, self.made);
        id_of(self.at_ms + u64::from(self.made), &name)
    }

    /// Stores an event, which must be one that svapna knows, with the fields only the file has.
    fn event(&mut self, name: Option<&String>, event: Value, more: Value) -> Result<(), String> {
        let known: ChatEvent = serde_json::from_value(event)
            .map_err(|error| format!("{}: a record svapna doesn't know: {error}", self.chat))?;
        let body = record_body(&known, map(more));
        self.steps.push(Step::Message(name.cloned(), body));
        Ok(())
    }

    fn write(&mut self, task: &Task, memory: &StartMemory) -> Result<(), String> {
        let mut turns = task.turns.iter().peekable();
        let first = turns.next().ok_or("a task without a turn")?;
        self.user(first)?;
        let mut opened = task_record(&self.task, "", 0, PROMPT, MODEL);
        opened.insert("configState".to_owned(), json!("ok"));
        opened.insert("memory".to_owned(), json!(memory));
        let start = commit_of(&format!("{} start", self.task));
        opened.insert("startCommit".to_owned(), json!(start));
        self.steps.push(Step::Open(opened));
        let running = json!({ "type": "taskState", "taskId": self.task, "state": "running" });
        self.event(None, running, json!({}))?;
        let mut card = None;
        while let Some(turn) = turns.next() {
            if let Some(command) = &turn.card {
                card = Some((command, turn));
                let is_next = turns.peek().and_then(|next| next.run.as_ref()) == Some(command);
                if is_next {
                    continue;
                }
                let (command, asked) = card.take().ok_or("no card")?;
                self.shell(command, None, Some(asked), turn)?;
                continue;
            }
            match turn {
                Turn { user: Some(_), .. } => self.user(turn)?,
                Turn {
                    agent: Some(text), ..
                } => self.agent(turn.id.as_ref(), text)?,
                Turn {
                    run: Some(command), ..
                } => {
                    let asked = card.take().map(|(_, asked)| asked);
                    self.shell(command, turn.exit, asked, turn)?;
                }
                Turn {
                    read: Some(path), ..
                } => self.read(path, turn.output.as_deref().unwrap_or_default())?,
                Turn {
                    opened: Some(id), ..
                } => self.open_memory(id)?,
                Turn {
                    remember: Some(words),
                    ..
                } => {
                    let step = Step::Remember(turn.id.clone(), words.clone());
                    self.steps.push(step);
                }
                _ => return Err(format!("{}: a turn that says nothing", self.chat)),
            }
        }
        self.end(&task.end, memory, &start)
    }

    fn user(&mut self, turn: &Turn) -> Result<(), String> {
        let words = turn
            .user
            .as_ref()
            .ok_or("a task that the user didn't start")?;
        let span = |words: &Words| json!({ "text": words.text(), "origin": words.origin() });
        let spans: Vec<Value> = words.iter().map(span).collect();
        let id = self.id("user");
        let event = json!({ "type": "userMessage", "messageId": id, "spans": spans });
        self.event(turn.id.as_ref(), event, json!({ "author": "user" }))
    }

    /// A message of the model's around what it holds.
    fn message(
        &mut self,
        fill: impl FnOnce(&mut Self, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let id = self.id("model");
        let start = json!({ "type": "messageStarted", "messageId": id, "role": "model" });
        self.event(None, start, json!({}))?;
        fill(self, &id)?;
        let end = json!({ "type": "messageEnded", "messageId": id, "finishReason": "STOP" });
        self.event(None, end, json!({}))
    }

    fn agent(&mut self, name: Option<&String>, text: &str) -> Result<(), String> {
        self.message(|own, id| {
            let end = json!({ "type": "partEnd", "messageId": id, "partIndex": 0 });
            own.event(name, end, json!({ "text": text }))
        })
    }

    /// The model asks for a tool; the call's id.
    fn call(&mut self, tool: &str, args: &Value) -> Result<String, String> {
        let call = format!("call_{}", self.id("call"));
        self.message(|own, id| {
            let event = json!({
                "type": "toolCall", "messageId": id, "partIndex": 0, "callId": call,
                "name": tool, "args": args,
            });
            own.event(None, event, json!({}))
        })?;
        Ok(call)
    }

    fn result(
        &mut self,
        (call, tool): (&str, &str),
        is_ok: bool,
        display: &str,
        (output, more): (&str, Value),
    ) -> Result<(), String> {
        let outcome = if is_ok { "ok" } else { "error" };
        let event = json!({
            "type": "toolResult", "callId": call, "name": tool, "outcome": outcome,
            "display": display,
        });
        let mut stored = map(more);
        let copy = json!({ "type": outcome, "output": output });
        stored.insert("modelCopy".to_owned(), copy);
        self.event(None, event, Value::Object(stored))
    }

    /// A command, with the card before it when there was one; no exit code for one that never ran.
    fn shell(
        &mut self,
        command: &str,
        exit: Option<i32>,
        asked: Option<&Turn>,
        turn: &Turn,
    ) -> Result<(), String> {
        const TOOL: &str = "run_shell";
        let args = json!({ "command": command });
        let call = self.call(TOOL, &args)?;
        if let Some(asked) = asked {
            let ask = self.id("ask");
            let answer = match asked.answer.as_deref() {
                Some("allow") => "allowOnce",
                Some("allowForTask") => "allowForTask",
                Some("deny") => "deny",
                _ => return Err(format!("{}: a card without an answer", self.chat)),
            };
            let event = json!({
                "type": "permissionAsked", "askId": ask, "callId": call, "tool": TOOL,
                "summary": command, "reasons": ["defaultAsk"], "alwaysAllow": null,
                "offers": ["allowOnce", "allowForTask", "deny"],
            });
            self.event(asked.id.as_ref(), event, json!({}))?;
            let answered = json!({ "type": "permissionAnswered", "askId": ask, "answer": answer });
            self.event(None, answered, json!({}))?;
        }
        let Some(exit) = exit else {
            let text = "The user didn't allow this command.";
            return self.result(
                (&call, TOOL),
                false,
                &format!("denied {command}"),
                (text, json!({})),
            );
        };
        let output = turn.output.as_deref().unwrap_or_default();
        let is_ok = exit == 0;
        self.steps.push(Step::Log(map(json!({
            "type": "toolCall", "taskId": self.task, "callId": call, "name": TOOL, "args": args,
            "outcome": if is_ok { "ok" } else { "error" }, "fullResult": output,
            "startedAt": "", "durationMs": 900, "shell": "bash", "exitCode": exit,
            "timedOut": false, "stopped": false, "leftoversStopped": false,
        }))));
        let display = format!("ran {command} (exit {exit}, 0.9 s)");
        let text = format!("{output}\n[exit code {exit}, 0.9 s]");
        // A command that the set names is cited by its call.
        self.name_last_call(turn.id.as_ref());
        self.result((&call, TOOL), is_ok, &display, (&text, json!({})))
    }

    fn name_last_call(&mut self, name: Option<&String>) {
        let Some(name) = name else {
            return;
        };
        let calls = self.steps.iter_mut().rev().find_map(|step| match step {
            Step::Message(own, body) if body.get("type") == Some(&json!("toolCall")) => Some(own),
            _ => None,
        });
        if let Some(own) = calls {
            *own = Some(name.clone());
        }
    }

    fn read(&mut self, path: &str, output: &str) -> Result<(), String> {
        let call = self.call("read_file", &json!({ "path": path }))?;
        let lines = output.lines().count();
        let display = format!("read {path} ({lines} lines)");
        self.result((&call, "read_file"), true, &display, (output, json!({})))
    }

    fn open_memory(&mut self, id: &str) -> Result<(), String> {
        let call = self.call("memory_open", &json!({ "id": id }))?;
        let field = json!({ "memory": { "opened": id, "listed": [], "model": MODEL } });
        self.result((&call, "memory_open"), true, "opened a memory", ("", field))
    }

    fn end(&mut self, end: &End, memory: &StartMemory, start: &str) -> Result<(), String> {
        if end.discarded {
            return self.discard(start);
        }
        let by = match end.by.as_deref() {
            Some(by @ ("agent" | "user")) => by,
            None if end.abandoned => "user",
            _ => return Err(format!("{}: a task nobody ended", self.chat)),
        };
        if by == "agent" {
            self.call = Some(self.finish_call()?);
        }
        let mut runs = Vec::new();
        for (n, how) in end.checks.iter().enumerate() {
            let is_last = n + 1 == end.checks.len();
            let call = match self.call.take() {
                Some(call) => call,
                None => self.finish_call()?,
            };
            runs.push(self.gate(n + 1, how, &call)?);
            if by == "agent" && is_last {
                self.call = Some(call);
            } else {
                let output = "The project's checks failed.";
                self.result(
                    (&call, "finish_task"),
                    false,
                    "the checks failed",
                    (output, json!({})),
                )?;
                if by == "agent" {
                    self.call = Some(self.finish_call()?);
                }
            }
        }
        self.close(end, by, memory, start, &runs)
    }

    fn finish_call(&mut self) -> Result<String, String> {
        self.call("finish_task", &json!({ "summary": "The work is done." }))
    }

    /// One run of the project's checks, as the task's record keeps it.
    fn gate(&mut self, n: usize, how: &str, call: &str) -> Result<Value, String> {
        let is_passed = match how {
            "passed" => true,
            "failed" => false,
            _ => return Err(format!("{}: a check that {how}", self.chat)),
        };
        let started =
            json!({ "type": "gateStarted", "taskId": self.task, "run": n, "callId": call });
        self.event(None, started, json!({}))?;
        let check = json!({ "name": "tests", "result": how, "durationMs": 4000 });
        let layers = json!([{ "layer": "tests", "state": how, "checks": [check] }]);
        let mut finished = json!({
            "type": "gateFinished", "taskId": self.task, "run": n, "result": how, "layers": layers,
        });
        if !is_passed {
            finished["failed"] = json!({ "layer": "tests", "name": "tests" });
        }
        self.event(None, finished, json!({}))?;
        Ok(json!({ "run": n, "result": how, "startedAt": "", "layers": layers }))
    }

    fn close(
        &mut self,
        end: &End,
        by: &str,
        memory: &StartMemory,
        start: &str,
        runs: &[Value],
    ) -> Result<(), String> {
        let closed_as = if end.abandoned { "abandoned" } else { "done" };
        let files: Vec<Value> = end
            .files
            .iter()
            .map(|path| json!({ "path": path, "status": "modified" }))
            .collect();
        let commit = (!files.is_empty()).then(|| commit_of(&format!("{} end", self.task)));
        let failed = end.checks.iter().filter(|how| *how == "failed").count();
        let gate = if runs.is_empty() {
            json!({ "ran": false, "surface": { "flag": "none", "raisesFloor": false, "causes": [] } })
        } else {
            json!({
                "ran": true, "runs": runs, "failedRuns": failed, "allowance": 2,
                "changedByChecks": [], "testFilesAtStart": true, "cardAnswers": [],
                "surface": { "flag": "none", "raisesFloor": false, "causes": [] },
            })
        };
        let used = |ids: &[String]| -> Vec<Value> {
            let own = |id: &String| {
                json!({
                    "id": id, "scope": "project", "inRoot": true, "opened": false,
                    "at": "", "model": MODEL,
                })
            };
            ids.iter().map(own).collect()
        };
        let mut remembered = map(json!(memory));
        remembered.extend(map(json!({
            "listed": [], "opened": [], "declared": used(&end.declared), "refused": [],
        })));
        let event = json!({
            "type": "taskFinished", "taskId": self.task, "by": by, "closedAs": closed_as,
            "commit": commit, "filesChanged": files.len(), "flags": [],
            "checks": if runs.is_empty() { "noneRan" } else { "ran" },
        });
        let mirror = json!({
            "type": "finished", "taskId": self.task, "at": "", "by": by, "closedAs": closed_as,
            "startCommit": start, "commit": commit, "patchId": commit, "files": files,
            "skipped": [], "flags": [], "gate": gate, "memory": remembered,
            "summary": "The work is done.",
        });
        self.last(event, mirror)?;
        if let Some(call) = self.call.take() {
            let output = "Task finished.";
            let display = "finished the task";
            self.result((&call, "finish_task"), true, display, (output, json!({})))?;
        }
        let state = json!({ "type": "taskState", "taskId": self.task, "state": "finished" });
        self.event(None, state, json!({}))
    }

    fn discard(&mut self, start: &str) -> Result<(), String> {
        let event = json!({
            "type": "taskDiscarded", "taskId": self.task, "filesDiscarded": 0, "flags": [],
        });
        let mirror = json!({
            "type": "discarded", "taskId": self.task, "at": "", "by": "user",
            "startCommit": start, "files": [], "flags": [],
        });
        self.last(event, mirror)
    }

    fn last(&mut self, event: Value, mirror: Value) -> Result<(), String> {
        self.event(None, event, json!({}))?;
        let Some(Step::Message(_, body)) = self.steps.pop() else {
            return Err("no last record".to_owned());
        };
        self.steps.push(Step::Close(body, map(mirror)));
        Ok(())
    }
}
