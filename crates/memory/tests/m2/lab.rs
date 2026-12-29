//! A real `MemoryRepo` on a temp home, with a hook that lets everything in until the checker is put behind it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use svapna_memory::{
    Action, Actor, Change, CheckHook, CommitId, LiveRef, MemoryChecker, MemoryError, MemoryRepo,
    Problem, RedactionValues, RefResults, Seams, StateName, Step, TreeView, WriteInputs,
};
use svapna_store::Clock;
use svapna_store::git::modes::GuardedGit;

use crate::build::*;
use crate::h::{Change as Outside, From, Lab, NewCommit, far, put_file, real_git, remove_folder};
use crate::judge::{Values, gathered, values};
use crate::nodes::t0;

/// The paused clock.
pub struct Paused;

impl Clock for Paused {
    fn now(&self) -> SystemTime {
        t0()
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        0
    }
}

/// One call of the hook.
#[derive(Debug, Clone)]
pub struct Call {
    pub files: Vec<String>,
    /// The files listed with no record.
    pub broken: Vec<String>,
    pub has_base: bool,
    pub values: usize,
    pub has_refs: bool,
    pub action: Option<Action>,
    pub found: Vec<Problem>,
    pub took: Duration,
}

/// The hook under the repo.
#[derive(Default)]
pub struct Switch {
    checker: Mutex<Option<Arc<MemoryChecker>>>,
    calls: Mutex<Vec<Call>>,
}

impl Switch {
    /// Puts a new checker behind the hook, and gives it.
    pub fn real(&self) -> Arc<MemoryChecker> {
        let checker = Arc::new(MemoryChecker::new());
        *self.checker.lock().expect("hook") = Some(Arc::clone(&checker));
        checker
    }

    pub fn off(&self) {
        *self.checker.lock().expect("hook") = None;
    }

    /// Every call since the last time this was asked.
    pub fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *self.calls.lock().expect("calls"))
    }
}

impl CheckHook for Switch {
    fn check(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
    ) -> Vec<Problem> {
        let checker = self.checker.lock().expect("hook").clone();
        let start = Instant::now();
        let found = checker.map_or_else(Vec::new, |checker| {
            checker.check(candidate, base, values, refs, action)
        });
        let took = start.elapsed();
        let paths = candidate.files().keys();
        let fails = |path: &&svapna_memory::MemoryPath| matches!(candidate.record(path), Ok(None));
        let broken = if candidate.files().len() < 100 {
            paths
                .clone()
                .filter(fails)
                .map(|p| short(p.as_str()))
                .collect()
        } else {
            Vec::new()
        };
        self.calls.lock().expect("calls").push(Call {
            files: paths.map(|path| short(path.as_str())).collect(),
            broken,
            has_base: base.is_some(),
            values: values.iter().count(),
            has_refs: refs.is_some(),
            action,
            found: found.clone(),
            took,
        });
        found
    }
}

/// What a write and an acknowledge are given.
pub fn inputs(known: Values<'_>) -> WriteInputs {
    WriteInputs {
        values: values(known),
        refs: None,
    }
}

/// The changes that make one tree of another.
pub fn diff(old: &Files, new: &Files) -> Vec<Change> {
    let put = new
        .0
        .iter()
        .filter(|(path, bytes)| old.0.get(*path) != Some(*bytes));
    let put = put.map(|(path, bytes)| Change::Put {
        path: path.clone(),
        bytes: bytes.clone(),
    });
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    put.chain(gone.map(|path| Change::Remove { path: path.clone() }))
        .collect()
}

/// A temp svapna home with its memory open.
pub struct Home {
    repo: Option<MemoryRepo>,
    pub hook: Arc<Switch>,
    steps: Arc<Mutex<Vec<Step>>>,
    /// The state file as it was when a write had just been recorded as in flight.
    in_flight: Arc<Mutex<Vec<u8>>>,
    pub lab: Lab,
}

impl Home {
    /// An empty memory, made by the repo's own first start; the hook is off.
    pub fn new(label: &str) -> Self {
        let lab = Lab::new(label);
        remove_folder(&lab.repo());
        let mut home = Self {
            repo: None,
            hook: Arc::default(),
            steps: Arc::default(),
            in_flight: Arc::default(),
            lab,
        };
        home.restart();
        assert_eq!(home.repo().status().state, StateName::Ok);
        home
    }

    /// One whose memory is this tree, with the checker on and the start check done.
    pub fn holding(label: &str, tree: &Files) -> Self {
        let mut home = Self::new(label);
        home.write(&Files::default(), tree, &[]).expect("the seed");
        home.hook.real();
        home.restart();
        let status = home.repo().status();
        assert_eq!(status.state, StateName::Ok, "{status:?}");
        home.hook.take();
        home
    }

