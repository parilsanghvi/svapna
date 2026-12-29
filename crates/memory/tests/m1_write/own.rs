//! A real `MemoryRepo` on a lab: opening it, writing to it, restarting it, and seeing what it did.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_memory::{
    Action, Actor, Change as Edit, CheckHook, CommitId, Hash, LiveRef, MemoryChecker, MemoryError,
    MemoryReader, MemoryRepo, MemoryStatus, Problem, RedactionValues, RefResults, Seams, StateName,
    Step, TreeView, UnavailableReason, WriteInputs,
};
use svapna_store::Clock;
use svapna_store::git::FoundKind;
use svapna_store::git::modes::GuardedGit;

use crate::h::*;
use crate::nodes::*;

/// A write's git call that hangs is ended after this long.
pub const CUT_OFF: Duration = Duration::from_secs(5);

/// One call of the hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub files: Vec<String>,
    pub base: Option<Vec<String>>,
    pub values: Vec<(String, String)>,
    pub refs: Option<RefResults>,
}

type During = Arc<dyn Fn(&dyn TreeView, Option<&dyn TreeView>) + Send + Sync>;

/// The spy hook (SH): records each call, runs a test's own code inside it, and finds what M2's checker does and what it is told to.
#[derive(Default)]
pub struct Hook {
    checker: MemoryChecker,
    /// No checker: for the cases on what M1 alone allows (T-M2-111).
    stub: AtomicBool,
    problems: Mutex<Vec<Problem>>,
    calls: Mutex<Vec<Checked>>,
    during: Mutex<Option<During>>,
}

impl Hook {
    /// Leaves M2's checker out from here on.
    pub fn stub(&self) {
        self.stub.store(true, Ordering::SeqCst);
    }

    pub fn find(&self, problems: Vec<Problem>) {
        *self.problems.lock().expect("hook") = problems;
    }

    pub fn during(
        &self,
        run: impl Fn(&dyn TreeView, Option<&dyn TreeView>) + Send + Sync + 'static,
    ) {
        *self.during.lock().expect("hook") = Some(Arc::new(run));
    }

    /// Every call since the last time this was asked.
    pub fn take(&self) -> Vec<Checked> {
        std::mem::take(&mut *self.calls.lock().expect("hook"))
    }
}

fn names(view: &dyn TreeView) -> Vec<String> {
    view.files().keys().map(ToString::to_string).collect()
}

impl CheckHook for Hook {
    fn check(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
    ) -> Vec<Problem> {
        let own = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
        self.calls.lock().expect("hook").push(Checked {
            files: names(candidate),
            base: base.map(names),
            values: values.iter().map(own).collect(),
            refs: refs.cloned(),
        });
        let during = self.during.lock().expect("hook").clone();
        if let Some(during) = during {
            during(candidate, base);
        }
        let mut found = if self.stub.load(Ordering::SeqCst) {
            Vec::new()
        } else {
            self.checker.check(candidate, base, values, refs, action)
        };
        found.extend(self.problems.lock().expect("hook").clone());
        found
    }
}

/// A point where one thread waits until the test lets it go on.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<(usize, bool)>, Condvar)>);

impl Gate {
    /// Waits here until [`Gate::open`].
    pub fn pass(&self) {
        let (state, moved) = &*self.0;
        let mut state = state.lock().expect("gate");
        state.0 += 1;
        moved.notify_all();
        let limit = Duration::from_secs(60);
        let (state, waited) = moved
            .wait_timeout_while(state, limit, |(_, open)| !*open)
            .expect("gate");
        drop(state);
        assert!(!waited.timed_out(), "nobody opened the gate");
    }

    /// Whether a thread got here.
    pub fn reached(&self) -> bool {
        self.0.0.lock().expect("gate").0 > 0
    }

    pub fn wait(&self) {
        wait_until("a thread is at the gate", || self.reached());
    }

    pub fn open(&self) {
        self.0.0.lock().expect("gate").1 = true;
        self.0.1.notify_all();
    }

