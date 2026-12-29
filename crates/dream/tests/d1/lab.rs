//! A svapna home with a memory and dream state in it: the clock FC, the seams' log and faults, and the fixtures SEED, NIGHT, BEFORE and AFTER with their exact bytes.

use std::collections::BTreeMap;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use svapna_dream::{
    BenchState, By, Change, Committed, DreamError, DreamState, Event, Fault, FileOp, Item,
    ItemStore, MemoryChanges, Night, Origin, Reason, Run, Seams, Step, Trace, Trigger,
};
use svapna_memory::{
    Action, Actor, Change as Edit, CommitId, Date, MemoryError, MemoryReader, MemoryRepo, NodeId,
    Scope, WriteInputs,
};
use svapna_store::{ChatId, Clock, RunId, parse_rfc3339, rfc3339_utc};

use crate::h::*;
use crate::nodes::{PA, PB, project, with_line};
use crate::own::*;

pub const CH1: &str = "0b7e1c52-4a3d-4f0e-9b61-7c2d8e9f0a11";
pub const CH2: &str = "1c8f2d63-5b4e-4a1f-8c72-8d3e9f0a1b22";
pub const CH3: &str = "2d903e74-6c5f-4b20-9d83-9e4f0a1b2c33";
pub const TK1: &str = "3ea14f85-7d60-4c31-ae94-af501b2c3d44";
pub const TK2: &str = "4fb25096-8e71-4d42-bfa5-b0612c3d4e55";

/// Nodes; the night's own is `NEW`, since M1's fixture has a tombstone called `t5v6w7y8`.
pub const K3: &str = "k3m9q2xa";
pub const P8: &str = "p8d2r7wc";
pub const NEW: &str = "b4c5d6f7";

pub const C1: &str = "c0000001";
pub const C2: &str = "c0000002";
pub const C3: &str = "c0000003";
pub const C4: &str = "c0000004";
pub const C5: &str = "c0000005";
pub const C6: &str = "c0000006";
pub const W1: &str = "w0000001";
pub const W2: &str = "w0000002";
pub const W3: &str = "w0000003";

/// The text every fixture's words hold, and no ledger line, commit message or diagnostics line may (QUIET).
pub const MARK: &str = "DREAM-TEXT";

/// FC's start, 23 Dec 03:30 in `Asia/Kolkata`.
pub const T0: &str = "2026-12-22T22:00:00.000Z";
pub const TODAY: &str = "2026-12-23";
pub const KOLKATA: i32 = 19_800;

pub fn time(text: &str) -> SystemTime {
    parse_rfc3339(text).unwrap_or_else(|| panic!("not a time: {text}"))
}

/// The clock FC: stopped, and moved forward and back by the test.
pub struct Fc(Mutex<(SystemTime, i32)>);

impl Fc {
    pub fn new() -> Self {
        Self(Mutex::new((time(T0), KOLKATA)))
    }

    pub fn set(&self, text: &str) {
        self.0.lock().expect("clock").0 = time(text);
    }

    pub fn forward(&self, by: Duration) {
        self.0.lock().expect("clock").0 += by;
    }

    pub fn text(&self) -> String {
        rfc3339_utc(self.now())
    }
}

impl Clock for Fc {
    fn now(&self) -> SystemTime {
        self.0.lock().expect("clock").0
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        self.0.lock().expect("clock").1
    }
}

type Act = Arc<dyn Fn() + Send + Sync>;
type MakeFault = Arc<dyn Fn() -> Fault + Send + Sync>;

#[derive(Default)]
struct Heard {
    log: Vec<String>,
    /// How a line starts, what then goes wrong, and how often still.
    faults: Vec<(String, MakeFault, usize)>,
    acts: Vec<(String, Act)>,
}

/// SEAM-FS and SEAM-GATE: one line for each file operation of dream state, each of its steps and each of memory's, in order; a test names a line by how it starts.
#[derive(Clone)]
pub struct Seam {
    home: PathBuf,
    heard: Arc<Mutex<Heard>>,
}

