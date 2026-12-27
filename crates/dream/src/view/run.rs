//! `dream.run`: one night in full (V2.5 D10a SM1).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use svapna_memory::{Date, DeleteReason, NodeFile, NodeId, Record, Scope, TreeView as _};
use svapna_protocol::{
    DreamLearning, DreamLearningNow, DreamOutcome, DreamRunParams, DreamRunResult,
};
use svapna_store::{RunId, parse_rfc3339};

use super::learnings::{self, NO_REASON, Told, ended};
use super::{MOST, Refused, View, fitting, kind_word, scope_word};
use crate::bench::file_kind;
use crate::change::{BenchState, Event, Touched};
use crate::debate::holds_secret;
use crate::files::Dir;
use crate::ledger::Ledger;
use crate::night::{TRACE_DAYS, days_between};
use crate::note::{GoneWhy, Note, What};
use crate::run::{Trace, read_answers};
use crate::{DreamError, RunSummary};

/// The most bytes that a night's lines take in the answer.
const LINE_BYTES: usize = 1024 * 1024;

/// What the ledger says of a night and of what it touched.
#[derive(Default)]
struct Written {
    touched: BTreeMap<Scope, Touched>,
    /// The run that put each memory on the bench as a new one.
    benched_by: BTreeMap<NodeId, RunId>,
    /// The day it went there.
    since: BTreeMap<NodeId, Date>,
    /// The files of what is gone by now.
    files: BTreeMap<NodeId, NodeFile>,
}

/// What a night did with one memory or candidate, and why.
type Did = (DreamOutcome, Option<String>);