    /// Seams that stop a write or a first start after this step.
    pub fn after(&self, step: Step) -> Seams {
        let gate = self.clone();
        after(step, move || gate.pass())
    }
}

/// Seams that run `run` each time this step ends.
pub fn after(step: Step, run: impl Fn() + Send + Sync + 'static) -> Seams {
    Seams {
        after_step: Some(Arc::new(move |ended| {
            if ended == step {
                run();
            }
        })),
        write_timeout: None,
    }
}

/// Seams that end a git call of a write after [`CUT_OFF`].
pub fn cut_off() -> Seams {
    Seams {
        after_step: None,
        write_timeout: Some(CUT_OFF),
    }
}

/// Every status a listener was given.
#[derive(Clone, Default)]
pub struct Heard(Arc<Mutex<Vec<MemoryStatus>>>);

impl Heard {
    pub fn listener(&self) -> impl Fn(MemoryStatus) + Send + Sync + 'static {
        let heard = Arc::clone(&self.0);
        move |status| heard.lock().expect("heard").push(status)
    }

    pub fn peek(&self) -> Vec<MemoryStatus> {
        self.0.lock().expect("heard").clone()
    }

    /// Everything heard since the last time this was asked.
    pub fn take(&self) -> Vec<MemoryStatus> {
        std::mem::take(&mut *self.0.lock().expect("heard"))
    }
}

/// How the next [`OpenRepo`] is opened.
pub struct Opening<'a> {
    lab: &'a Lab,
    located: Option<PathBuf>,
    hook: Arc<Hook>,
    clock: Arc<TestClock>,
    seams: Seams,
}

impl Opening<'_> {
    pub fn git(mut self, located: PathBuf) -> Self {
        self.located = Some(located);
        self
    }

    pub fn no_git(mut self) -> Self {
        self.located = None;
        self
    }

    pub fn hook(mut self, hook: &Arc<Hook>) -> Self {
        self.hook = Arc::clone(hook);
        self
    }

    /// With M1's stub hook alone.
    pub fn stub(self) -> Self {
        self.hook.stub();
        self
    }

    pub fn seams(mut self, seams: Seams) -> Self {
        self.seams = seams;
        self
    }

    pub fn open(self) -> OpenRepo {
        let Self {
            lab,
            located,
            hook,
            clock,
            seams,
        } = self;
        let heard = Heard::default();
        let shared: Arc<dyn Clock> = clock.clone();
        let git = GuardedGit::new(located, lab.home.clone(), Arc::clone(&shared));
        let git = Arc::new(git);
        let repo = MemoryRepo::open_with(
            lab.home.clone(),
            Arc::clone(&git),
            shared,
            hook.clone(),
            heard.listener(),
            seams,
        );
        OpenRepo {
            reader: repo.reader(),
            repo,
            hook,
            clock,
            heard,
        }
    }
}

/// An open repo and what the test gave it; dropping it is a restart's first half.
pub struct OpenRepo {
    pub repo: MemoryRepo,
    pub reader: Arc<MemoryReader>,
    pub hook: Arc<Hook>,
    pub clock: Arc<TestClock>,
    pub heard: Heard,
}

impl OpenRepo {
    /// Waits until the listener has the first status, and forgets it.
    pub fn told(&self) {
        wait_until("the first status is told", || !self.heard.peek().is_empty());
        self.heard.take();
    }

    /// The trusted commit.
    pub fn at(&self) -> CommitId {
        self.trusted().expect("a trusted commit")
    }

    pub fn trusted(&self) -> Option<CommitId> {
        self.reader.trusted_commit(far()).expect("trusted")
    }

    /// One write by the user on the trusted commit.
    pub fn write(&self, changes: &[Edit], action: Action) -> Result<CommitId, MemoryError> {
        self.write_on(self.at(), changes, action)
    }

    pub fn write_on(
        &self,
        base: CommitId,
        changes: &[Edit],
        action: Action,
    ) -> Result<CommitId, MemoryError> {
        let inputs = WriteInputs::default();
        self.repo.write(changes, base, &inputs, Actor::User, action)
    }

