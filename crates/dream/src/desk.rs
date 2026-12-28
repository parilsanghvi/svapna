//! The locks, what is held in memory, and the one apply that commits, recovery and `change` share (D1 C1, C2, C5).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::SystemTime;

use svapna_memory::{
    CommitId, MemoryError, MemoryRepo, MemoryStatus, NodeId, StateName, UnavailableReason,
};
use svapna_store::{Clock, RunId, rfc3339_utc};

use crate::change::{Change, ItemStore};
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Disk, Folders, Stamp, Step, versioned};
use crate::folder::{APPLIED, Applied, EndReason, RESULT, RunFolder, Stage};
use crate::items::{Place, Plan, file_name, load_items, plan, scope_of};
use crate::ledger::Ledger;
use crate::purge::Marks;
use crate::run::{Trace, read_answers};
use crate::state::State;
use crate::{RunEnd, RunSummary, Status};

/// Everything read from disk, as svapna left it.
#[derive(Default)]
pub(crate) struct Held {
    pub(crate) ledger: Ledger,
    pub(crate) state: Arc<State>,
    stamps: HashMap<Place, Stamp>,
    pub(crate) runs: BTreeMap<RunId, RunFolder>,
    /// Folders a cut `begin` left (R3).
    pub(crate) cut: Vec<RunId>,
    /// The time of a fresh start whose line isn't written yet (SF2).
    pub(crate) owed: Option<SystemTime>,
    /// Memory's commit up to which everything that follows from the user's commits is done (D10a SM5).
    pub(crate) followed: Option<CommitId>,
}

impl Held {
    /// Nothing yet, and the line of the fresh start at `time` still to be written (SF2).
    pub(crate) fn owing(time: SystemTime) -> Self {
        Self {
            owed: Some(time),
            ..Self::default()
        }
    }

    fn load(folders: &Folders<'_>) -> Result<Self, DreamError> {
        let (ledger, ledger_state) = Ledger::load(folders)?;
        let mut held = Self {
            ledger,
            ..Self::default()
        };
        let mut state = State {
            ledger: ledger_state,
            ..State::default()
        };
        for store in [ItemStore::Candidates, ItemStore::Pending] {
            for scope in folders
                .list(&Dir::Items(store))?
                .iter()
                .filter_map(|name| scope_of(name))
            {
                let place = (store, scope);
                if let Some((items, stamp)) = load_items(folders, &place)? {
                    state.items_mut(store).insert(place.1.clone(), items);
                    held.stamps.insert(place, stamp);
                }
            }
        }
        for name in folders.list(&Dir::Runs)? {
            let Ok(run) = RunId::parse(&name) else {
                continue;
            };
            match RunFolder::look(folders, &run)? {
                Some(folder) => {
                    held.runs.insert(run.clone(), folder);
                }
                None => held.cut.push(run.clone()),
            }
            folders.let_go(&Dir::Run(run));
        }
        if state.ledger.fresh.is_none() {
            held.owed = folders.newest_set_aside()?;
        }
        held.check_unfinished(folders, &state)?;
        held.state = Arc::new(state);
        Ok(held)
    }

    /// Reads what an unfinished run will need, so that damage there leaves a way out too (SF1).
    fn check_unfinished(&mut self, folders: &Folders<'_>, state: &State) -> Result<(), DreamError> {
        let mut state = state.clone();
        for (run, folder) in &self.runs {
            if let Stage::InDoubt(outcome) = &folder.stage {
                self.ledger.know_keys(folders)?;
                let changes = outcome.changes.clone();
                let plan = plan(
                    folders,
                    &self.ledger,
                    &state,
                    changes,
                    (run.as_str(), &outcome.at),
                );
                state = plan.map_err(|error| bad_result(folders, run, error))?.state;
            } else if folder.stage != Stage::Open {
                continue;
            }
            for trace in Trace::ALL {
                read_answers(folders, run, trace, |_| {})?;
            }
            folders.let_go(&Dir::Run(run.clone()));
        }
        Ok(())
    }

    /// The oldest run in doubt (X6).
    pub(crate) fn in_doubt(&self) -> Option<&RunId> {
        self.runs
            .iter()
            .find(|(_, folder)| matches!(folder.stage, Stage::InDoubt(_)))
            .map(|(run, _)| run)
    }

    pub(crate) fn set_stage(&mut self, run: &RunId, stage: Stage) {
        if let Some(folder) = self.runs.get_mut(run) {
            folder.stage = stage;
        }
    }

    fn status(&self) -> Status {
        if self.owed.is_some() {
            return Status::InDoubt { run: None };
        }
        match self.in_doubt() {
            Some(run) => Status::InDoubt {
                run: Some(run.clone()),
            },
            None => Status::Ready,
        }
    }

