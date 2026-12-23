//! What the PR4 cases share: outside commits, a repo's answers to them, and what must not have changed.

use std::collections::BTreeMap;
use std::fmt::{Debug, Write as _};
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::json;
use svapna_memory::{
    CommitId, LiveRef, MemoryError, MemoryStatus, NotNow, Problem, RedactionValues, RefResults,
    Seams, StateName, Step, UnavailableReason, WriteInputs,
};
use svapna_store::git::GuardCheck;

use crate::h::*;
use crate::nodes::*;
pub use crate::own::OpenRepo as Repo;
use crate::own::*;

pub const ZERO: &str = "user/nodes/00000000.md";

pub type Snap = BTreeMap<String, (String, Vec<u8>)>;

/// The project node an outside commit changes.
pub fn pa_node() -> String {
    format!("projects/{PA}/nodes/k3m9q2xa.md")
}

/// A commit after `parent` that changes a project's node and adds a user's (OC-GOOD).
pub fn good_on(lab: &Lab, parent: CommitId, text: &str) -> CommitId {
    let title = format!("title = \"NODE-TEXT {text}\"\n");
    let changes = vec![
        put_file(&pa_node(), with_line(&full(), "title", &title)),
        put_file(OUTSIDE, node("44444444", text)),
    ];
    lab.import(&[NewCommit::new(From::At(parent), "outside", changes)])[0]
}

pub fn good(lab: &Lab) -> CommitId {
    good_on(lab, lab.mem.commit, "outside")
}

/// A commit with a history of its own (OC-REWRITE).
pub fn rewritten(lab: &Lab, text: &str) -> CommitId {
    let whole = good_on(lab, lab.mem.commit, text);
    lab.raw_commit(lab.id_at(whole, ""), &[], text.as_bytes())
}

/// One commit after MR-3 with these changes.
pub fn with(lab: &Lab, changes: Vec<Change>) -> CommitId {
    lab.import(&[NewCommit::new(From::At(lab.mem.commit), "outside", changes)])[0]
}

/// The exact message of an acknowledge.
pub fn accepted(scopes: &[&str], live: CommitId, last: Option<CommitId>) -> String {
    let mut text = String::from(
        "svapna memory: acknowledge\n\nSvapna-Actor: user\nSvapna-Action: acknowledge\n",
    );
    for scope in scopes {
        let _ = writeln!(text, "Svapna-Project: {scope}");
    }
    let _ = writeln!(text, "Svapna-Acknowledged: {live}");
    if let Some(last) = last {
        let _ = writeln!(text, "Svapna-Outside-From: {last}");
    }
    text
}

pub fn inputs(value: &str) -> WriteInputs {
    WriteInputs {
        values: RedactionValues::new(vec![("KEY".to_owned(), value.to_owned())]),
        refs: Some(RefResults::default()),
    }
}

impl Opening<'_> {
    /// Opens it and waits for the start steps, whatever they find.
    pub fn begin(self) -> Repo {
        let mem = self.open();
        let _ = mem.reader.trusted_commit(far());
        wait_until("the first status is told", || !mem.heard.peek().is_empty());
        mem
    }
}

impl Lab {
    pub fn begin(&self) -> Repo {
        self.opening().begin()
    }

    /// Opens it with this git, then empties the spy's log.
    pub fn begin_on(&self, spy: &Spy, seams: Seams) -> Repo {
        let mem = self.opening().git(spy.located()).seams(seams).begin();
        spy.forget();
        mem
    }
}

pub type Shown = (LiveRef, Option<CommitId>);

impl Repo {
    /// What the card shows the user.
    pub fn shown(&self) -> Shown {
        let status = self.repo.status();
        (status.live, status.last)
    }

    pub fn accept(&self) -> Result<CommitId, MemoryError> {
        self.accept_as(self.shown())
    }

    pub fn accept_as(&self, (live, last): Shown) -> Result<CommitId, MemoryError> {
        self.repo.acknowledge(live, last, &WriteInputs::default())
    }

    pub fn put_back(&self) -> Result<(), MemoryError> {
        let (live, last) = self.shown();
        self.repo.revert(live, last)
    }