impl Seam {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            heard: Arc::default(),
        }
    }

    /// A path below `dreams\` as the log names it: a run's folder is `R`, and a path elsewhere starts with `~`.
    pub fn name(&self, path: &Path) -> String {
        let inside = path.strip_prefix(self.home.join("dreams"));
        let (start, rest) = match inside {
            Ok(rest) => ("", rest),
            Err(_) => ("~", path.strip_prefix(&self.home).unwrap_or(path)),
        };
        let parts: Vec<String> = rest
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .map(|part| match part {
                part if RunId::parse(&part).is_ok() => "R".to_owned(),
                part if part.starts_with(PA) => part.replacen(PA, "PA", 1),
                part if part.starts_with(PB) => part.replacen(PB, "PB", 1),
                part => part,
            })
            .collect();
        let name = format!("{start}{}", parts.join("/"));
        if name.is_empty() {
            ".".to_owned()
        } else {
            name
        }
    }

    fn hear(&self, line: String) -> Option<Fault> {
        let (fault, acts) = {
            let mut heard = self.heard.lock().expect("seam");
            let mut faults = heard.faults.iter_mut();
            let fault = faults.find(|(what, _, left)| *left > 0 && line.starts_with(what.as_str()));
            let fault = fault.map(|(_, make, left)| {
                *left -= 1;
                Arc::clone(make)
            });
            let acts = heard.acts.iter().filter(|(what, _)| line.starts_with(what));
            let acts: Vec<Act> = acts.map(|(_, act)| Arc::clone(act)).collect();
            heard.log.push(line);
            (fault, acts)
        };
        for act in acts {
            act();
        }
        fault.map(|make| make())
    }

    pub fn dreams(&self) -> Seams {
        let (files, steps) = (self.clone(), self.clone());
        Seams {
            before_file: Some(Arc::new(move |path, op| {
                let name = files.name(path);
                files.hear(match op {
                    FileOp::MakeFolder => format!("mkdir {name}"),
                    FileOp::List => format!("list {name}"),
                    FileOp::Read { from } => format!("read {name} @{from}"),
                    FileOp::Write { len } => format!("write {name} {len}"),
                    FileOp::Append { lines } => format!("append {name} {lines}"),
                    FileOp::Rename { to } => format!("rename {}", files.name(to)),
                    FileOp::Delete => format!("delete {name}"),
                })
            })),
            after_step: Some(Arc::new(move |step| {
                let line = match step {
                    Step::FolderMade(path) => format!("made {}", steps.name(path)),
                    Step::TempWritten(path) => format!("temp {}", steps.name(path)),
                    Step::Placed(path) => format!("placed {}", steps.name(path)),
                    Step::Appended(path) => format!("appended {}", steps.name(path)),
                    Step::PartKept(path) => format!("part {}", steps.name(path)),
                    Step::Deleted(path) => format!("deleted {}", steps.name(path)),
                    Step::SetAside(path) => format!("aside {}", steps.name(path)),
                    Step::Built => "built".to_owned(),
                    Step::Checked => "checked".to_owned(),
                    Step::Decided(_) => "decided".to_owned(),
                    Step::Published => "published".to_owned(),
                };
                assert!(steps.hear(line).is_none(), "a step can't fail");
            })),
            run_id: None,
            item_id: None,
            told: None,
        }
    }

    pub fn memory(&self) -> svapna_memory::Seams {
        let seam = self.clone();
        svapna_memory::Seams {
            after_step: Some(Arc::new(move |step| {
                let _ = seam.hear(format!("memory {step:?}"));
            })),
            write_timeout: None,
        }
    }

    /// Makes every operation whose line starts so end like this, until [`Seam::calm`].
    pub fn fault(&self, what: &str, make: impl Fn() -> Fault + Send + Sync + 'static) {
        self.fault_times(what, usize::MAX, make);
    }

    /// The same, only the first `times` times.
    pub fn fault_times(
        &self,
        what: &str,
        times: usize,
        make: impl Fn() -> Fault + Send + Sync + 'static,
    ) {
        let mut heard = self.heard.lock().expect("seam");
        heard.faults.push((what.to_owned(), Arc::new(make), times));
    }

    /// A full disk.
    pub fn refuse(&self, what: &str) {
        self.fault(what, || Fault::Refuse(full()));
    }

    /// Only the first bytes are stored.
    pub fn keep(&self, what: &str, bytes: usize) {
        self.fault(what, move || Fault::Keep(bytes));
    }

    /// Runs `act` each time a line starts so.
    pub fn on(&self, what: &str, act: impl Fn() + Send + Sync + 'static) {
        let mut heard = self.heard.lock().expect("seam");
        heard.acts.push((what.to_owned(), Arc::new(act)));
    }

    /// A gate at the first line that starts so.
    pub fn gate(&self, what: &str) -> Gate {
        let gate = Gate::default();
        let at = gate.clone();
        self.on(what, move || at.pass());
        gate
    }

    /// No faults, acts or gates from here on.
    pub fn calm(&self) {
        let mut heard = self.heard.lock().expect("seam");
        heard.faults.clear();
        heard.acts.clear();
    }

    /// No acts or gates from here on.
    pub fn drop_acts(&self) {
        self.heard.lock().expect("seam").acts.clear();
    }

    /// Every line since the last time this was asked.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.heard.lock().expect("seam").log)
    }

    /// The same, only what changes a file.
    pub fn changes(&self) -> Vec<String> {
        let mut log = self.take();
        log.retain(|line| !line.starts_with("read ") && !line.starts_with("list "));
        log
    }

    /// Fails unless nothing was written, renamed or deleted since the last time.
    pub fn assert_still(&self, what: &str) {
        let log = self.changes();
        let still = log.iter().all(|line| line.starts_with("memory "));
        assert!(still, "{what}: {log:?}");
    }
}

/// `ERROR_DISK_FULL`, which nothing tries again.
pub fn full() -> io::Error {
    io::Error::from_raw_os_error(112)
}

/// The first word and the name of a log line, without its numbers.
pub fn plain(log: &[String]) -> Vec<String> {
    let words = |line: &String| {
        let mut words = line.split(' ');
        let first = words.next().unwrap_or_default().to_owned();
        words
            .next()
            .map_or(first.clone(), |name| format!("{first} {name}"))
    };
    log.iter().map(words).collect()
}

/// A svapna home; the folder goes with it.
pub struct Home {
    pub lab: Lab,
    pub fc: Arc<Fc>,
    run: Option<RunId>,
}

