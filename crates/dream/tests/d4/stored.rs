//! REC: the same turns written through the store's own functions, and read back by the code under test.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_dream::reading::Chat;
use svapna_dream::{CorrectedBy, Evidence, Facts, Label, LedgerState, SeenTask};
use svapna_store::{ChatId, rfc3339_utc};

use crate::lab::{MARK, day};
use crate::nodes::PA;
use crate::rec::{NOW, Pc, STARTED, after_record, end_record, prj, tk};
use crate::talk::*;

/// A message's own id.
fn message_id(seq: u64) -> String {
    tk(usize::try_from(seq).expect("small") + 5_000)
}

fn shown(seen: Seen) -> Value {
    json!({ "state": "ready", "commit": "c", "shown": { "user": [], "project": seen.shown }, "cut": false, "offered": true })
}

/// How a task's end is recorded, so that D2 gives it this label.
fn end_of(ended: &Ended) -> (&'static str, String) {
    let how = match ended.label {
        Label::Discarded => "discarded",
        Label::Failed => "user",
        Label::Abandoned => "abandoned",
        _ => "agent",
    };
    let failed = usize::try_from(ended.failed).expect("small");
    let failed_runs = ["F "].repeat(failed).concat();
    let passed_runs = ["P "].repeat(ended.runs - failed).concat();
    // A task has failed when no run passed after the one that didn't.
    if ended.label == Label::Failed {
        (how, passed_runs + &failed_runs)
    } else {
        (how, failed_runs + &passed_runs)
    }
}

/// Where a script is written, when there is more than one on a PC.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub project: &'static str,
    /// The number of its first task, from 0.
    pub first: usize,
    /// How many seconds later than usual it was said.
    pub late: u64,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            project: PA,
            first: 0,
            late: 0,
        }
    }
}

/// Stands in a raw record for the id of the task it is in.
pub const THIS: &str = "this task";

impl Script {
    /// The agent says it is done, with a `finish_task` call.
    pub fn done(self) -> Self {
        self.raw(json!({ "type": "toolCall", "messageId": tk(8_001), "partIndex": 0, "callId": tk(8_002), "name": "finish_task", "args": { "summary": MARK } }))
    }

    /// The task's checks begin to run.
    pub fn gate(self) -> Self {
        self.raw(json!({ "type": "gateStarted", "taskId": THIS, "run": 1, "startedAt": STARTED }))
    }

    /// Writes the turns to a new chat of PA.
    pub fn write(&self, pc: &Pc) -> ChatId {
        self.write_at(pc, Place::default())
    }

    pub fn write_at(&self, pc: &Pc, place: Place) -> ChatId {
        let chat = pc.chat(place.project);
        self.go_on(pc, &chat, 0, place);
        chat
    }

    /// Writes the turns after `known` to a chat that holds those up to it.
    pub fn go_on(&self, pc: &Pc, chat: &ChatId, known: u64, place: Place) {
        let mut opened = 0;
        for (seq, task, turn) in self.walk() {
            if seq <= known {
                opened = task.map_or(opened, |task| task + 1);
                continue;
            }
            let now = rfc3339_utc(at(seq + place.late));
            let id = task.map_or_default(|task| task_id(place.first + task));
            let seen = task.and_then(|task| self.seen.get(&task)).copied();
            let record = match turn {
                Turn::User(spans) => {
                    let own = |(origin, text): &(String, String)| json!({ "text": text, "origin": origin });
                    json!({ "type": "userMessage", "messageId": message_id(seq), "author": "user", "spans": spans.iter().map(own).collect::<Vec<_>>() })
                }
                Turn::Agent(text) => {
                    json!({ "type": "partEnd", "messageId": message_id(seq), "partIndex": 0, "text": text })
                }
                Turn::Stop => {
                    json!({ "type": "taskState", "taskId": id, "state": "stopped", "reason": "repeatedToolFailure" })
                }
                Turn::Close(_) => json!({ "type": "taskFinished", "taskId": id }),
                Turn::Raw(record) => {
                    let mut record = record.clone();
                    if record["taskId"] == THIS {
                        record["taskId"] = json!(id);
                    }
                    record
                }
            };
            assert_eq!(pc.append(chat, &now, record), seq, "one record a turn");
            if task.is_some_and(|task| task == opened) {
                opened += 1;
                let start = shown(seen.unwrap_or_default());
                pc.record(chat, json!({ "taskId": id, "startedAt": now, "requestSeq": seq, "systemPromptVersion": 4, "model": "a-model", "memory": start }));
            }
            if let Turn::Close(ended) = turn {
                close(pc, chat, &id, &now, seq, ended, seen.unwrap_or_default());
            }
        }
    }

    /// The chat as the code under test reads it, with D2's labels and tonight's look into git.
    pub fn read(&self, pc: &Pc, chat: &ChatId) -> Option<Chat> {
        let mut state = LedgerState::default();
        let mut evidence = Evidence::default();
        for (_, task, turn) in self.walk() {
            let (Some(task), Turn::Close(ended)) = (task, turn) else {
                continue;
            };
            if ended.undone {
                evidence.undone.push((task_id(task), CorrectedBy::Undone));
            } else if ended.label == Label::Corrected {
                let seen = SeenTask {
                    project: prj(PA),
                    started: STARTED.to_owned(),
                    ended: day("2026-12-14"),
                    corrections: BTreeSet::from([CorrectedBy::Words]),
                };
                state.tasks.insert(task_id(task), seen);
            }
        }
        pc.clock.set(NOW);
        let store = pc.reopened();
        let facts = Facts::read(&store, &state, &*pc.clock).expect("the facts");
        let known = facts.chats.iter().find(|known| known.chat == *chat);
        let known = known.expect("a chat that D2 knows");
        Chat::read(&store, known, (&state, &facts, &evidence), &*pc.clock).expect("the store")
    }

    /// A case on the chat as it was stored.
    pub fn stored(self, pc: &Pc) -> Case {
        let id = self.write(pc);
        let chat = self.read(pc, &id).expect("a chat as svapna writes it");
        Case::with_chat(self, chat)
    }
}

fn close(pc: &Pc, chat: &ChatId, id: &str, now: &str, seq: u64, ended: &Ended, seen: Seen) {
    for (command, times) in &ended.failing {
        for _ in 0..*times {
            pc.log(chat, json!({ "type": "toolCall", "taskId": id, "callId": tk(8_004), "name": "run_shell", "args": { "command": command }, "outcome": "ok", "fullResult": MARK, "startedAt": now, "durationMs": 5, "shell": "bash", "exitCode": 1, "timedOut": false, "stopped": false, "leftoversStopped": false }));
        }
    }
    let (how, runs) = end_of(ended);
    let mut record = end_record(id, now, how, &runs, seq);
    let file = |n: usize| json!({ "path": format!("{MARK}-{n}.ts"), "status": "modified" });
    record["files"] = (0..ended.files).map(file).collect();
    let entry = |id: &&str| json!({ "id": id, "at": now });
    let mut memory = shown(seen);
    memory["opened"] = seen.opened.iter().map(entry).collect();
    memory["declared"] = seen.declared.iter().map(entry).collect();
    record["memory"] = memory;
    pc.record(chat, record);
    if ended.kept {
        pc.record(chat, after_record("K", &[id], now));
    }
}