    /// The same, which must work.
    pub fn wrote(&self, changes: &[Edit], action: Action) -> CommitId {
        self.write(changes, action).expect("the write")
    }

    /// Fails unless memory is `ok` at this commit.
    pub fn assert_ok(&self, what: &str, commit: CommitId) {
        self.assert_status(what, StateName::Ok, LiveRef::At(commit), Some(commit));
    }

    pub fn assert_held(&self, what: &str, live: LiveRef, last: Option<CommitId>) {
        self.assert_status(what, StateName::Held, live, last);
    }

    fn assert_status(&self, what: &str, state: StateName, live: LiveRef, last: Option<CommitId>) {
        let status = self.repo.status();
        let got = (status.state, status.live, status.last);
        assert_eq!(got, (state, live, last), "{what}: {status:?}");
        assert_eq!(status.reason, None, "{what}");
    }

    /// Fails unless memory is unavailable for this reason and the reader's processes end.
    pub fn assert_unavailable(&self, what: &str, reason: &UnavailableReason) {
        let status = self.repo.status();
        assert_eq!(status.state, StateName::Unavailable, "{what}: {status:?}");
        assert_eq!(status.reason.as_ref(), Some(reason), "{what}");
        wait_until(&format!("{what}: the reader stops"), || {
            self.reader.process_ids().is_empty()
        });
    }
}

pub fn set(path_: &str, bytes: impl AsRef<[u8]>) -> Edit {
    Edit::Put {
        path: path(path_),
        bytes: bytes.as_ref().to_vec(),
    }
}

pub fn gone(path_: &str) -> Edit {
    Edit::Remove { path: path(path_) }
}

/// The user node every plain write adds, on the bench, where no root has to name it.
pub const ADDED: &str = "user/bench/33333333.md";

/// The user node an outside commit adds, on the bench too.
pub const OUTSIDE: &str = "user/bench/44444444.md";

/// `gold` with `open` links to these nodes.
pub fn links(gold: &str, to: &[&str]) -> String {
    let links: Vec<String> = to
        .iter()
        .map(|id| format!("{{ to = \"{id}\", rel = \"open\" }}"))
        .collect();
    with_line(gold, "links", &format!("links = [{}]\n", links.join(", ")))
}

/// MR-3M's user root.
pub fn user_root() -> String {
    links(ROOT_USER, &["p8d2r7wc", "00000000", "11111111"])
}

/// MR-3M's project root.
pub fn project_root() -> String {
    links(ROOT_PROJECT, &["k3m9q2xa", "zzzzzzzz"])
}

/// `N-FULL` as M2 accepts it: no tab, no link to a tombstone, no other project's evidence.
pub fn full() -> String {
    N_FULL
        .replace("\\u0009tab", " tab")
        .replace("t5v6w7y8", "zzzzzzzz")
        .replace(PB, PA)
}

/// `TS-1` with no tab.
pub fn old_stone() -> String {
    TS_1.replace("\\u0009now", " now")
}

/// MR-3 as M2 accepts it (MR-3M).
fn mr_3m() -> Texts {
    let benched = N_DREAM.replace("zzzzzzzz", "22222222");
    [
        ("user/root.md".to_owned(), user_root()),
        ("user/nodes/p8d2r7wc.md".to_owned(), N_MIN.to_owned()),
        (
            "user/nodes/00000000.md".to_owned(),
            node("00000000", "NODE-TEXT-30 zero"),
        ),
        (
            "user/nodes/11111111.md".to_owned(),
            node("11111111", "NODE-TEXT-31 one"),
        ),
        ("user/tombstones/t5v6w7y8.toml".to_owned(), old_stone()),
        (format!("projects/{PA}/root.md"), project_root()),
        (format!("projects/{PA}/nodes/k3m9q2xa.md"), full()),
        (
            format!("projects/{PA}/nodes/zzzzzzzz.md"),
            N_DREAM.to_owned(),
        ),
        (format!("projects/{PA}/bench/22222222.md"), benched),
    ]
    .into()
}