type Ready = OnceLock<(Files, RunId)>;

impl Home {
    pub fn of(lab: Lab) -> Self {
        Self {
            lab,
            fc: Arc::new(Fc::new()),
            run: None,
        }
    }

    /// A trusted memory at `B0`, and no dream state yet.
    pub fn new(label: &str) -> Self {
        Self::of(Lab::trusted(label))
    }

    /// No memory at all, for what needs no git.
    pub fn bare(label: &str) -> Self {
        Self::of(Lab::empty(label))
    }

    /// The same with SEED.
    pub fn bare_seeded(label: &str) -> Self {
        let home = Self::bare(label);
        for (name, text) in before_files() {
            put(&home.d().join(name), text);
        }
        home
    }

    /// A trusted memory and SEED.
    pub fn seeded(label: &str) -> Self {
        let home = Self::new(label);
        for (name, text) in before_files() {
            put(&home.d().join(name), text);
        }
        home
    }

    /// A trusted memory, SEED, and an open run at `T0` with one answer in each trace, as svapna made them.
    pub fn begun(label: &str) -> Self {
        let mut home = Self::new(label);
        home.run = Some(home.fill_begun());
        home
    }

    /// The same without a memory.
    pub fn bare_begun(label: &str) -> Self {
        let mut home = Self::bare(label);
        home.run = Some(home.fill_begun());
        home
    }

    fn fill_begun(&self) -> RunId {
        static READY: Ready = OnceLock::new();
        let (files, run) = READY.get_or_init(|| {
            let home = Self::new("ready");
            let w = home.open();
            w.change(By::User, |_| seed()).expect("SEED");
            let run = w.begin(Trigger::Schedule).expect("begin");
            answers(&run);
            let id = run.id().clone();
            (files_below(&home.d()), id)
        });
        for (name, bytes) in files {
            put(&self.d().join(name), bytes);
        }
        run.clone()
    }

    /// The only run in the home becomes the fixture's.
    pub fn adopt(&mut self) {
        let runs = std::fs::read_dir(self.d().join("runs")).expect("runs");
        let names = runs.map(|e| {
            e.expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        });
        let names: Vec<_> = names.collect();
        assert_eq!(names.len(), 1, "{names:?}");
        self.run = Some(RunId::parse(&names[0]).expect("a run id"));
    }

