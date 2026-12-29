//! The open run: beginning it, its paid answers, and dropping it (D1 R).

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_store::{ChatId, RunId, parse_rfc3339, rfc3339_utc};

use crate::DreamState;
use crate::change::is_key;
use crate::desk::{Desk, Permit};
use crate::error::DreamError;
use crate::files::{Dir, Folders};
use crate::folder::{EndReason, Ended, META, Meta, RunFolder, Stage, Trigger, write_meta};
use crate::night::SPEND;
use crate::note::Cost;
use crate::recover::SHORT_WALK;
use crate::text::Text;

/// How often a new id is drawn before giving up.
const DRAWS: usize = 8;

/// Which of a run's two trace files (R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trace {
    /// What reading the chats gave.
    Observations,
    /// What the debates gave.
    Debates,
}

impl Trace {
    pub(crate) const ALL: [Self; 2] = [Self::Observations, Self::Debates];

    pub(crate) const fn file(self) -> &'static str {
        match self {
            Self::Observations => "observations.jsonl",
            Self::Debates => "debates.jsonl",
        }
    }
}

/// One trace line after its `v` (R4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Answer {
    pub(crate) key: String,
    pub(crate) chats: Vec<String>,
    #[serde(flatten)]
    pub(crate) fields: Map<String, Value>,
}

impl Answer {
    /// A line that says no more than its key.
    pub(crate) fn bare(key: String) -> Self {
        Self {
            key,
            chats: Vec::new(),
            fields: Map::new(),
        }
    }
}

#[derive(Serialize)]
struct AnswerLine<'a> {
    v: u64,
    #[serde(flatten)]
    answer: &'a Answer,
}

/// The first answer under each key.
type Answers = HashMap<String, Map<String, Value>>;

/// The open run, in the hands of the one caller that works on it; dropping the handle leaves the run open.
pub struct Run {
    pub(crate) permit: Permit,
    pub(crate) id: RunId,
    started_at: SystemTime,
    resumed: bool,
    answers: Mutex<HashMap<Trace, Answers>>,
}

impl DreamState {
    /// The open run, or a new one (R1).
    /// # Errors
    /// `Busy` while another caller has the run, `Unapplied`, `Memory` unless memory is `ok`, `Unavailable` or `Io`.
    pub fn begin(&self, trigger: Trigger) -> Result<Run, DreamError> {
        let permit = Permit::take(&self.shared)?;
        let (id, started_at, resumed) = self.shared.call("begin", |desk| {
            desk.settled()?;
            desk.memory_ok()?;
            desk.catch_up(SHORT_WALK)?;
            let held = desk.held()?;
            let open = held.runs.iter().rev();
            let open = open
                .filter(|(_, folder)| folder.stage == Stage::Open)
                .map(|(run, _)| run.clone())
                .next();
            let resumed = open.is_some();
            let id = match open {
                Some(id) => id,
                None => desk.make_run(trigger)?,
            };
            let meta = desk.held()?.runs.get(&id);
            let meta = meta.and_then(|folder| folder.meta.as_ref());
            let started_at = meta.and_then(|meta| parse_rfc3339(&meta.started_at));
            let started_at = started_at.unwrap_or_else(|| desk.time());
            tracing::info!(run = %id, resumed, "a dream run began");
            Ok((id, started_at, resumed))
        })?;
        Ok(Run {
            permit,
            id,
            started_at,
            resumed,
            answers: Mutex::default(),
        })
    }
}