    pub fn check_as(&self, (live, last): Shown) -> Result<Vec<Problem>, MemoryError> {
        let inputs = WriteInputs::default();
        self.repo.check_outside(live, last, &inputs, far())
    }

    /// Looks at `live`, as a task's opening does.
    pub fn look(&self) -> MemoryStatus {
        self.reader.check_live(far()).expect("check_live")
    }

    /// Fails unless memory is held at this commit, seen now.
    pub fn sees(&self, what: &str, live: CommitId, last: CommitId) {
        self.look();
        self.assert_held(what, LiveRef::At(live), Some(last));
    }
}

/// The error's own words, for errors that must be the same.
pub fn words<T: Debug>(got: &Result<T, MemoryError>) -> String {
    format!("{got:?}")
}

pub fn assert_stale<T: Debug>(what: &str, got: Result<T, MemoryError>, want: LiveRef) {
    match got {
        Err(MemoryError::StaleAcknowledge { live }) => assert_eq!(live, want, "{what}"),
        other => panic!("{what}: expected staleAcknowledge, got {other:?}"),
    }
}

pub fn assert_refused_now<T: Debug>(what: &str, got: &Result<T, MemoryError>, want: NotNow) {
    match got {
        Err(MemoryError::NotNow { reason }) => assert_eq!(*reason, want, "{what}"),
        other => panic!("{what}: expected notNow, got {other:?}"),
    }
}

pub fn assert_io<T: Debug>(what: &str, got: &Result<T, MemoryError>, want: &Path) {
    match got {
        Err(MemoryError::Io { path }) => assert_eq!(path, want, "{what}"),
        other => panic!("{what}: expected io, got {other:?}"),
    }
}

pub fn guard(check: GuardCheck) -> UnavailableReason {
    UnavailableReason::GuardFailed { check }
}

/// The repo, the state file and memory's temporary folder, byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    repo: Snap,
    state: Option<Vec<u8>>,
    tmp: Snap,
}

impl Before {
    pub fn of(lab: &Lab) -> Self {
        Self {
            repo: snap(&lab.repo()),
            state: std::fs::read(lab.state_file()).ok(),
            tmp: snap(&lab.tmp()),
        }
    }

    pub fn assert_same(&self, lab: &Lab, what: &str) {
        let now = Self::of(lab);
        let names = |snap: &Snap| snap.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&now.repo), names(&self.repo), "{what}: the repo");
        assert!(now.repo == self.repo, "{what}: a file of the repo changed");
        assert_eq!(now.state, self.state, "{what}: the state file");
        assert_eq!(now.tmp, self.tmp, "{what}: memory-tmp");
    }
}

/// svapna's own kept and rejected refs, by name below `refs/svapna/`.
pub fn numbered(lab: &Lab) -> BTreeMap<String, String> {
    let format = "--format=%(refname) %(objectname)";
    lab.hg(&["for-each-ref", format, "refs/svapna"])
        .lines()
        .map(|line| {
            let (name, id) = line.split_once(' ').expect("a ref");
            let name = name.strip_prefix("refs/svapna/").expect("below svapna");
            (name.to_owned(), id.to_owned())
        })
        .collect()
}

/// These refs as [`numbered`] gives them.
pub fn these(refs: &[(&str, CommitId)]) -> BTreeMap<String, String> {
    refs.iter()
        .map(|(name, id)| ((*name).to_owned(), id.to_string()))
        .collect()
}

pub fn plant_ref(lab: &Lab, name: &str, commit: CommitId) {
    lab.hg(&["update-ref", name, &commit.to_string()]);
}

/// Takes away the refs the fixtures were imported under, which would keep every object.
pub fn drop_fixture_refs(lab: &Lab) {
    let names = lab.hg(&["for-each-ref", "--format=%(refname)", "refs/fixture"]);
    let gone: Vec<String> = names.lines().map(|n| format!("delete {n}\n")).collect();
    lab.hg_in(&["update-ref", "--stdin"], gone.concat().as_bytes());
}

/// The loose `live` file's exact text.
pub fn live_text(lab: &Lab) -> String {
    std::fs::read_to_string(lab.live_file()).expect("a loose live")
}