    /// A copy of the home as it is now, with a clock of its own.
    pub fn twin(&self, label: &str) -> Self {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).expect("a folder");
            for entry in std::fs::read_dir(from).expect("a folder") {
                let entry = entry.expect("an entry");
                let to = to.join(entry.file_name());
                if entry.file_type().expect("its type").is_dir() {
                    copy(&entry.path(), &to);
                } else {
                    std::fs::copy(entry.path(), to).expect("a file");
                }
            }
        }
        let mut lab = Lab::empty(label);
        lab.mem = self.lab.mem.clone();
        copy(&self.lab.home, &lab.home);
        let twin = Self::of(lab);
        twin.fc.set(&self.fc.text());
        Self {
            run: self.run.clone(),
            ..twin
        }
    }

    /// Another process's home, which must not be deleted here.
    pub fn at(dir: &Path, base: CommitId, now: &str) -> std::mem::ManuallyDrop<Self> {
        let mem = Mem {
            commit: base,
            files: BTreeMap::new(),
        };
        let lab = Lab {
            dir: dir.to_path_buf(),
            home: dir.join("home"),
            mem,
        };
        let home = Self::of(lab);
        home.fc.set(now);
        std::mem::ManuallyDrop::new(home)
    }

    /// The open run a fixture began.
    pub fn run(&self) -> &RunId {
        self.run.as_ref().expect("a run")
    }

    /// `dreams\`.
    pub fn d(&self) -> PathBuf {
        self.lab.home.join("dreams")
    }

    /// A file of dream state by the name the log gives it.
    pub fn file(&self, name: &str) -> PathBuf {
        let mut path = self.d();
        for part in name.split('/').filter(|part| *part != ".") {
            path.push(match part {
                "R" => self.run().as_str().to_owned(),
                part => part.replacen("PA", PA, 1).replacen("PB", PB, 1),
            });
        }
        path
    }

    pub fn text(&self, name: &str) -> String {
        let path = self.file(name);
        let read = std::fs::read_to_string(&path);
        read.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub fn has(&self, name: &str) -> bool {
        self.file(name).symlink_metadata().is_ok()
    }

    pub fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
        put(&self.file(name), bytes);
    }

    /// Everything in `dreams\`, links not followed.
    pub fn snap(&self) -> Snapped {
        if self.d().exists() {
            snap(&self.d())
        } else {
            Snapped::new()
        }
    }

    /// Everything in svapna home.
    pub fn snap_home(&self) -> Snapped {
        snap(&self.lab.home)
    }

    /// Every file of dream state but the snapshot and the run folders, as text.
    pub fn files(&self) -> Texts {
        self.texts(|name| !name.starts_with("runs/") && name != "ledger.snapshot.json")
    }

    /// The files of one run's folder.
    pub fn run_files(&self, run: &RunId) -> Texts {
        let start = format!("runs/{run}/");
        let all = self.texts(|name| name.starts_with(&start)).into_iter();
        all.map(|(name, text)| (name[start.len()..].to_owned(), text))
            .collect()
    }

    fn texts(&self, wanted: impl Fn(&str) -> bool) -> Texts {
        if !self.d().exists() {
            return Texts::new();
        }
        files_below(&self.d())
            .into_iter()
            .map(|(path, bytes)| (slash(&path), bytes))
            .filter(|(name, _)| wanted(name))
            .map(|(name, bytes)| (name, String::from_utf8_lossy(&bytes).into_owned()))
            .collect()
    }

    /// svapna's start on this home with the real git: memory's start steps are finished, dream state hasn't read anything.
    pub fn open(&self) -> World {
        self.open_as(|opening| opening)
    }

    /// The same where git is missing, so memory is unavailable.
    #[expect(
        clippy::redundant_closure_for_method_calls,
        reason = "the method by name has one lifetime, and `open_as` wants any"
    )]
    pub fn open_no_git(&self) -> World {
        self.open_as(|opening| opening.no_git())
    }

    pub fn open_as(&self, how: impl FnOnce(Opening<'_>) -> Opening<'_>) -> World {
        let world = self.starting(how);
        let _ = world.mem.status();
        world
    }

    /// The same, without waiting for memory's start steps.
    pub fn starting(&self, how: impl FnOnce(Opening<'_>) -> Opening<'_>) -> World {
        self.starting_with(how, |seams| seams)
    }

    pub fn starting_with(
        &self,
        how: impl FnOnce(Opening<'_>) -> Opening<'_>,
        more: impl FnOnce(Seams) -> Seams,
    ) -> World {
        let seam = Seam::new(&self.lab.home);
        let mem = how(self.lab.opening().seams(seam.memory())).open();
        let OpenRepo {
            repo, reader, hook, ..
        } = mem;
        let mem = Arc::new(repo);
        let clock: Arc<dyn Clock> = self.fc.clone();
        let seams = more(seam.dreams());
        let home = self.lab.home.clone();
        let dreams = DreamState::open_with(home, clock, Arc::clone(&mem), seams);
        World {
            dreams: Arc::new(dreams),
            mem,
            reader,
            hook,
            seam,
        }
    }
}

pub type Snapped = BTreeMap<String, (String, Vec<u8>)>;

/// svapna running on a home: its memory, and dream state on it.
pub struct World {
    pub dreams: Arc<DreamState>,
    pub mem: Arc<MemoryRepo>,
    pub reader: Arc<MemoryReader>,
    pub hook: Arc<Hook>,
    pub seam: Seam,
}

impl Deref for World {
    type Target = DreamState;

    fn deref(&self) -> &DreamState {
        &self.dreams
    }
}

impl World {
    /// Memory's trusted commit.
    pub fn at(&self) -> CommitId {
        self.mem.status().last.expect("a trusted commit")
    }

    /// The user's own edit of memory.
    pub fn user_edit(&self, text: &str) -> CommitId {
        let made = self.mem.write(
            &one(text),
            self.at(),
            &WriteInputs::default(),
            Actor::User,
            Action::Edit,
        );
        made.expect("the user's edit")
    }

    /// The open run and NIGHT on memory's trusted commit.
    pub fn commit_night(&self, memory: bool) -> (Run, Result<Committed, DreamError>) {
        let run = self.begin(Trigger::Schedule).expect("begin");
        let done = run.commit(self.at(), |_| Ok(night(memory)));
        (run, done)
    }

    pub fn accept(&self) -> CommitId {
        let status = self.mem.status();
        let inputs = WriteInputs::default();
        let made = self.mem.acknowledge(status.live, status.last, &inputs);
        made.expect("the acknowledge")
    }

    pub fn put_back(&self) {
        let status = self.mem.status();
        self.mem
            .revert(status.live, status.last)
            .expect("the revert");
    }
}

pub fn chat(text: &str) -> ChatId {
    ChatId::parse(text).expect("a chat id")
}

pub fn day(text: &str) -> Date {
    Date::parse(text).expect("a day")
}

pub fn node_id(text: &str) -> NodeId {
    NodeId::parse(text).expect("a node id")
}

pub fn pa() -> Scope {
    project(PA)
}

pub fn pb() -> Scope {
    project(PB)
}

pub fn event(key: impl Into<String>, event: Event) -> Change {
    Change::Event {
        key: key.into(),
        event,
    }
}

pub fn watermark(chat_id: &str, seq: u64) -> Change {
    let mark = Event::Watermark {
        chat: chat(chat_id),
        seq,
    };
    event(format!("watermark:{chat_id}:{seq}"), mark)
}

pub fn score_set(key: &str, node: &str, value: u32) -> Change {
    let set = Event::ScoreSet {
        node: node_id(node),
        value,
        day: day(TODAY),
    };
    event(format!("scoreSet:{node}:{key}"), set)
}

pub fn score(key: &str, node: &str, delta: i64) -> Change {
    let by = Event::Score {
        node: node_id(node),
        delta,
        day: day(TODAY),
    };
    event(format!("score:{node}:{key}"), by)
}

pub fn bench(key: &str, node: &str, state: BenchState, until: Option<&str>) -> Change {
    let on = Event::Bench {
        node: node_id(node),
        state,
        since: day(TODAY),
        from: day(TODAY),
        until: until.map(day),
    };
    event(format!("bench:{node}:{key}"), on)
}

pub fn strike(node: &str, task: &str) -> Change {
    let blame = Event::Strike {
        node: node_id(node),
        task: task.to_owned(),
        day: day(TODAY),
    };
    event(format!("strike:{node}:{task}"), blame)
}

pub fn source(node: &str, chat_id: &str, task: &str, message: u64) -> Change {
    let from = Event::Source {
        node: node_id(node),
        chat: chat(chat_id),
        task: Some(task.to_owned()),
        message,
        day: day(TODAY),
        origin: Origin::Typed,
    };
    event(format!("source:{node}:{chat_id}:{message}"), from)
}

pub fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

/// An item whose words are the marker and `text`.
pub fn item(id: &str, text: &str) -> Item {
    object(json!({ "chats": [CH1], "id": id, "text": format!("{MARK} {text}") }))
}

pub fn put_item(store: ItemStore, scope: Scope, id: &str, text: &str) -> Change {
    Change::Put {
        store,
        scope,
        id: node_id(id),
        item: item(id, text),
    }
}

pub fn remove_item(store: ItemStore, scope: Scope, id: &str) -> Change {
    Change::Remove {
        store,
        scope,
        id: node_id(id),
    }
}

pub fn candidate(scope: Scope, id: &str) -> Change {
    put_item(ItemStore::Candidates, scope, id, id)
}

pub fn waiting(scope: Scope, id: &str) -> Change {
    put_item(ItemStore::Pending, scope, id, id)
}

/// SEED as a list of changes.
pub fn seed() -> Vec<Change> {
    vec![
        score_set("seed", K3, 50_000),
        watermark(CH1, 10),
        candidate(pa(), C1),
        candidate(pa(), C2),
        candidate(pb(), C3),
        candidate(Scope::User, C4),
        waiting(pa(), W1),
        waiting(Scope::User, W2),
    ]
}

/// NIGHT's changes of dream state.
pub fn night_changes() -> Vec<Change> {
    let (candidates, pending) = (ItemStore::Candidates, ItemStore::Pending);
    vec![
        watermark(CH1, 25),
        score_set("night", NEW, 25_000),
        score("night", K3, -125),
        bench("night", NEW, BenchState::Probation, Some("2026-12-29")),
        strike(P8, TK1),
        source(NEW, CH1, TK1, 12),
        remove_item(candidates, pa(), C1),
        candidate(pa(), C5),
        remove_item(candidates, pb(), C3),
        candidate(Scope::User, C6),
        remove_item(pending, pa(), W1),
        waiting(Scope::User, W3),
    ]
}

/// The night's node: the heading of a kind with its fixed text, the only memory a dream may add to `nodes/` (V2.5 D3 CK9).
pub fn night_node() -> String {
    let text = crate::nodes::N_DREAM.replace("zzzzzzzz", NEW);
    let (head, _) = text.split_once("[[evidence]]").expect("evidence");
    let holds = "holds = \"projectConvention\"\nauthor = \"dream\"\n";
    let lines = [
        ("v", "v = 2\n"),
        ("title", "title = \"Project conventions\"\n"),
        ("kind", "kind = \"index\"\n"),
        (
            "summary",
            "summary = \"Rules and habits of this project.\"\n",
        ),
        ("openWhen", "openWhen = \"adding or changing code here\"\n"),
        ("model", ""),
        ("author", holds),
    ];
    let head = lines
        .into_iter()
        .fold(head.to_owned(), |head, (key, line)| {
            with_line(&head, key, line)
        });
    format!("{head}+++\n")
}

/// A new benched memory of a dream's in the user scope.
pub fn benched(id: &str) -> Edit {
    let text = crate::nodes::N_DREAM.replace("zzzzzzzz", id);
    let text = text.replace("NODE-TEXT-13", &format!("NODE-TEXT {id}"));
    let text = with_line(&text, "v", "v = 2\n");
    let text = with_line(&text, "kind", "kind = \"userPreference\"\n");
    let text = with_line(&text, "scope", "scope = \"user\"\n");
    let text = text.replace("source = \"repo\"", "source = \"userTyped\"");
    set(&format!("user/bench/{id}.md"), text)
}

/// The night's node, and its parent that names it.
pub fn night_edits() -> Vec<Edit> {
    let root = links(crate::nodes::ROOT_PROJECT, &[K3, "zzzzzzzz", NEW]);
    vec![
        set(&format!("projects/{PA}/nodes/{NEW}.md"), night_node()),
        set(&format!("projects/{PA}/root.md"), root),
    ]
}

pub fn edits(changes: Vec<Edit>) -> MemoryChanges {
    MemoryChanges {
        changes,
        inputs: WriteInputs::default(),
    }
}

pub fn note() -> Map<String, Value> {
    object(json!({ "text": format!("{MARK} note") }))
}

/// NIGHT-M or NIGHT-0.
pub fn night(memory: bool) -> Night {
    Night {
        changes: night_changes(),
        memory: memory.then(|| edits(night_edits())),
        note: Some(note()),
    }
}

/// Dream state changes alone.
pub fn only(changes: Vec<Change>) -> Night {
    Night {
        changes,
        ..Night::default()
    }
}

pub fn answer(text: &str) -> Map<String, Value> {
    object(json!({ "text": format!("{MARK} {text}") }))
}

/// NIGHT's two answers.
pub fn answers(run: &Run) {
    let store = |trace, key: &str| run.append(trace, key, &[chat(CH1)], answer(key));
    store(Trace::Observations, "o1").expect("o1");
    store(Trace::Debates, "d1").expect("d1");
}

/// Fails unless both answers are still there (PAID).
pub fn assert_paid(what: &str, run: &Run) {
    for (trace, key) in [(Trace::Observations, "o1"), (Trace::Debates, "d1")] {
        let stored = run
            .stored(trace, key)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(stored, Some(answer(key)), "{what}: {key}");
    }
}

/// One ledger line's exact bytes.
pub fn line(key: &str, at: &str, by: &str, event: &str) -> String {
    format!("{{\"v\":1,\"key\":\"{key}\",\"at\":\"{at}\",\"by\":\"{by}\",\"event\":{event}}}\n")
}

/// An items file's exact bytes.
pub fn items_text(ids: &[&str]) -> String {
    let items: Vec<String> = ids
        .iter()
        .map(|id| {
            format!("\"{id}\":{{\"chats\":[\"{CH1}\"],\"id\":\"{id}\",\"text\":\"{MARK} {id}\"}}")
        })
        .collect();
    format!("{{\"v\":1,\"items\":{{{}}}}}", items.join(","))
}

pub fn seed_lines() -> String {
    let set =
        format!("{{\"kind\":\"scoreSet\",\"node\":\"{K3}\",\"value\":50000,\"day\":\"{TODAY}\"}}");
    let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH1}\",\"seq\":10}}");
    line(&format!("scoreSet:{K3}:seed"), T0, "user", &set)
        + &line(&format!("watermark:{CH1}:10"), T0, "user", &mark)
}