impl View<'_> {
    /// `dream.run`.
    /// # Errors
    /// [`Refused`], `UnknownRun` for one that isn't over too.
    pub fn run(&self, params: &DreamRunParams) -> Result<DreamRunResult, Refused> {
        let id = RunId::parse(&params.run).map_err(|_| Refused::InvalidParams)?;
        let runs = self.dreams.ended()?;
        let run = runs.iter().find(|run| run.run == id);
        let run = run.ok_or(Refused::UnknownRun)?;
        let note = self.note_of(run);
        let trimmed = self.is_trimmed(run);
        let (lines, learnings) = if trimmed {
            (Vec::new(), Vec::new())
        } else {
            (self.lines(&id)?, self.learnings(&id, note.as_ref())?)
        };
        let (learnings, left) = fitting(learnings, |one| {
            let shown = [&one.title, &one.summary, &one.open_when, &one.body];
            let argued = [&one.supporting, &one.against];
            learnings::size(shown.into_iter().chain(argued), &one.sources)
        });
        Ok(DreamRunResult {
            run: id.to_string(),
            at: self.ledger().committed_at(run).to_owned(),
            commit: self.commit(),
            note: note.as_ref().and_then(|note| self.note(run, note)),
            lines,
            learnings,
            trimmed,
            left,
        })
    }

    /// Whether the run is so old that its lines are gone or about to go (D1 R7).
    pub(super) fn is_trimmed(&self, run: &RunSummary) -> bool {
        let clock = &*self.dreams.shared.clock;
        let ended = parse_rfc3339(&run.ended_at);
        ended.is_some_and(|ended| days_between(clock, ended, clock.now()) >= TRACE_DAYS)
    }

    /// The first lines of what the night's calls gave; one that holds a secret now, or for which there is no room, has only its key and its chats.
    fn lines(&self, run: &RunId) -> Result<Vec<Value>, DreamError> {
        let mut lines = Vec::new();
        let read = self.dreams.look(|now| {
            let read = Trace::ALL.into_iter().try_for_each(|trace| {
                read_answers(now.folders, run, trace, |answer| {
                    if lines.len() < MOST {
                        lines.extend(serde_json::to_value(answer).ok());
                    }
                })
            });
            now.folders.let_go(&Dir::Run(run.clone()));
            read
        })?;
        if let Err(error) = read {
            tracing::warn!(%run, %error, "a run's lines can't all be read");
        }
        let mut room = LINE_BYTES;
        for line in &mut lines {
            let size = line.to_string().len();
            let is_shown = size <= room && !self.is_secret(line);
            if is_shown {
                room -= size;
            } else if let Value::Object(fields) = line {
                fields.retain(|name, _| name == "key" || name == "chats");
            }
        }
        Ok(lines)
    }

    fn is_secret(&self, line: &Value) -> bool {
        let Some(values) = self.lens.values else {
            return true;
        };
        let mut texts = Vec::new();
        gather(line, &mut texts);
        holds_secret(texts, values)
    }

    /// What the night made of each thing, by what the ledger, its note and its debates say.
    fn learnings(
        &self,
        run: &RunId,
        note: Option<&Note>,
    ) -> Result<Vec<DreamLearning>, DreamError> {
        let written = self.written(run)?;
        let mut told = self.debates(run)?;
        let mut all = Vec::new();
        let mut older: BTreeMap<RunId, BTreeMap<NodeId, Told>> = BTreeMap::new();
        for (scope, touched) in &written.touched {
            for id in &touched.promoted.0 {
                let debated = written.benched_by.get(id).filter(|by| *by != run);
                let told = match debated {
                    Some(by) if !older.contains_key(by) => {
                        let told = self.debates(by)?;
                        older.entry(by.clone()).or_insert(told).remove(id)
                    }
                    Some(by) => older.get_mut(by).and_then(|told| told.remove(id)),
                    None => told.remove(id),
                };
                let did = (DreamOutcome::Live, Some(NO_REASON.to_owned()));
                all.extend(self.learning(id, Some(scope), did, told, &written));
            }
            for id in &touched.benched.0 {
                let asks = note.is_some_and(|note| {
                    let mut needs = note.needs_you.iter();
                    needs.any(|need| need.what == What::Accept && need.ids.contains(id))
                });
                let outcome = if asks {
                    DreamOutcome::NeedsYou
                } else {
                    DreamOutcome::Benched
                };
                let did = (outcome, Some(NO_REASON.to_owned()));
                let told = told.remove(id);
                all.extend(self.learning(id, Some(scope), did, told, &written));
            }
            for id in &touched.hidden.0 {
                let did = (DreamOutcome::Hidden, word(GoneWhy::Hidden));
                all.extend(self.learning(id, Some(scope), did, None, &written));
            }
        }
        let deleted = written.touched.iter().flat_map(|(scope, touched)| {
            let ids = touched.deleted.0.iter();
            ids.map(move |id| (scope, id))
        });
        for (scope, id) in deleted {
            let did = self.why_gone(id, note);
            let one = self.learning(id, Some(scope), did, None, &written);
            all.extend(one.map(|mut one| {
                let file = written.files.get(id);
                if let Some(file) = file.filter(|_| one.now == DreamLearningNow::Deleted) {
                    one.sources = self.of_file(file);
                }
                one
            }));
        }
        for (id, told) in told {
            let verdict = told.verdict.as_ref();
            let Some((outcome, reason)) = verdict.map(|(verdict, reason)| ended(verdict, reason))
            else {
                continue;
            };
            let did = (outcome, Some(reason));
            all.extend(self.learning(&id, None, did, Some(told), &written));
        }
        Ok(all)
    }

    /// One entry; none for something that is gone and of which nobody can say any more what it was about.
    fn learning(
        &self,
        id: &NodeId,
        scope: Option<&Scope>,
        (outcome, reason): Did,
        told: Option<Told>,
        written: &Written,
    ) -> Option<DreamLearning> {
        let now = self.now(id);
        let told = told.unwrap_or_default();
        let text = told.written.as_ref();
        let kind = now.kind.or_else(|| {
            let file = written.files.get(id).map(|file| file.kind);
            file.or_else(|| Some(file_kind(text?.kind))).map(kind_word)
        });
        let title = now.title.or_else(|| {
            let is_known = self.shelf().is_some() && now.kind.is_none();
            text.filter(|_| is_known)
                .and_then(|text| self.text(&text.title))
        });
        let since = self.known(id).and_then(|known| known.bench.as_ref());
        let since = since.filter(|bench| bench.state == BenchState::Probation);
        let day = written.since.get(id).or(since.map(|bench| &bench.since));
        Some(DreamLearning {
            id: id.to_string(),
            now: now.is,
            outcome,
            reason,
            title,
            kind: kind?,
            scope: scope_word(now.scope.as_ref().or(scope)?),
            day: day.map(|day| day.as_str().to_owned()),
            held: now.held,
            days_left: now.days_left,
            summary: now.summary,
            open_when: now.open_when,
            body: now.body,
            sources: now.sources,
            supporting: self.argument(told.supporting.as_ref()),
            against: self.argument(told.against.as_ref()),
        })
    }

    /// Why a memory was deleted, by the night's note, or else by its tombstone.
    fn why_gone(&self, id: &NodeId, note: Option<&Note>) -> Did {
        let mut gone = note.into_iter().flat_map(|note| &note.gone);
        if let Some(gone) = gone.find(|gone| gone.id == *id) {
            let outcome = match gone.why {
                GoneWhy::Faded | GoneWhy::Stale => DreamOutcome::Deleted,
                _ => DreamOutcome::Dropped,
            };
            return (outcome, word(gone.why));
        }
        let buried = self.shelf().and_then(|files| files.buried(id));
        let is_dropped =
            buried.is_some_and(|(_, tombstone)| tombstone.reason.contains(&DeleteReason::Dropped));
        if is_dropped {
            (DreamOutcome::Dropped, None)
        } else {
            (DreamOutcome::Deleted, None)
        }
    }

    /// Goes through the ledger once for the night.
    fn written(&self, run: &RunId) -> Result<Written, DreamError> {
        let mut found = Written::default();
        let own = format!("dreamed:{run}");
        self.dreams.look(|now| {
            Ledger::each(now.folders, |key, _, event| match event {
                Event::Dreamed { scopes, .. } => {
                    let by = key
                        .split_once(':')
                        .and_then(|(_, by)| RunId::parse(by).ok());
                    if let Some(by) = by.filter(|by| by <= run) {
                        let ids = scopes.values().flat_map(|touched| &touched.benched.0);
                        let ids = ids.map(|id| (id.clone(), by.clone()));
                        found.benched_by.extend(ids);
                    }
                    if key == own {
                        found.touched = scopes;
                    }
                }
                Event::Bench {
                    node,
                    state: BenchState::Probation,
                    since,
                    ..
                } => {
                    found.since.insert(node, since);
                }
                _ => {}
            })
        })??;
        found.files = self.files(run, &found.touched)?;
        Ok(found)
    }

    /// The files, as the night's commit left or found them, of what it touched and is gone by now; none when memory can't show them any more.
    fn files(
        &self,
        run: &RunId,
        touched: &BTreeMap<Scope, Touched>,
    ) -> Result<BTreeMap<NodeId, NodeFile>, DreamError> {
        let mut files = BTreeMap::new();
        let ids = touched.values().flat_map(|touched| {
            let all = [&touched.promoted, &touched.benched, &touched.hidden];
            all.into_iter()
                .chain([&touched.deleted])
                .flat_map(|ids| &ids.0)
        });
        let is_gone = |id: &&NodeId| self.shelf().is_some_and(|files| files.find(id).is_none());
        let ids: BTreeSet<&NodeId> = ids.filter(is_gone).collect();
        let Some((reader, head)) = self.lens.memory.filter(|_| !ids.is_empty()) else {
            return Ok(files);
        };
        let commit = reader.commit_of(run, head, self.lens.deadline)?;
        let Some((after, before)) = commit.and_then(|commit| Some((commit.id, commit.before?)))
        else {
            return Ok(files);
        };
        for commit in [before, after] {
            let tree = reader.tree_view(commit, self.lens.deadline)?;
            for path in tree.files().keys().filter(|path| ids.contains(path.id())) {
                if let Some(Record::Node(node)) = tree.record(path)? {
                    files.insert(path.id().clone(), node);
                }
            }
        }
        Ok(files)
    }
}

/// A word of the note as it is written there.
fn word(why: GoneWhy) -> Option<String> {
    let word = serde_json::to_value(why).ok()?;
    word.as_str().map(str::to_owned)
}

/// Every text in a value.
fn gather<'a>(value: &'a Value, into: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => into.push(text),
        Value::Array(all) => all.iter().for_each(|one| gather(one, into)),
        Value::Object(fields) => gather_fields(fields, into),
        _ => {}
    }
}

fn gather_fields<'a>(fields: &'a Map<String, Value>, into: &mut Vec<&'a str>) {
    for (name, value) in fields {
        into.push(name);
        gather(value, into);
    }
}