    pub fn repo(&self) -> &MemoryRepo {
        self.repo.as_ref().expect("an open repo")
    }

    pub fn close(&mut self) {
        self.repo = None;
    }

    /// Closes the repo and opens it again.
    pub fn restart(&mut self) {
        self.close();
        let clock: Arc<dyn Clock> = Arc::new(Paused);
        let folder = self.lab.home.clone();
        let git = GuardedGit::new(Some(real_git()), folder.clone(), Arc::clone(&clock));
        let (steps, in_flight) = (Arc::clone(&self.steps), Arc::clone(&self.in_flight));
        let state = self.state_file();
        let after = move |step| {
            steps.lock().expect("steps").push(step);
            if step == Step::PendingRecorded {
                *in_flight.lock().expect("state") = std::fs::read(&state).expect("a state file");
            }
        };
        let seams = Seams {
            after_step: Some(Arc::new(after)),
            write_timeout: None,
        };
        let hook: Arc<dyn CheckHook> = self.hook.clone();
        let repo = MemoryRepo::open_with(folder, Arc::new(git), clock, hook, |_| (), seams);
        let _ = repo.status();
        self.repo = Some(repo);
        self.steps();
    }

    pub fn state_file(&self) -> PathBuf {
        self.lab.home.join("memory.state.json")
    }

    /// The write steps done since the last time this was asked.
    pub fn steps(&self) -> Vec<Step> {
        std::mem::take(&mut *self.steps.lock().expect("steps"))
    }

    pub fn at(&self) -> CommitId {
        let trusted = self.repo().reader().trusted_commit(far());
        trusted.expect("trusted").expect("a commit")
    }

    /// The user's write that makes `new` of the trusted tree `old`.
    pub fn write(
        &self,
        old: &Files,
        new: &Files,
        known: Values<'_>,
    ) -> Result<CommitId, MemoryError> {
        self.act(old, new, known, Action::Edit)
    }

    pub fn act(
        &self,
        old: &Files,
        new: &Files,
        known: Values<'_>,
        action: Action,
    ) -> Result<CommitId, MemoryError> {
        let inputs = WriteInputs {
            values: values(known),
            refs: Some(gathered(new)),
        };
        self.repo()
            .write(&diff(old, new), self.at(), &inputs, Actor::User, action)
    }

    /// The user's edit with these results for its refs.
    pub fn write_with(
        &self,
        old: &Files,
        new: &Files,
        refs: Option<RefResults>,
    ) -> Result<CommitId, MemoryError> {
        let inputs = WriteInputs {
            values: values(&[]),
            refs,
        };
        let (changes, edit) = (diff(old, new), Action::Edit);
        self.repo()
            .write(&changes, self.at(), &inputs, Actor::User, edit)
    }

    /// Every object in the repo.
    pub fn objects(&self) -> Vec<String> {
        let args = [
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname)",
        ];
        self.lab.hg(&args).lines().map(str::to_owned).collect()
    }

    /// Puts a commit someone else made on `live`, and lets the repo see it.
    pub fn outside(&self, from: CommitId, old: &Files, new: &Files) -> CommitId {
        let changes = diff(old, new).into_iter().map(|change| match change {
            Change::Put { path, bytes } => put_file(path.as_str(), bytes),
            Change::Remove { path } => Outside::Remove(path.to_string()),
        });
        let commit = NewCommit::new(From::At(from), "outside\n", changes.collect());
        let commit = self.lab.import(&[commit])[0];
        self.lab.set_live(commit);
        let status = self.repo().recheck(None);
        assert_eq!(status.state, StateName::Held, "{status:?}");
        commit
    }

    pub fn live(&self) -> String {
        let live = self.lab.hg(&["rev-parse", "refs/heads/live"]);
        live.trim().to_owned()
    }

    pub fn assert_ok(&self, what: &str, commit: CommitId) {
        let status = self.repo().status();
        let got = (status.state, status.live, status.last);
        let want = (StateName::Ok, LiveRef::At(commit), Some(commit));
        assert_eq!(got, want, "{what}: {status:?}");
        assert_eq!(self.live(), commit.to_string(), "{what}");
    }

    /// Stops the repo and puts it back to just before `live` moved in the last write.
    pub fn cut_last_write(&mut self, base: CommitId) {
        self.close();
        self.lab.set_live(base);
        let state = self.in_flight.lock().expect("state").clone();
        std::fs::write(self.state_file(), state).expect("the state file");
    }
}

/// The problems a refused write or acknowledge gives.
#[track_caller]
pub fn refused(result: Result<CommitId, MemoryError>) -> Vec<Problem> {
    match result {
        Err(MemoryError::CheckFailed { problems }) => problems,
        other => panic!("expected checkFailed, got {other:?}"),
    }
}