/// One new user node with this text.
pub fn one(text: &str) -> Vec<Edit> {
    vec![set(ADDED, node("33333333", text))]
}

/// A new node, a changed one and a changed root.
pub fn three(text: &str) -> Vec<Edit> {
    vec![
        set(ADDED, node("33333333", text)),
        set("user/nodes/00000000.md", node("00000000", text)),
        set(
            "user/root.md",
            with_line(
                &user_root(),
                "updated",
                "updated = \"2026-12-18T10:00:01Z\"\n",
            ),
        ),
    ]
}

/// `T0` as memory's files write it.
pub const T0_TEXT: &str = "2026-12-18T10:00:00Z";

/// A problem the hook finds.
pub fn problem(code: &'static str, path: &str) -> Problem {
    Problem::new(code, path)
}

/// The state file's exact bytes (S1).
pub fn state_bytes(
    last: Option<CommitId>,
    pending: Option<(CommitId, CommitId)>,
    at: &str,
) -> String {
    let last = last.map_or("null".to_owned(), |id| format!("\"{id}\""));
    let pending = pending.map_or("null".to_owned(), |(commit, base)| {
        format!("{{\"commit\":\"{commit}\",\"base\":\"{base}\"}}")
    });
    format!("{{\"v\":1,\"last\":{last},\"pending\":{pending},\"at\":\"{at}\"}}\n")
}

impl Lab {
    /// A home svapna has never used, with not even `memory-tmp`.
    pub fn fresh(label: &str) -> Self {
        let lab = Self::empty(label);
        std::fs::remove_dir(lab.tmp()).expect("memory-tmp");
        lab
    }

    /// A home holding MR-3M, with `live` a loose ref at its commit.
    pub fn valid(label: &str) -> Self {
        static TEMPLATE: Template = OnceLock::new();
        Self::copy(label, &TEMPLATE, mr_3m)
    }

    /// MR-3M with its commit recorded as trusted.
    pub fn trusted(label: &str) -> Self {
        let lab = Self::valid(label);
        lab.record(Some(lab.mem.commit), None);
        lab
    }

    pub fn tmp(&self) -> PathBuf {
        self.home.join("memory-tmp")
    }

    pub fn state_file(&self) -> PathBuf {
        self.home.join("memory.state.json")
    }

    pub fn state_text(&self) -> String {
        std::fs::read_to_string(self.state_file()).expect("the state file")
    }

    /// Writes the state file as svapna would.
    pub fn record(&self, last: Option<CommitId>, pending: Option<(CommitId, CommitId)>) {
        put(&self.state_file(), state_bytes(last, pending, T0_TEXT));
    }

    /// Fails unless the state file records exactly this.
    pub fn assert_recorded(
        &self,
        what: &str,
        last: Option<CommitId>,
        pending: Option<(CommitId, CommitId)>,
    ) {
        let text = self.state_text();
        let at = text.rsplit('"').nth(1).unwrap_or_default().to_owned();
        assert_eq!(text, state_bytes(last, pending, &at), "{what}");
    }