    fn summaries(&self) -> Vec<RunSummary> {
        self.runs
            .iter()
            .filter_map(|(run, folder)| {
                let (ended_at, end) = match &folder.stage {
                    Stage::Done(at) => (at.clone(), RunEnd::Applied),
                    Stage::Dropped(ended) => {
                        let end = match ended.why {
                            EndReason::Empty => RunEnd::Empty,
                            EndReason::Cancelled => RunEnd::Cancelled,
                        };
                        (ended.at.clone(), end)
                    }
                    Stage::InDoubt(_) | Stage::Open => return None,
                };
                let meta = folder.meta.as_ref();
                Some(RunSummary {
                    run: run.clone(),
                    trigger: meta.map(|meta| meta.trigger),
                    started_at: meta.map(|meta| meta.started_at.clone()),
                    ended_at,
                    end,
                })
            })
            .collect()
    }

    /// The run that `begin` would go on with, and when it began.
    fn open(&self) -> Option<(RunId, String)> {
        let mut open = self.runs.iter().rev();
        let (run, folder) = open.find(|(_, folder)| folder.stage == Stage::Open)?;
        let meta = folder.meta.as_ref()?;
        Some((run.clone(), meta.started_at.clone()))
    }
}

/// What a read gets without waiting for anyone (C1).
#[derive(Clone)]
pub(crate) struct Published {
    pub(crate) status: Status,
    state: Arc<State>,
    pub(crate) runs: Arc<Vec<RunSummary>>,
    pub(crate) open: Option<(RunId, String)>,
}

impl Published {
    pub(crate) fn state(&self) -> Result<Arc<State>, DreamError> {
        match &self.status {
            Status::Unavailable {
                reason: Reason::Io { path },
            } => Err(DreamError::Io { path: path.clone() }),
            Status::Unavailable { reason } => Err(DreamError::Unavailable {
                reason: reason.clone(),
            }),
            _ => Ok(Arc::clone(&self.state)),
        }
    }
}

/// What every handle on one home shares.
pub(crate) struct Shared {
    pub(crate) disk: Disk,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) memory: Arc<MemoryRepo>,
    /// The run lock (C1).
    running: AtomicBool,
    /// The state lock (C1).
    held: Mutex<Option<Held>>,
    published: RwLock<Option<Published>>,
    /// The waiting items that a commit of the user's took away, until that is written; no other lock is taken while it is held (D10a SM5).
    hidden: Mutex<BTreeSet<NodeId>>,
    /// The deleted chats of which something still has to go; no other lock is taken while it is held (D10a CD4).
    pub(crate) marks: Mutex<Marks>,
    /// Whether the user's commits from before the start were looked at.
    has_followed: AtomicBool,
}

/// The run lock while one caller has it.
pub(crate) struct Permit(pub(crate) Arc<Shared>);

impl Permit {
    pub(crate) fn take(shared: &Arc<Shared>) -> Result<Self, DreamError> {
        if shared.running.swap(true, Ordering::AcqRel) {
            tracing::info!("another caller works on the dream run");
            return Err(DreamError::Busy);
        }
        Ok(Self(Arc::clone(shared)))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Release);
    }
}

impl Shared {
    pub(crate) fn new(disk: Disk, clock: Arc<dyn Clock>, memory: Arc<MemoryRepo>) -> Self {
        Self {
            disk,
            clock,
            memory,
            running: AtomicBool::new(false),
            held: Mutex::new(None),
            published: RwLock::new(None),
            hidden: Mutex::default(),
            marks: Mutex::default(),
            has_followed: AtomicBool::new(false),
        }
    }

    fn hidden(&self) -> MutexGuard<'_, BTreeSet<NodeId>> {
        self.hidden.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hides waiting items; gives those that weren't hidden yet.
    pub(crate) fn hide(&self, items: &[NodeId]) -> Vec<NodeId> {
        let mut hidden = self.hidden();
        let new = items.iter().filter(|id| hidden.insert((*id).clone()));
        new.cloned().collect()
    }

    pub(crate) fn show(&self, items: &[NodeId]) {
        self.hidden().retain(|id| !items.contains(id));
    }

    pub(crate) fn is_hidden(&self, item: &NodeId) -> bool {
        self.hidden().contains(item) || self.is_ticked(item)
    }

    /// Everything that follows from the user's commits is in dream state.
    pub(crate) fn set_followed(&self) {
        self.hidden().clear();
        self.has_followed.store(true, Ordering::Release);
    }

    pub(crate) fn has_followed(&self) -> bool {
        self.has_followed.load(Ordering::Acquire)
    }

