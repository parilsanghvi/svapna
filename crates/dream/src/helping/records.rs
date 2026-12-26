//! The ledger's lines that the numbers are made from, read without a lock and without a repair (V2.5 D8 SH1).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::SystemTime;

use svapna_memory::{Date, NodeId, Scope};
use svapna_store::{Clock, ProjectId, parse_rfc3339};

use crate::change::{Event, Label, UNKNOWN};
use crate::error::DreamError;
#[cfg(feature = "test-support")]
use crate::files::Seams;
use crate::files::{Disk, Folders};
use crate::ledger::Ledger;

/// One ended task.
#[derive(Debug, Clone)]
pub(super) struct Task {
    pub(super) id: String,
    pub(super) started: SystemTime,
    /// The local day it started.
    pub(super) day: Date,
    /// When a dream first saw that it had ended.
    pub(super) seen: Option<SystemTime>,
    /// Its final label, with the step in which it came.
    pub(super) label: Option<(Label, usize)>,
    pub(super) had: Option<Had>,
    /// The step in which it became known.
    pub(super) since: usize,
}

/// What the line about a labelled task says.
#[derive(Debug, Clone)]
pub(super) struct Had {
    pub(super) gate: bool,
    pub(super) unread: bool,
    /// How many of the dreams were in its memory; none when nobody can say.
    pub(super) dreams: Option<usize>,
    pub(super) memories: BTreeSet<NodeId>,
    pub(super) calls: Option<u64>,
    pub(super) model: String,
    pub(super) prompt: u64,
    pub(super) thinking: Option<String>,
}

/// One run that changed memory.
#[derive(Debug, Clone)]
pub(super) struct Dream {
    pub(super) run: String,
    pub(super) at: String,
    pub(super) time: SystemTime,
    pub(super) day: Date,
    pub(super) logic: u64,
    pub(super) promoted: BTreeMap<Scope, BTreeSet<NodeId>>,
    pub(super) since: usize,
}

/// One change by the user.
#[derive(Debug, Clone)]
pub(super) struct UserChange {
    pub(super) time: SystemTime,
    pub(super) day: Date,
    pub(super) scopes: BTreeSet<Scope>,
    pub(super) since: usize,
}

/// Everything the numbers need, by project and in the order things happened.
#[derive(Debug, Clone, Default)]
pub struct Records {
    /// Each project's tasks in the order they started.
    pub(super) tasks: BTreeMap<ProjectId, Vec<Task>>,
    pub(super) days: BTreeMap<ProjectId, BTreeSet<Date>>,
    pub(super) dreams: Vec<Dream>,
    pub(super) changes: Vec<UserChange>,
    /// The time of each step; the lines of one time were written together.
    pub(super) steps: Vec<SystemTime>,
    pub(super) labels: usize,
}

/// Whether a change in `scope` counts for the project.
pub(super) fn touches(scope: &Scope, project: &ProjectId) -> bool {
    match scope {
        Scope::User => true,
        Scope::Project(own) => own == project,
    }
}

impl Dream {
    pub(super) fn promoted_in(&self, project: &ProjectId) -> bool {
        self.promoted.keys().any(|scope| touches(scope, project))
    }
}

impl Records {
    /// Every project with a task or with something promoted in it.
    pub(super) fn projects(&self) -> BTreeSet<&ProjectId> {
        let scopes = self.dreams.iter().flat_map(|dream| dream.promoted.keys());
        let promoted = scopes.filter_map(|scope| match scope {
            Scope::User => None,
            Scope::Project(project) => Some(project),
        });
        self.tasks.keys().chain(promoted).collect()
    }

    /// Reads the ledger of a svapna home as it is now.
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn read(home: PathBuf, clock: &dyn Clock) -> Result<Self, DreamError> {
        let disk = Disk {
            home,
            #[cfg(feature = "test-support")]
            seams: Seams::default(),
        };
        Self::of(&disk, clock)
    }

    /// As [`Records::read`], with a test's seams (test-only).
    /// # Errors
    /// As for [`Records::read`].
    #[cfg(feature = "test-support")]
    pub fn read_with(home: PathBuf, clock: &dyn Clock, seams: Seams) -> Result<Self, DreamError> {
        Self::of(&Disk { home, seams }, clock)
    }

    fn of(disk: &Disk, clock: &dyn Clock) -> Result<Self, DreamError> {
        let mut reading = Reading {
            clock,
            records: Self::default(),
            places: BTreeMap::new(),
            runs: BTreeMap::new(),
            waits: Vec::new(),
            unplaced: BTreeMap::new(),
        };
        Ledger::each(&Folders::new(disk), |key, at, event| {
            reading.line(&key, &at, event);
        })?;
        Ok(reading.end())
    }
}