impl Desk<'_> {
    /// Deletes what cut `begin`s left (R3).
    pub(crate) fn clear_cut(&mut self) -> Result<(), DreamError> {
        while let Some(run) = self.held()?.cut.last().cloned() {
            self.folders
                .sweep(&Dir::Run(run.clone()), |name| name == META)?;
            self.folders.remove_empty(&run)?;
            self.held()?.cut.pop();
        }
        Ok(())
    }

    fn make_run(&mut self, trigger: Trigger) -> Result<RunId, DreamError> {
        self.clear_cut()?;
        let now = self.time();
        self.folders.make(&Dir::Runs)?;
        for _ in 0..DRAWS {
            let id = self
                .shared
                .disk
                .new_run_id(now)
                .map_err(|_| DreamError::io(&Dir::Runs.path(&self.shared.disk.home)))?;
            let dir = Dir::Run(id.clone());
            if self.folders.hold(&dir)? {
                continue;
            }
            self.folders.make(&dir)?;
            let meta = Meta {
                run: id.clone(),
                trigger,
                started_at: rfc3339_utc(now),
                ended: None,
            };
            write_meta(&self.folders, &meta)?;
            let folder = RunFolder {
                stage: Stage::Open,
                meta: Some(meta),
                leftover: false,
                temps: false,
            };
            self.held()?.runs.insert(id.clone(), folder);
            self.publish();
            return Ok(id);
        }
        Err(DreamError::io(&Dir::Runs.path(&self.shared.disk.home)))
    }

    /// Looks at the run's folder again: another call may have finished or reopened it (C8).
    pub(crate) fn still_open(&mut self, run: &RunId) -> Result<Meta, DreamError> {
        self.held()?;
        let damaged = || DreamError::damaged(&self.folders.path(&Dir::Run(run.clone()), META));
        let folder = RunFolder::look(&self.folders, run)?.ok_or_else(damaged)?;
        match folder.stage {
            Stage::Open => folder.meta.ok_or_else(damaged),
            Stage::InDoubt(_) => Err(DreamError::Unapplied {
                run: Some(run.clone()),
            }),
            Stage::Done(_) | Stage::Dropped(_) => Err(DreamError::Ended),
        }
    }

    /// Ends a run without anything having happened (R2).
    pub(crate) fn end_run(&mut self, mut meta: Meta, why: EndReason) -> Result<(), DreamError> {
        let ended = Ended {
            at: self.now(),
            why,
        };
        meta.ended = Some(ended.clone());
        write_meta(&self.folders, &meta)?;
        let held = self.held()?;
        if let Some(folder) = held.runs.get_mut(&meta.run) {
            folder.stage = Stage::Dropped(ended);
            folder.meta = Some(meta.clone());
        }
        self.publish();
        tracing::info!(run = %meta.run, ?why, "a dream run ended with nothing changed");
        Ok(())
    }
}

/// Gives `visit` each answer of a trace (R4).
pub(crate) fn read_answers(
    folders: &Folders<'_>,
    run: &RunId,
    trace: Trace,
    mut visit: impl FnMut(Answer),
) -> Result<(), DreamError> {
    let dir = Dir::Run(run.clone());
    let path = folders.path(&dir, trace.file());
    folders.lines(&dir, trace.file(), (0, 0), |mut line| {
        line.record.remove("v");
        let answer: Answer = serde_json::from_value(Value::Object(line.record))
            .map_err(|_| DreamError::damaged_at(&path, Some(line.number)))?;
        visit(answer);
        Ok(())
    })?;
    Ok(())
}

impl Run {
    /// Its id.
    #[must_use]
    pub fn id(&self) -> &RunId {
        &self.id
    }

    /// When it began (D6 S5).
    #[must_use]
    pub fn started_at(&self) -> SystemTime {
        self.started_at
    }

    /// Whether it began earlier, so that some of its answers may be stored already (R1).
    #[must_use]
    pub fn resumed(&self) -> bool {
        self.resumed
    }

    /// Stores one whole answer, on disk when this returns; `chats` are the chats it rests on (R4).
    /// # Errors
    /// `InvalidChange`, `TooLarge`, `ChatGone`, `Ended`, `Unapplied`, `Unavailable` or `Io`.
    pub fn append(
        &self,
        trace: Trace,
        key: &str,
        chats: &[ChatId],
        fields: Map<String, Value>,
    ) -> Result<(), DreamError> {
        let refuse = |detail: &str| {
            Err(DreamError::InvalidChange {
                detail: detail.to_owned(),
            })
        };
        if !is_key(key) {
            return refuse("an answer's key isn't in a key's form");
        }
        if ["v", "key", "chats"]
            .iter()
            .any(|n| fields.contains_key(*n))
        {
            return refuse("an answer has a field of the line's own");
        }
        let answer = Answer {
            key: key.to_owned(),
            chats: chats.iter().map(Text::text).collect(),
            fields,
        };
        self.with_answers("append", trace, |desk, answers| {
            if desk.shared.is_marked(chats) {
                return Err(DreamError::ChatGone);
            }
            let line = AnswerLine {
                v: 1,
                answer: &answer,
            };
            let bytes = serde_json::to_vec(&line).unwrap_or_default();
            if serde_json::from_slice::<Value>(&bytes).is_err() {
                return refuse("an answer is nested too deep to be read again");
            }
            let now = desk.time();
            desk.folders
                .append(&Dir::Run(self.id.clone()), trace.file(), &[line], now)?;
            answers
                .entry(answer.key.clone())
                .or_insert_with(|| answer.fields.clone());
            Ok(())
        })
    }