    /// Opening the lab's repo with the real git, a hook that finds nothing and the clock at `T0`.
    pub fn opening(&self) -> Opening<'_> {
        Opening {
            lab: self,
            located: Some(real_git()),
            hook: Arc::default(),
            clock: Arc::new(TestClock::new()),
            seams: Seams::default(),
        }
    }

    pub fn open(&self) -> OpenRepo {
        self.opening().open()
    }

    /// Opens it with this git, which must end `ok`, then empties the spy's log.
    pub fn open_on(&self, spy: &Spy, seams: Seams) -> OpenRepo {
        let mem = self.opening().git(spy.located()).seams(seams).open();
        mem.assert_ok("the start", self.live());
        spy.forget();
        mem
    }

    /// Moves `live` as another program would, to a commit svapna didn't make.
    pub fn moved(&self) -> CommitId {
        let commit = self.outside();
        self.set_live(commit);
        commit
    }

    /// A commit after the trusted one that changes one node and adds another (OC-GOOD).
    pub fn outside(&self) -> CommitId {
        self.outside_with("outside")
    }

    pub fn outside_with(&self, text: &str) -> CommitId {
        let changes = vec![
            put_file("user/nodes/00000000.md", node("00000000", text)),
            put_file(OUTSIDE, node("44444444", text)),
        ];
        self.import(&[NewCommit::new(From::At(self.live()), text, changes)])[0]
    }

    /// A commit with no parent and one node.
    pub fn outside_from_nothing(&self) -> CommitId {
        let change = put_file(OUTSIDE, node("44444444", "alone"));
        self.import(&[NewCommit::new(From::Nothing, "alone", vec![change])])[0]
    }

    /// A file check 3 refuses.
    pub fn planted(&self) -> PathBuf {
        self.repo().join("commondir")
    }

    /// Why memory can't be used while that file is there.
    pub fn refused(&self) -> UnavailableReason {
        found_at(self, &self.planted(), FoundKind::Extra)
    }

    /// The commit on `live`, as git sees it.
    pub fn live(&self) -> CommitId {
        commit_id(&self.hg(&["rev-parse", "refs/heads/live"]))
    }

    /// Every object in the repo (OC).
    pub fn objects(&self) -> usize {
        let args = ["cat-file", "--batch-all-objects", "--batch-check"];
        self.hg(&args).lines().count()
    }

    /// A commit's exact message.
    pub fn message(&self, commit: CommitId) -> String {
        let raw = self.hg_bytes(&["cat-file", "commit", &commit.to_string()]);
        let raw = String::from_utf8(raw).expect("text");
        raw.split_once("\n\n").expect("a message").1.to_owned()
    }

    /// A commit's header lines.
    pub fn header(&self, commit: CommitId) -> Vec<String> {
        let raw = self.hg(&["cat-file", "commit", &commit.to_string()]);
        let header = raw.split_once("\n\n").expect("a header").0;
        header.lines().map(str::to_owned).collect()
    }

    /// Every file of a commit with its mode and blob.
    pub fn tree(&self, commit: CommitId) -> BTreeMap<String, String> {
        let text = self.hg(&["ls-tree", "-r", &commit.to_string()]);
        text.lines()
            .map(|line| {
                let (entry, path) = line.split_once('\t').expect("an entry");
                (path.to_owned(), entry.to_owned())
            })
            .collect()
    }

    /// A file's bytes at a commit, as git gives them.
    pub fn at(&self, commit: CommitId, path: &str) -> Vec<u8> {
        self.hg_bytes(&["cat-file", "blob", &format!("{commit}:{path}")])
    }

    /// Fails unless nothing is left in `memory-tmp` (TMP).
    pub fn assert_tmp_empty(&self, what: &str) {
        let left: Vec<_> = std::fs::read_dir(self.tmp())
            .expect("memory-tmp")
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert!(left.is_empty(), "{what}: {left:?}");
    }

    /// Fails unless git finds nothing wrong with the repo.
    pub fn assert_sound(&self, what: &str) {
        let said = self.hg(&["fsck", "--strict", "--no-dangling"]);
        assert_eq!(said, "", "{what}");
    }
}

/// A stand-in process working on a lab's home; dropping it ends it.
pub struct Cut {
    child: Child,
    said: BufReader<ChildStdout>,
}

impl Cut {
    /// Opens the home and makes this write, stopping for good after `step`.
    pub fn start(lab: &Lab, located: &Path, step: Option<Step>, changes: &[Edit]) -> Self {
        Self::start_as(lab, located, step, changes, None)
    }