/// The night's six lines, by this run at this time.
pub fn night_lines(run: &str, at: &str) -> String {
    let d = TODAY;
    [
        (
            format!("watermark:{CH1}:25"),
            format!("{{\"kind\":\"watermark\",\"chat\":\"{CH1}\",\"seq\":25}}"),
        ),
        (
            format!("scoreSet:{NEW}:night"),
            format!("{{\"kind\":\"scoreSet\",\"node\":\"{NEW}\",\"value\":25000,\"day\":\"{d}\"}}"),
        ),
        (
            format!("score:{K3}:night"),
            format!("{{\"kind\":\"score\",\"node\":\"{K3}\",\"delta\":-125,\"day\":\"{d}\"}}"),
        ),
        (
            format!("bench:{NEW}:night"),
            format!(
                "{{\"kind\":\"bench\",\"node\":\"{NEW}\",\"state\":\"probation\",\"since\":\"{d}\",\"from\":\"{d}\",\"until\":\"2026-12-29\"}}"
            ),
        ),
        (
            format!("strike:{P8}:{TK1}"),
            format!("{{\"kind\":\"strike\",\"node\":\"{P8}\",\"task\":\"{TK1}\",\"day\":\"{d}\"}}"),
        ),
        (
            format!("source:{NEW}:{CH1}:12"),
            format!(
                "{{\"kind\":\"source\",\"node\":\"{NEW}\",\"chat\":\"{CH1}\",\"task\":\"{TK1}\",\"message\":12,\"day\":\"{d}\",\"origin\":\"typed\"}}"
            ),
        ),
    ]
    .iter()
    .map(|(key, event)| line(key, at, run, event))
    .collect()
}