/// A call's own arguments, after its subcommand.
pub fn rest(call: &Called) -> Vec<String> {
    let at = call.args.iter().position(|a| *a == call.sub).expect("sub");
    call.args[at + 1..].to_vec()
}

/// Every `update-ref` the spy saw.
pub fn moves(spy: &Spy) -> Vec<Vec<String>> {
    let calls = spy.called().into_iter();
    calls
        .filter(|call| call.sub == "update-ref")
        .map(|call| rest(&call))
        .collect()
}

/// The arguments of the one form in which svapna moves a ref.
pub fn moving(name: &str, to: CommitId, from: &str) -> Vec<String> {
    ["--no-deref", name, &to.to_string(), from]
        .map(str::to_owned)
        .into()
}

pub fn zeros() -> String {
    "0".repeat(64)
}

pub const LIVE: &str = "refs/heads/live";

/// Fails unless every call the spy saw is one Memory mode may make (GM), moves refs only by compare-and-swap and deletes none (NS, N7), and shows no diff (X2).
pub fn assert_all_guarded(lab: &Lab, spy: &Spy, at: SystemTime) {
    assert_repair_guarded(lab, spy, at);
    for call in spy.called() {
        assert_ne!(call.sub, "pack-objects", "{call:?}");
        assert!(!call.args.iter().any(|a| a == "-d"), "{call:?}");
    }
}

/// The same with H3's two calls, which may delete a rejected ref that holds the id they name (N7).
pub fn assert_repair_guarded(lab: &Lab, spy: &Spy, at: SystemTime) {
    let calls = spy.called();
    assert!(!calls.is_empty(), "nothing to look at");
    let git_dir = format!("--git-dir={}", lab.repo().display());
    let seconds = at.duration_since(SystemTime::UNIX_EPOCH).expect("a time");
    let date = format!("@{} +0000", seconds.as_secs());
    let mut env: BTreeMap<String, String> = ENV
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    for name in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        env.insert(name.to_owned(), date.clone());
    }
    for call in &calls {
        let first = call.args.iter().position(|a| *a == call.sub).expect("sub");
        let mut pairs = Vec::new();
        let mut plain = Vec::new();
        let mut globals = call.args[..first].iter();
        while let Some(arg) = globals.next() {
            if arg == "-c" {
                pairs.push(globals.next().expect("a pair").as_str());
            } else {
                plain.push(arg.as_str());
            }
        }
        let own = "gc.writeCommitGraph=false";
        assert_eq!(pairs.contains(&own), call.sub == "gc", "{call:?}");
        pairs.retain(|pair| *pair != own);
        pairs.sort_unstable();
        assert_eq!(pairs, OVERRIDES, "{call:?}");
        assert_eq!(plain, ["--no-pager", &git_dir], "{call:?}");
        assert!(!call.args.iter().any(|a| a.contains("recentObjectsHook")));
        assert!(!call.args.iter().any(|a| a.contains("memory.broken-")));
        assert_eq!(call.cwd, lab.tmp(), "{call:?}");
        assert_eq!(call.env, env, "{}", call.sub);
        let known = [
            "cat-file",
            "commit-tree",
            "for-each-ref",
            "gc",
            "merge-base",
            "pack-objects",
            "update-ref",
        ];
        assert!(known.contains(&call.sub.as_str()), "{call:?}");
        if call.sub == "pack-objects" {
            assert_eq!(rest(call), ["--revs", "--stdout", "-q"], "{call:?}");
        }
        if call.sub == "update-ref" {
            let rest = rest(call);
            assert_eq!(rest.len(), 4, "{call:?}");
            assert_eq!(rest[0], "--no-deref", "{call:?}");
            if rest[1] == "-d" {
                let number = rest[2].strip_prefix("refs/svapna/rejected/");
                let number = number.and_then(|n| n.parse::<u32>().ok());
                assert!(number.is_some_and(|n| n > 0), "{call:?}");
                assert_eq!(hash_of(&rest[3]).to_string(), rest[3], "{call:?}");
                continue;
            }
            let own = ["refs/svapna/kept/", "refs/svapna/rejected/"];
            let known = rest[1] == LIVE || own.iter().any(|o| rest[1].starts_with(o));
            assert!(known, "{call:?}");
            assert!(rest[2..].iter().all(|id| hash_of(id).to_string() == *id));
            assert_ne!(rest[2], zeros(), "{call:?}");
        }
    }
}