    /// The first answer stored under `key` (R4).
    /// # Errors
    /// `Ended`, `Unapplied`, `Unavailable` or `Io`.
    pub fn stored(
        &self,
        trace: Trace,
        key: &str,
    ) -> Result<Option<Map<String, Value>>, DreamError> {
        self.with_answers("stored", trace, |_, answers| Ok(answers.get(key).cloned()))
    }

    /// The next free number for a line of spending in this run (D6 B5).
    pub(crate) fn next_spend(&self) -> Result<u64, DreamError> {
        self.with_answers("stored", Trace::Debates, |_, answers| {
            let used = answers.keys().filter_map(|key| {
                let number = key.strip_prefix(SPEND)?;
                number.trim_end_matches(":done").parse::<u64>().ok()
            });
            Ok(used.max().map_or(1, |last| last.saturating_add(1)))
        })
    }

    /// What the run's calls cost so far, by model (D10a NO2).
    /// # Errors
    /// `Ended`, `Unapplied`, `Unavailable` or `Io`.
    pub fn cost(&self) -> Result<Vec<Cost>, DreamError> {
        self.with_answers("stored", Trace::Debates, |_, answers| {
            let mut models: BTreeMap<&str, Cost> = BTreeMap::new();
            for (key, line) in answers.iter() {
                let is_done = key.starts_with(SPEND) && key.ends_with(":done");
                let Some(model) = line.get("model").and_then(Value::as_str) else {
                    continue;
                };
                if !is_done {
                    continue;
                }
                let tokens = |name: &str| line.get(name).and_then(Value::as_u64).unwrap_or(0);
                let is_standard = line.get("tier").and_then(Value::as_str) == Some("standard");
                let cost = models.entry(model).or_insert_with(|| Cost {
                    model: model.to_owned(),
                    input: 0,
                    output: 0,
                    standard: 0,
                });
                cost.input = cost.input.saturating_add(tokens("input"));
                cost.output = cost.output.saturating_add(tokens("output"));
                cost.standard += u64::from(is_standard);
            }
            Ok(models.into_values().collect())
        })
    }

    fn with_answers<T>(
        &self,
        what: &'static str,
        trace: Trace,
        f: impl FnOnce(&mut Desk<'_>, &mut Answers) -> Result<T, DreamError>,
    ) -> Result<T, DreamError> {
        self.permit.0.call(what, |desk| {
            desk.still_open(&self.id)?;
            let mut all = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
            let answers = match all.entry(trace) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(place) => {
                    let mut answers = Answers::new();
                    read_answers(&desk.folders, &self.id, trace, |answer| {
                        answers.entry(answer.key).or_insert(answer.fields);
                    })?;
                    place.insert(answers)
                }
            };
            f(desk, answers)
        })
    }

    /// Ends the run without anything having happened; its answers stay until they are trimmed (R2).
    /// # Errors
    /// `Ended`, `Unapplied`, `Unavailable` or `Io`.
    pub fn drop_run(&self, why: EndReason) -> Result<(), DreamError> {
        self.permit.0.call("drop", |desk| {
            let meta = desk.still_open(&self.id)?;
            desk.end_run(meta, why)
        })
    }
}

const _: fn() = || {
    fn shared<T: Send + Sync>() {}
    shared::<Run>();
    shared::<Arc<DreamState>>();
};