    /// The same as this dream run's write, when one is given.
    pub fn start_as(
        lab: &Lab,
        located: &Path,
        step: Option<Step>,
        changes: &[Edit],
        run: Option<&str>,
    ) -> Self {
        let changes: Vec<Value> = changes
            .iter()
            .map(|change| match change {
                Edit::Put { path, bytes } => {
                    let bytes = std::str::from_utf8(bytes).expect("text");
                    json!({ "path": path.as_str(), "bytes": bytes })
                }
                Edit::Remove { path } => json!({ "path": path.as_str() }),
            })
            .collect();
        let told = json!({
            "home": lab.home,
            "git": located,
            "step": step.map(|step| format!("{step:?}")),
            "changes": changes,
            "run": run,
        });
        Self::told(&told)
    }

    /// The same stand-in, told anything it can do.
    pub fn told(told: &Value) -> Self {
        let mut child = Command::new(cut_exe())
            .arg("cut")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the stand-in");
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(told.to_string().as_bytes()).expect("told");
        drop(stdin);
        let said = BufReader::new(child.stdout.take().expect("stdout"));
        Self { child, said }
    }

    /// The next line it says; empty once it has ended.
    pub fn next(&mut self) -> String {
        let mut line = String::new();
        self.said.read_line(&mut line).expect("a line");
        line.trim_end().to_owned()
    }

    /// Waits until it stops at its step, and ends it there.
    pub fn end_there(mut self) {
        let mut line = self.next();
        if line == "opened" {
            line = self.next();
        }
        assert_eq!(line, "stopped");
    }
}

impl Drop for Cut {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An object's id, counted here and not by git or svapna.
pub fn object_id(kind: &str, content: &[u8]) -> Hash {
    let head = format!("{kind} {}\0", content.len());
    sha256(&[head.as_bytes(), content].concat())
}

/// The tree of these files, each by its path.
pub fn tree_id(files: &BTreeMap<String, Vec<u8>>) -> Hash {
    let mut entries: BTreeMap<String, (&str, Hash)> = BTreeMap::new();
    let mut folders: BTreeMap<&str, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
    for (path, bytes) in files {
        if let Some((folder, rest)) = path.split_once('/') {
            let inside = folders.entry(folder).or_default();
            inside.insert(rest.to_owned(), bytes.clone());
        } else {
            entries.insert(path.clone(), ("100644", object_id("blob", bytes)));
        }
    }
    for (folder, inside) in folders {
        entries.insert(format!("{folder}/"), ("40000", tree_id(&inside)));
    }
    let entries: Vec<(&str, &[u8], Hash)> = entries
        .iter()
        .map(|(name, (mode, id))| (*mode, name.trim_end_matches('/').as_bytes(), *id))
        .collect();
    object_id("tree", &tree_bytes(&entries))
}

/// The commit svapna makes of this tree, as G4 and C1 say it is.
pub fn own_commit(tree: Hash, parent: Option<CommitId>, message: &str, at: SystemTime) -> CommitId {
    let seconds = at.duration_since(SystemTime::UNIX_EPOCH).expect("a time");
    let who = format!(
        "svapna <svapna@localhost.invalid> {} +0000",
        seconds.as_secs()
    );
    let parent = parent.map_or(String::new(), |id| format!("parent {id}\n"));
    let text = format!("tree {tree}\n{parent}author {who}\ncommitter {who}\n\n{message}");
    CommitId(object_id("commit", text.as_bytes()))
}

/// The message of the empty first commit.
pub const INIT: &str = "svapna memory: init\n\nSvapna-Actor: svapna\nSvapna-Action: init\n";

/// The empty first commit made at this time.
pub fn first_commit(at: SystemTime) -> CommitId {
    own_commit(object_id("tree", b""), None, INIT, at)
}

/// Holds the state file so that it can be read but not replaced, from [`Frozen::take`] to [`Frozen::release`].
#[derive(Clone)]
pub struct Frozen(PathBuf, Arc<Mutex<Option<File>>>);

impl Frozen {
    pub fn new(lab: &Lab) -> Self {
        Self(lab.state_file(), Arc::default())
    }

    pub fn take(&self) {
        const SHARE_READ: u32 = 1;
        let mut options = std::fs::OpenOptions::new();
        let held = options.read(true).share_mode(SHARE_READ).open(&self.0);
        *self.1.lock().expect("frozen") = Some(held.expect("the state file"));
    }