/// A process of its own that opens the lab's memory and does one thing, stopping for good after `step`.
pub fn stand_in(lab: &Lab, located: &Path, act: &str, step: Option<Step>) -> Cut {
    stand_in_at(lab, located, act, step, 1)
}

/// The same, stopping the n-th time `step` ends.
pub fn stand_in_at(lab: &Lab, located: &Path, act: &str, step: Option<Step>, nth: usize) -> Cut {
    let step = step.map(|step| format!("{step:?}"));
    let home = &lab.home;
    Cut::told(&json!({ "home": home, "git": located, "act": act, "step": step, "nth": nth }))
}

/// The same, which only says when it passes `step`.
pub fn passing(lab: &Lab, located: &Path, act: &str, step: Step) -> Cut {
    let step = format!("{step:?}");
    Cut::told(&json!({ "home": lab.home, "git": located, "act": act, "passing": step }))
}

/// Keeps every step an operation goes through.
#[derive(Clone, Default)]
pub struct Steps(Arc<Mutex<Vec<Step>>>);

impl Steps {
    pub fn seams(&self) -> Seams {
        let steps = self.clone();
        Seams {
            after_step: Some(Arc::new(move |step| {
                steps.0.lock().expect("steps").push(step);
            })),
            write_timeout: None,
        }
    }

    pub fn take(&self) -> Vec<Step> {
        std::mem::take(&mut *self.0.lock().expect("steps"))
    }
}

/// Opens a file that others may read but not write, rename or delete while this lives.
pub fn held_open(path: &Path) -> File {
    const SHARE_READ: u32 = 1;
    let mut options = OpenOptions::new();
    let file = options.read(true).share_mode(SHARE_READ).open(path);
    file.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Opens a file that nobody else may open while this lives.
pub fn shut(path: &Path) -> File {
    let mut options = OpenOptions::new();
    let file = options.read(true).share_mode(0).open(path);
    file.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `memory.broken-*` folders in the home, by name.
pub fn set_asides(lab: &Lab) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(&lab.home)
        .expect("home")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(is_set_aside))
        .collect();
    found.sort();
    found
}

fn is_set_aside(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with("memory.broken-")
}

/// The folder a fresh start at `T0` makes, the n-th in that second.
pub fn broken(lab: &Lab, n: u32) -> PathBuf {
    let more = if n < 2 {
        String::new()
    } else {
        format!("-{n}")
    };
    lab.home
        .join(format!("memory.broken-20261218T100000Z{more}"))
}

/// Whether git's locks and half-made files are all gone.
pub fn assert_no_locks(lab: &Lab, what: &str) {
    let left: Vec<String> = snap(&lab.repo())
        .into_keys()
        .filter(|name| {
            let own = ["packed-refs.new", "gc.pid"].contains(&name.as_str());
            own || Path::new(name).extension().is_some_and(|e| e == "lock")
        })
        .collect();
    assert!(left.is_empty(), "{what}: {left:?}");
}

/// Opens the lab again as the next start of svapna would; memory must be ok and whole.
pub fn assert_reopens(lab: &Lab, what: &str, at: CommitId) {
    let mem = lab.begin();
    mem.assert_ok(what, at);
    lab.assert_recorded(what, Some(at), None);
    lab.assert_tmp_empty(what);
    mem.reader.read_tree(at, far()).expect("the trusted tree");
}

/// Makes memory unavailable with a file check 3 refuses, found by a recheck.
pub fn break_it(lab: &Lab, mem: &Repo) {
    put(&lab.planted(), "x");
    let status = mem.repo.recheck(None);
    assert_eq!(status.state, StateName::Unavailable);
    mem.assert_unavailable("a planted file", &guard(GuardCheck::Contents));
}

pub const SOON: Duration = Duration::from_millis(200);