/// The night's changes as `result.json` holds them.
fn change_texts() -> Vec<String> {
    let mut texts: Vec<String> = night_lines("x", "x")
        .lines()
        .map(|line| {
            let line: Value = serde_json::from_str(line).expect("a line");
            let event = night_lines("x", "x");
            let key = line["key"].as_str().expect("a key").to_owned();
            let from = event.find(&format!("\"key\":\"{key}\"")).expect("the line");
            let event = event[from..].lines().next().expect("a line");
            let event = event.split_once("\"event\":").expect("an event").1;
            let event = event.strip_suffix('}').expect("the line's end");
            format!("{{\"op\":\"event\",\"key\":\"{key}\",\"event\":{event}}}")
        })
        .collect();
    let put = |store: &str, scope: &str, id: &str| {
        let item = format!("{{\"chats\":[\"{CH1}\"],\"id\":\"{id}\",\"text\":\"{MARK} {id}\"}}");
        format!(
            "{{\"op\":\"put\",\"store\":\"{store}\",\"scope\":\"{scope}\",\"id\":\"{id}\",\"item\":{item}}}"
        )
    };
    let remove = |store: &str, scope: &str, id: &str| {
        format!("{{\"op\":\"remove\",\"store\":\"{store}\",\"scope\":\"{scope}\",\"id\":\"{id}\"}}")
    };
    texts.extend([
        remove("candidates", PA, C1),
        put("candidates", PA, C5),
        remove("candidates", PB, C3),
        put("candidates", "user", C6),
        remove("pending", PA, W1),
        put("pending", "user", W3),
    ]);
    texts
}