    pub fn release(&self) {
        *self.1.lock().expect("frozen") = None;
    }

    /// Seams that take it after this step.
    pub fn after(&self, step: Step) -> Seams {
        let frozen = self.clone();
        after(step, move || frozen.take())
    }
}

/// Fails unless every call in the spy's log is what a Memory-mode call must be (GM), and `live` moved only by compare-and-swap (NS).
pub fn assert_guarded(lab: &Lab, spy: &Spy, at: SystemTime) {
    let calls = spy.called();
    assert!(!calls.is_empty(), "nothing to look at");
    for call in &calls {
        assert_gm(lab, call, at);
    }
}

fn assert_gm(lab: &Lab, call: &Called, at: SystemTime) {
    let repo = format!("--git-dir={}", lab.repo().display());
    let first = call.args.iter().position(|a| *a == call.sub).expect("sub");
    let (globals, rest) = call.args.split_at(first);
    let mut plain = Vec::new();
    let mut pairs = Vec::new();
    let mut globals = globals.iter();
    while let Some(arg) = globals.next() {
        if arg == "-c" {
            pairs.push(globals.next().expect("a pair").as_str());
        } else {
            plain.push(arg.as_str());
        }
    }
    assert_eq!(plain[0], "--no-pager", "{call:?}");
    assert_eq!(plain.len(), 2, "{call:?}");
    let init = format!("{repo}.init-");
    assert!(plain[1] == repo || plain[1].starts_with(&init), "{call:?}");
    pairs.sort_unstable();
    assert_eq!(pairs, OVERRIDES, "{call:?}");
    assert!(!call.args.iter().any(|a| a.contains("recentObjectsHook")));
    assert!(!rest.iter().any(|a| a == "live"), "{call:?}");
    assert_eq!(call.cwd, lab.tmp(), "{call:?}");

    let seconds = at.duration_since(SystemTime::UNIX_EPOCH).expect("a time");
    let date = format!("@{} +0000", seconds.as_secs());
    let mut env = call.env.clone();
    if let Some(index) = env.remove("GIT_INDEX_FILE") {
        assert!(PathBuf::from(index).starts_with(lab.tmp()), "{call:?}");
    }
    let mut want: BTreeMap<String, String> = ENV
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    for name in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        want.insert(name.to_owned(), date.clone());
    }
    assert_eq!(env, want, "{}", call.sub);

    if call.sub == "update-ref" {
        assert_eq!(rest.len(), 5, "{call:?}");
        assert_eq!(rest[1..3], ["--no-deref", "refs/heads/live"], "{call:?}");
        assert!(rest[3..].iter().all(|id| hash_of(id).to_string() == *id));
    }
}

/// G4's overrides, sorted.
pub const OVERRIDES: [&str; 16] = [
    "core.alternateRefsCommand=",
    "core.attributesFile=NUL",
    "core.commitGraph=false",
    "core.fsmonitor=false",
    "core.fsync=committed,reference",
    "core.hooksPath=NUL",
    "core.symlinks=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "protocol.allow=never",
    "protocol.ext.allow=never",
    "protocol.file.allow=never",
    "protocol.git.allow=never",
    "protocol.http.allow=never",
    "protocol.https.allow=never",
    "protocol.ssh.allow=never",
];

/// G4's environment but for the dates.
pub const ENV: [(&str, &str); 14] = [
    ("GIT_ALLOW_PROTOCOL", "none"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_AUTHOR_EMAIL", "svapna@localhost.invalid"),
    ("GIT_AUTHOR_NAME", "svapna"),
    ("GIT_COMMITTER_EMAIL", "svapna@localhost.invalid"),
    ("GIT_COMMITTER_NAME", "svapna"),
    ("GIT_CONFIG_GLOBAL", "NUL"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_LITERAL_PATHSPECS", "1"),
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_NO_REPLACE_OBJECTS", "1"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("LC_ALL", "C"),
];