    /// Does one thing under the state lock; a refusal gets its one line here.
    pub(crate) fn call<T>(
        &self,
        what: &'static str,
        f: impl FnOnce(&mut Desk<'_>) -> Result<T, DreamError>,
    ) -> Result<T, DreamError> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        self.call_with(held, what, f)
    }

    /// As [`Shared::call`], unless another call has the state lock.
    pub(crate) fn call_if_free(&self, f: impl FnOnce(&mut Desk<'_>) -> Result<(), DreamError>) {
        if let Ok(held) = self.held.try_lock() {
            // A failure has its line already, and the next call tries again.
            let _ = self.call_with(held, "follow", f);
        }
    }

    fn call_with<T>(
        &self,
        held: MutexGuard<'_, Option<Held>>,
        what: &'static str,
        f: impl FnOnce(&mut Desk<'_>) -> Result<T, DreamError>,
    ) -> Result<T, DreamError> {
        let mut desk = self.desk(held);
        let done = f(&mut desk);
        if let Err(error) = &done {
            tracing::warn!(what, %error, "a dream-state call was refused");
            if error.reason().is_some() && desk.held.is_some() {
                *desk.held = None;
                let _ = desk.held();
            }
        }
        done
    }

    fn desk<'a>(&'a self, held: MutexGuard<'a, Option<Held>>) -> Desk<'a> {
        Desk {
            shared: self,
            folders: Folders::new(&self.disk),
            held,
        }
    }

    /// What is published; the first look, and one at an unavailable state, reads the disk.
    pub(crate) fn glance(&self) -> Published {
        let seen = self.published();
        let guard = match &seen {
            Some(Published {
                status: Status::Unavailable { .. },
                ..
            }) => self.held.try_lock().ok(),
            Some(_) => None,
            None => Some(self.held.lock().unwrap_or_else(PoisonError::into_inner)),
        };
        if let Some(guard) = guard {
            let _ = self.desk(guard).held();
        }
        self.published().or(seen).unwrap_or_else(|| Published {
            status: Status::Ready,
            state: Arc::default(),
            runs: Arc::default(),
            open: None,
        })
    }

    fn published(&self) -> Option<Published> {
        self.published
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn publish(&self, new: Published) {
        *self
            .published
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(new);
    }
}

/// One call's view of dream state, under the state lock.
pub(crate) struct Desk<'a> {
    pub(crate) shared: &'a Shared,
    pub(crate) folders: Folders<'a>,
    pub(crate) held: MutexGuard<'a, Option<Held>>,
}

impl Desk<'_> {
    /// What is held, read from disk when nothing is.
    pub(crate) fn held(&mut self) -> Result<&mut Held, DreamError> {
        if self.held.is_none() {
            match Held::load(&self.folders) {
                Ok(held) => *self.held = Some(held),
                Err(error) => {
                    if let Some(reason) = error.reason() {
                        self.shared.publish(Published {
                            status: Status::Unavailable { reason },
                            state: Arc::default(),
                            runs: Arc::default(),
                            open: None,
                        });
                    }
                    return Err(error);
                }
            }
            self.publish();
        }
        Ok(self.held.get_or_insert_default())
    }

    /// Lets every read see what is held; while a run is in doubt, reads keep the last whole state (X4).
    pub(crate) fn publish(&self) {
        let Some(held) = self.held.as_ref() else {
            return;
        };
        let status = held.status();
        let whole = match (&status, self.shared.published()) {
            (Status::InDoubt { run: Some(_) }, Some(last)) => last.state().ok(),
            _ => None,
        };
        self.shared.publish(Published {
            state: whole.unwrap_or_else(|| Arc::clone(&held.state)),
            runs: Arc::new(held.summaries()),
            open: held.open(),
            status,
        });
    }

    pub(crate) fn time(&self) -> SystemTime {
        self.shared.clock.now()
    }

    /// Now, as RFC 3339 in UTC.
    pub(crate) fn now(&self) -> String {
        rfc3339_utc(self.time())
    }

    /// Memory's trusted commit, only while memory is `ok` (S7).
    pub(crate) fn memory_ok(&self) -> Result<CommitId, DreamError> {
        trusted(&self.shared.memory.status()).map_err(DreamError::Memory)
    }

    /// What `changes` will write, checked whole before anything is written (C4 step 3).
    pub(crate) fn plan(
        &mut self,
        changes: Vec<Change>,
        (by, at): (&str, &str),
    ) -> Result<Plan, DreamError> {
        self.held()?;
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        held.ledger.check_whole(folders)?;
        if changes
            .iter()
            .any(|change| matches!(change, Change::Event { .. }))
        {
            held.ledger.know_keys(folders)?;
        }
        for change in &changes {
            let (Change::Put { store, scope, .. } | Change::Remove { store, scope, .. }) = change
            else {
                continue;
            };
            if *store == ItemStore::Pending {
                // D9 C4: while svapna runs, its own list is the truth.
                continue;
            }
            let place = (*store, scope.clone());
            let now = folders.stamp(&Dir::Items(*store), &file_name(scope))?;
            if now.as_ref() == held.stamps.get(&place) {
                continue;
            }
            let found = load_items(folders, &place)?;
            let all = Arc::make_mut(&mut held.state).items_mut(*store);
            if let Some((items, stamp)) = found {
                all.insert(scope.clone(), items);
                held.stamps.insert(place, stamp);
            } else {
                all.remove(scope);
                held.stamps.remove(&place);
            }
        }
        plan(folders, &held.ledger, &held.state, changes, (by, at))
    }

    /// Writes a plan: the ledger, the items, a run's `applied`; then what no longer counts (C5).
    pub(crate) fn carry_out(
        &mut self,
        plan: Plan,
        by: &str,
        at: &str,
        run: Option<&RunId>,
    ) -> Result<(), DreamError> {
        let now = self.time();
        self.held()?;
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        let (events, files) = (plan.events.len(), plan.files.len());
        held.ledger.append(folders, &plan.events, by, at, now)?;
        for (place, bytes) in plan.files {
            let (dir, name) = (Dir::Items(place.0), file_name(&place.1));
            match bytes {
                Some(bytes) => folders.write(&dir, &name, &bytes)?,
                None => folders.delete(&dir, &name)?,
            }
            match folders.stamp(&dir, &name)? {
                Some(stamp) => held.stamps.insert(place, stamp),
                None => held.stamps.remove(&place),
            };
        }
        if let Some(run) = run {
            let at = rfc3339_utc(now);
            let dir = Dir::Run(run.clone());
            let applied = Applied { at: at.clone() };
            let bytes = versioned(&folders.path(&dir, APPLIED), &applied)?;
            folders.write(&dir, APPLIED, &bytes)?;
            held.set_stage(run, Stage::Done(at));
        }
        held.state = Arc::new(plan.state);
        let run_id = run.map_or(by, RunId::as_str);
        tracing::info!(run = run_id, events, files, "dream state was changed");
        self.publish();
        self.shared.disk.step(&Step::Published);
        self.finish(run);
        Ok(())
    }

    /// Deletes an applied run's `result.json` and writes the snapshot; a failure of either is only logged (C5).
    fn finish(&mut self, run: Option<&RunId>) {
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        if let Some(run) = run {
            let kept = folders.delete(&Dir::Run(run.clone()), RESULT);
            if let Err(error) = &kept {
                tracing::warn!(%run, %error, "an applied run's result.json is left for later");
            }
            if let Some(folder) = held.runs.get_mut(run) {
                folder.leftover = kept.is_err();
            }
        }
        if let Err(error) = held.ledger.write_snapshot(folders, &held.state.ledger) {
            tracing::warn!(%error, "the dream ledger's snapshot isn't written");
        }
    }

    /// Leaves `run` in doubt after an apply that failed part-way; the next call reads the disk (C7).
    pub(crate) fn leave_in_doubt(&mut self, run: &RunId) -> DreamError {
        *self.held = None;
        if let Some(mut last) = self.shared.published() {
            last.status = Status::InDoubt {
                run: Some(run.clone()),
            };
            self.shared.publish(last);
        }
        DreamError::Unapplied {
            run: Some(run.clone()),
        }
    }
}

/// Changes in a `result.json` that svapna would have refused: the file is damaged.
pub(crate) fn bad_result(folders: &Folders<'_>, run: &RunId, error: DreamError) -> DreamError {
    match error {
        DreamError::InvalidChange { .. } | DreamError::TooLarge { .. } => {
            DreamError::damaged(&folders.path(&Dir::Run(run.clone()), RESULT))
        }
        error => error,
    }
}

/// Memory's trusted commit, or the error a write would give now.
pub(crate) fn trusted(status: &MemoryStatus) -> Result<CommitId, MemoryError> {
    match (status.state, status.last) {
        (StateName::Ok, Some(last)) => Ok(last),
        (StateName::Unavailable, _) => Err(MemoryError::Unavailable {
            reason: status.reason.clone().unwrap_or(UnavailableReason::IoFailed),
        }),
        (StateName::Ok | StateName::Held, last) => Err(MemoryError::Held {
            live: status.live,
            last,
        }),
    }
}