struct Reading<'a> {
    clock: &'a dyn Clock,
    records: Records,
    /// Each task's project.
    places: BTreeMap<String, (ProjectId, Task)>,
    runs: BTreeMap<String, usize>,
    /// The runs that tasks name.
    waits: Vec<(String, Option<String>)>,
    /// The labels whose task isn't known yet.
    unplaced: BTreeMap<String, (Label, usize)>,
}

impl Reading<'_> {
    fn day(&self, at: SystemTime) -> Option<Date> {
        Date::parse(&self.clock.local_day(at))
    }

    fn task(&mut self, project: &ProjectId, id: &str, started: &str) -> Option<&mut Task> {
        let since = self.records.steps.len().saturating_sub(1);
        if !self.places.contains_key(id) {
            let started = parse_rfc3339(started)?;
            let task = Task {
                id: id.to_owned(),
                started,
                day: self.day(started)?,
                seen: None,
                label: None,
                had: None,
                since,
            };
            self.places.insert(id.to_owned(), (project.clone(), task));
        }
        self.places.get_mut(id).map(|(_, task)| task)
    }

    fn line(&mut self, key: &str, at: &str, event: Event) {
        let Some(time) = parse_rfc3339(at) else {
            return;
        };
        if self.records.steps.last() != Some(&time) {
            self.records.steps.push(time);
        }
        let step = self.records.steps.len() - 1;
        match event {
            Event::Seen {
                project,
                task,
                started,
                ..
            } => {
                if let Some(task) = self.task(&project, &task, &started) {
                    task.seen.get_or_insert(time);
                }
            }
            Event::Label { task, label, .. } => {
                self.records.labels += 1;
                self.label(task, label, step);
            }
            Event::TaskMemory {
                project,
                task: id,
                started,
                gate,
                unread,
                dream,
                shown,
                opened,
                declared,
                model_calls,
                model,
                prompt,
                thinking,
            } => {
                let memories = shown.into_iter().chain(opened).chain(declared);
                let had = Had {
                    gate,
                    unread,
                    dreams: Some(0),
                    memories: memories.collect(),
                    calls: model_calls,
                    model,
                    prompt,
                    thinking,
                };
                if let Some(task) = self.task(&project, &id, &started) {
                    task.had = Some(had);
                    self.waits.push((id, dream));
                }
            }
            Event::Day { project, day } => {
                self.records.days.entry(project).or_default().insert(day);
            }
            Event::Dreamed { logic, scopes, .. } => {
                let Some(day) = self.day(time) else {
                    return;
                };
                let run = key.split_once(':').map_or(key, |(_, run)| run).to_owned();
                let promoted = scopes
                    .into_iter()
                    .map(|(scope, lists)| (scope, lists.promoted.0));
                let promoted = promoted.filter(|(_, ids)| !ids.is_empty()).collect();
                self.runs.insert(run.clone(), self.records.dreams.len());
                self.records.dreams.push(Dream {
                    run,
                    at: at.to_owned(),
                    time,
                    day,
                    logic,
                    promoted,
                    since: step,
                });
            }
            Event::UserChanged { time, scopes } => {
                let time = parse_rfc3339(&time);
                if let Some((time, day)) = time.and_then(|time| Some((time, self.day(time)?))) {
                    self.records.changes.push(UserChange {
                        time,
                        day,
                        scopes,
                        since: step,
                    });
                }
            }
            _ => {}
        }
    }

    /// Keeps a label whose task isn't known yet; one from before the lines about tasks were written stays unplaced.
    fn label(&mut self, task: String, label: Label, step: usize) {
        if let Some((_, task)) = self.places.get_mut(&task) {
            task.label.get_or_insert((label, step));
        } else {
            self.unplaced.insert(task, (label, step));
        }
    }

    fn end(self) -> Records {
        let mut records = self.records;
        let mut places = self.places;
        let mut unplaced = self.unplaced;
        for (task, dream) in self.waits {
            let dreams = match dream.as_deref() {
                None => Some(0),
                Some(UNKNOWN) => None,
                Some(run) => self.runs.get(run).map(|at| at + 1),
            };
            let had = places
                .get_mut(&task)
                .and_then(|(_, task)| task.had.as_mut());
            if let Some(had) = had {
                had.dreams = dreams;
            }
        }
        for (id, (project, mut task)) in places {
            if task.label.is_none() {
                task.label = unplaced.remove(&id);
            }
            records.tasks.entry(project).or_default().push(task);
        }
        for tasks in records.tasks.values_mut() {
            tasks.sort_by(|a, b| (a.started, &a.id).cmp(&(b.started, &b.id)));
        }
        records
    }
}