/// The exact `result.json` of this list of changes.
pub fn result_of(
    run: &RunId,
    base: CommitId,
    memory: bool,
    at: &str,
    changes: &[String],
) -> String {
    let changes = changes.join(",");
    format!(
        "{{\"v\":1,\"run\":\"{run}\",\"base\":\"{base}\",\"memory\":{memory},\"at\":\"{at}\",\"changes\":[{changes}]}}"
    )
}

/// NIGHT's exact `result.json`.
pub fn result_text(run: &RunId, base: CommitId, memory: bool) -> String {
    result_of(run, base, memory, T0, &change_texts())
}

pub fn meta_text(run: &RunId, trigger: &str, at: &str) -> String {
    format!(
        "{{\"v\":1,\"run\":\"{run}\",\"trigger\":\"{trigger}\",\"startedAt\":\"{at}\",\"ended\":null}}"
    )
}

pub fn dropped_text(run: &RunId, at: &str, ended: &str, why: &str) -> String {
    let ended = format!("\"ended\":{{\"at\":\"{ended}\",\"why\":\"{why}\"}}");
    meta_text(run, "schedule", at).replace("\"ended\":null", &ended)
}

pub fn applied_text(at: &str) -> String {
    format!("{{\"v\":1,\"at\":\"{at}\"}}")
}

pub fn note_text(run: &RunId) -> String {
    format!("{{\"v\":1,\"run\":\"{run}\",\"text\":\"{MARK} note\"}}")
}

/// One trace line's exact bytes.
pub fn answer_line(key: &str, text: &str) -> String {
    format!("{{\"v\":1,\"key\":\"{key}\",\"chats\":[\"{CH1}\"],\"text\":\"{MARK} {text}\"}}\n")
}

fn named(files: Vec<(String, String)>) -> Texts {
    files.into_iter().collect()
}

/// BEFORE: every file but the snapshot and the run's folder.
pub fn before_files() -> Texts {
    named(vec![
        ("ledger.jsonl".to_owned(), seed_lines()),
        (format!("candidates/{PA}.json"), items_text(&[C1, C2])),
        (format!("candidates/{PB}.json"), items_text(&[C3])),
        ("candidates/user.json".to_owned(), items_text(&[C4])),
        (format!("pending/{PA}.json"), items_text(&[W1])),
        ("pending/user.json".to_owned(), items_text(&[W2])),
    ])
}

/// AFTER: the same once the night is applied.
pub fn after_files(run: &RunId, at: &str) -> Texts {
    named(vec![
        (
            "ledger.jsonl".to_owned(),
            seed_lines() + &night_lines(run.as_str(), at),
        ),
        (format!("candidates/{PA}.json"), items_text(&[C2, C5])),
        ("candidates/user.json".to_owned(), items_text(&[C4, C6])),
        ("pending/user.json".to_owned(), items_text(&[W2, W3])),
    ])
}

/// The names in a run's folder while it is open with its answers.
pub const OPEN: [&str; 3] = ["debates.jsonl", "meta.json", "observations.jsonl"];

/// The names once it is applied.
pub const DONE: [&str; 5] = [
    "applied",
    "debates.jsonl",
    "meta.json",
    "note.json",
    "observations.jsonl",
];

fn names(files: &Texts) -> Vec<&str> {
    files.keys().map(String::as_str).collect()
}

impl Home {
    /// Fails unless dream state is BEFORE and the run is open with nothing left of a commit.
    pub fn assert_before(&self, what: &str) {
        assert_eq!(self.files(), before_files(), "{what}");
        assert_eq!(names(&self.run_files(self.run())), OPEN, "{what}");
    }

    /// Fails unless dream state is AFTER, by a night decided at `at`.
    pub fn assert_after_at(&self, what: &str, at: &str) {
        assert_eq!(self.files(), after_files(self.run(), at), "{what}");
        assert_eq!(names(&self.run_files(self.run())), DONE, "{what}");
    }

    pub fn assert_after(&self, what: &str) {
        self.assert_after_at(what, T0);
    }

    /// Leaves NIGHT decided and not applied: the run is in doubt.
    pub fn decide(&self, memory: bool) {
        let base = self.lab.mem.commit;
        self.write("runs/R/note.json", note_text(self.run()));
        self.write("runs/R/result.json", result_text(self.run(), base, memory));
    }

    /// Fails unless the files are BEFORE and the run is open with both answers, its note not shown.
    pub fn assert_open_again(&self, what: &str, w: &World) {
        assert_eq!(w.status(), svapna_dream::Status::Ready, "{what}");
        assert_eq!(self.files(), before_files(), "{what}");
        assert!(!self.has("runs/R/result.json"), "{what}: result.json");
        assert_eq!(w.note(self.run()).expect("note"), None, "{what}");
        let run = w
            .begin(Trigger::Now)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!((run.id(), run.resumed()), (self.run(), true), "{what}");
        assert_paid(what, &run);
    }

    /// Fails unless memory is at `B0`.
    pub fn assert_untouched(&self, what: &str) {
        assert_eq!(self.lab.live(), self.lab.mem.commit, "{what}");
    }

    /// Fails unless `live` is this run's one commit on `B0`, with exactly the night's files.
    pub fn assert_dreamt(&self, what: &str) {
        self.assert_dreamt_on(what, self.lab.live(), self.lab.mem.commit);
    }

    /// The same for a commit on any base.
    pub fn assert_dreamt_on(&self, what: &str, commit: CommitId, base: CommitId) {
        let parent = format!("parent {base}");
        let header = self.lab.header(commit);
        let parents: Vec<_> = header.iter().filter(|l| l.starts_with("parent")).collect();
        assert_eq!(parents, [&parent], "{what}");
        let message = self.lab.message(commit);
        let trailer = format!("\nSvapna-Dream-Run: {}\n", self.run());
        assert!(message.contains(&trailer), "{what}: {message}");
        assert!(!message.contains(MARK), "{what}: {message}");
        let mut want = self.lab.tree(base);
        for edit in night_edits() {
            let Edit::Put { path, bytes } = edit else {
                continue;
            };
            let entry = format!("100644 blob {}", object_id("blob", &bytes));
            want.insert(path.as_str().to_owned(), entry);
        }
        assert_eq!(self.lab.tree(commit), want, "{what}");
    }

    /// Fails unless the state read with the snapshot is the one read without it.
    pub fn assert_snapshot(&self, what: &str) {
        let with = self
            .open_no_git()
            .read()
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let snapshot = self.file("ledger.snapshot.json");
        let bytes = std::fs::read(&snapshot).unwrap_or_else(|e| panic!("{what}: {e}"));
        std::fs::remove_file(&snapshot).expect("the snapshot");
        let without = self.open_no_git().read().expect("the whole ledger");
        put(&snapshot, bytes);
        assert_eq!(with, without, "{what}: the snapshot");
    }

    /// Fails if a word of a user, an agent or a model is in the ledger, its torn lines or the snapshot (QUIET).
    pub fn assert_quiet(&self, what: &str) {
        for name in ["ledger.jsonl", "ledger.jsonl.torn", "ledger.snapshot.json"] {
            let text = std::fs::read(self.d().join(name)).unwrap_or_default();
            let text = String::from_utf8_lossy(&text);
            assert!(!text.contains(MARK), "{what}: {name}");
        }
    }

    pub fn damaged(&self, name: &str) -> Reason {
        Reason::Damaged {
            path: self.file(name),
            line: None,
        }
    }

    pub fn damaged_line(&self, name: &str, line: usize) -> Reason {
        Reason::Damaged {
            path: self.file(name),
            line: Some(line),
        }
    }

    pub fn newer(&self, name: &str) -> Reason {
        Reason::NewerFormat {
            path: self.file(name),
        }
    }

    pub fn linked(&self, name: &str) -> Reason {
        Reason::GuardFailed {
            path: self.file(name),
        }
    }
}

/// Fails unless the call says dream state is unavailable for this reason.
pub fn assert_unavailable<T>(what: &str, got: Result<T, DreamError>, want: &Reason) {
    match got.map(|_| ()) {
        Err(DreamError::Unavailable { reason }) => assert_eq!(reason, *want, "{what}"),
        other => panic!("{what}: expected unavailable, got {other:?}"),
    }
}

/// Fails unless an earlier outcome stands in the way, this run's.
pub fn assert_unapplied<T>(what: &str, got: Result<T, DreamError>, want: Option<&RunId>) {
    match got.map(|_| ()) {
        Err(DreamError::Unapplied { run }) => assert_eq!(run.as_ref(), want, "{what}"),
        other => panic!("{what}: expected unapplied, got {other:?}"),
    }
}

/// Fails unless this file couldn't be read or written.
pub fn assert_io<T>(what: &str, got: Result<T, DreamError>, want: &Path) {
    match got.map(|_| ()) {
        Err(DreamError::Io { path }) => assert_eq!(path, want, "{what}"),
        other => panic!("{what}: expected io, got {other:?}"),
    }
}

pub fn assert_ended<T>(what: &str, got: Result<T, DreamError>) {
    let got = got.map(|_| ());
    assert!(matches!(got, Err(DreamError::Ended)), "{what}: {got:?}");
}

/// Memory's error behind a refusal.
pub fn memory_error<T>(what: &str, got: Result<T, DreamError>) -> MemoryError {
    match got.map(|_| ()) {
        Err(DreamError::Memory(error)) => error,
        other => panic!("{what}: expected memory's error, got {other:?}"),
    }
}

/// Every reason that `status`, `read`, `runs`, `begin`, `change`, `recover` and `spent` give is this one, and `f` isn't called.
pub fn assert_all_unavailable(what: &str, w: &World, want: &Reason) {
    let status = svapna_dream::Status::Unavailable {
        reason: want.clone(),
    };
    assert_eq!(w.status(), status, "{what}: status");
    assert_unavailable(&format!("{what}: read"), w.read(), want);
    assert_unavailable(&format!("{what}: runs"), w.runs(), want);
    assert_unavailable(&format!("{what}: recover"), w.recover(), want);
    assert_unavailable(&format!("{what}: begin"), w.begin(Trigger::Now), want);
    let change = w.change(By::User, |_| panic!("{what}: `f` was called"));
    assert_unavailable(&format!("{what}: change"), change, want);
    assert_eq!(w.status(), status, "{what}: status afterwards");
}
