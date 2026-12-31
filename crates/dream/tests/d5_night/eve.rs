//! A whole night over a real memory: grouping, everything asked after it, and its commit, with what must hold after every one of them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use svapna_dream::bench::Making;
use svapna_dream::debate::LOGIC;
use svapna_dream::grouping::{
    Candidate, Learned, Library, Night, Place, Proof, Rejection, Standing,
};
use svapna_dream::reading::{Kind, Observation};
use svapna_dream::scores::Facts;
use svapna_dream::{
    BenchState, Built, Change, Days, DreamState, EndReason, Evening, Event, Found, ItemStore, Left,
    Lent, NightEnd, NodeState, Noted, Origin, Run, Settled, Settling, Shelf, State, Stop, WaitsFor,
    approved_hash, ended_days, night_of,
};
use svapna_memory::{
    Action, Actor, Change as Edit, CodeRef, CommitId, Date, DeleteReason, Evidence, Format,
    Kind as FileKind, NodeFile, NodeId, PathKind, RedactionValues, RefResult, RefResults, RefState,
    Scope, Timestamp, Tombstone, TreeView as _, Unchecked, WriteInputs,
};
use svapna_store::{Clock as _, ProjectId};

use crate::build::{Files, PC, code_ref, dream, evidence, n, opens, short};
use crate::h::{From, Lab, NewCommit, Template, Texts, far, put_file};
use crate::lab::{Home, Seam, World, node_id};
use crate::mind::{Mind, fix_of, what, written};
use crate::nodes::{PA, PB, t0};
use crate::own::problem;
use crate::rec::{prj, tk};
use crate::rig::{A, MODEL, Rig, Sent};
use crate::say::*;

pub const PROJECTS: [(&str, &str); 3] = [("PA", PA), ("PB", PB), ("PC", PC)];

/// The project whose chat has this number: 1 to 19 are PA's, 21 to 29 PB's and 31 to 39 PC's.
pub fn project_of(chat: usize) -> &'static str {
    match chat {
        1..=19 => PA,
        21..=29 => PB,
        31..=39 => PC,
        other => panic!("no project has chat {other}"),
    }
}

/// Two typed sources of day n, in PA.
pub fn two(n: usize) -> String {
    format!("TK1 d{n} typed; TK2 d{n} typed @15:00")
}

pub fn short_of(project: &ProjectId) -> &'static str {
    let known = PROJECTS.iter().find(|(_, id)| *id == project.as_str());
    known.expect("a project").0
}

/// An observation in the project its chats belong to.
pub fn heard(fix: &Fix, sources: &str) -> Observation {
    let mut one = seen(fix, sources);
    let project = project_of(list(sources)[0].chat);
    if project != PA {
        // So that no two projects ask the same.
        let own = short_of(&prj(project)).to_lowercase();
        one.applies_when = format!("{} In {own}.", one.applies_when);
    }
    one.project = prj(project);
    one
}

fn name_of_project(project: &ProjectId) -> String {
    format!("the-{}", short_of(project).to_lowercase())
}

/// What a night knew when it began, and what it found out.
pub struct Tonight {
    pub run: Run,
    pub night: Night,
    pub found: Found,
    pub stop: Option<Stop>,
    pub library: Library,
    pub shelf: Shelf,
    pub day: Date,
    pub n: usize,
    seen: Vec<Observation>,
    before: Arc<State>,
    files: Files,
}

/// A night that is over.
pub struct Done {
    pub sent: Vec<Sent>,
    pub trace: Vec<(String, Value)>,
    pub noted: BTreeMap<String, Noted>,
    pub end: Option<NightEnd>,
    pub built: Vec<Built>,
}

impl Done {
    /// Who asked, in order: `GXASVOB`.
    pub fn asked(&self) -> String {
        self.sent.iter().map(|sent| sent.who).collect()
    }

    pub fn of(&self, who: &str) -> Vec<&Sent> {
        self.sent.iter().filter(|sent| sent.who == who).collect()
    }

    pub fn last(&self) -> &Built {
        self.built.last().expect("a build")
    }

    pub fn told(&self, start: &str) -> Vec<&Value> {
        let own = self.trace.iter().filter(|(key, _)| key.starts_with(start));
        own.map(|(_, line)| line).collect()
    }
}

/// What the checker refuses from here on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The changed file of this fixture in this scope.
    Of(&'static str, &'static str),
    /// This file when it changes, as `PA/root`.
    File(&'static str),
}

struct Program<'a> {
    values: &'a RedactionValues,
    no_code: bool,
    built: Mutex<Vec<Built>>,
}

impl Lent for Program<'_> {
    fn values(&self) -> Option<RedactionValues> {
        Some(self.values.clone())
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let mut results = RefResults::default();
        for (project, code) in refs {
            let result = if self.no_code {
                RefResult::Unchecked(Unchecked::NoCheckout)
            } else {
                RefResult::Present
            };
            results.insert(project, code, result);
        }
        results
    }

    fn look_at(&self, _: &ProjectId, _: CommitId, _: &[CodeRef]) -> Vec<RefState> {
        Vec::new()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        self.built.lock().expect("built").push(built.clone());
        None
    }
}

/// The nights' home.
pub struct Eve {
    pub rig: Rig,
    pub mind: Mind,
    /// Where words of the user still wait to be read, and from which day on.
    pub unheard: Vec<(Option<ProjectId>, Option<Date>)>,
    /// Whether nothing can say where the code is.
    pub no_code: bool,
    /// What reading and the labels change tonight.
    pub first: Vec<Change>,
    /// Memories that the user changed, so that SAMETEXT leaves them out.
    pub changed: BTreeSet<String>,
    /// The sources of what the user took off the list.
    pub forgotten: BTreeSet<String>,
    /// What the scores are worked out from; with it, the ledger says what each night touched.
    facts: Option<Facts>,
    refused: Arc<Mutex<Vec<Refused>>>,
}

impl Eve {
    /// A home with only the roots in its memory.
    pub fn new(label: &str) -> Self {
        Self::with(label, |_| {})
    }

    /// The same with more in it.
    pub fn with(label: &str, change: impl FnOnce(&mut Files)) -> Self {
        static ROOT: Template = Template::new();
        let mut files = Files::default();
        for scope in ["user", "PA", "PB", "PC"] {
            files.root(scope, []);
        }
        change(&mut files);
        let texts = || Texts::from([("user/root.md".to_owned(), String::new())]);
        let mut home = Home::of(Lab::copy(label, &ROOT, texts));
        let own = files.0.iter();
        let own = own.map(|(path, bytes)| put_file(path.as_str(), bytes));
        let commit = NewCommit::new(From::Nothing, "fixture", own.collect());
        home.lab.mem.commit = home.lab.import(&[commit])[0];
        home.lab.set_live(home.lab.mem.commit);
        home.lab.record(Some(home.lab.mem.commit), None);
        let eve = Self::on(home);
        eve.rig.put(files_known(&files));
        eve
    }

    fn on(home: Home) -> Self {
        let mut eve = Self {
            rig: Rig::on(home),
            mind: Mind::default(),
            unheard: Vec::new(),
            no_code: false,
            first: Vec::new(),
            changed: BTreeSet::new(),
            forgotten: BTreeSet::new(),
            facts: None,
            refused: Arc::default(),
        };
        let every: Vec<usize> = (0..=400).collect();
        eve.rig.active_in.insert(prj(PC), every);
        eve.listen();
        eve
    }

    /// From now on the ledger says what each night touched, as a real dream's does.
    pub fn tell_scores(&mut self) {
        self.facts = Some(Facts {
            model: "6a5ec930".to_owned(),
            ..Facts::default()
        });
    }

    /// Another home as this one is now.
    pub fn twin(&self, label: &str) -> Self {
        let mut twin = Self::on(self.rig.pc.nights.home.twin(label));
        twin.mind = self.mind.clone();
        twin.changed.clone_from(&self.changed);
        twin
    }

    /// A home that was copied while `other` was at work in it.
    pub fn reopened(home: Home, other: &Self) -> Self {
        let mut eve = Self::on(home);
        eve.mind = other.mind.clone();
        eve
    }

    pub fn restart(&mut self) {
        self.rig.restart();
        self.listen();
    }

    /// Another start, after which memory's commits have the time it is now, not the one of the fixture.
    pub fn restart_on_time(&mut self) {
        self.restart();
        let home = &self.rig.pc.nights.home;
        let seam = Seam::new(&home.lab.home);
        let open = home.lab.opening().seams(seam.memory()).open();
        let now = home.fc.now().duration_since(t0());
        open.clock.at(now.expect("after memory was made"));
        let mem = Arc::new(open.repo);
        let _ = mem.status();
        let at = home.lab.home.clone();
        let dreams = DreamState::open_with(at, home.fc.clone(), Arc::clone(&mem), seam.dreams());
        self.rig.pc.nights.w = World {
            dreams: Arc::new(dreams),
            mem,
            reader: open.reader,
            hook: open.hook,
            seam,
        };
        self.listen();
    }

    /// The active days of this project from here on.
    pub fn active(&mut self, project: &str, days: impl IntoIterator<Item = usize>) {
        let days = days.into_iter().collect();
        let own = PROJECTS.iter().find(|(name, _)| *name == project);
        self.rig.active_in.insert(prj(own.expect("one").1), days);
    }

    /// The checker refuses these from here on, and nothing else.
    pub fn refuse(&self, all: &[Refused]) {
        *self.refused.lock().expect("refused") = all.to_vec();
    }

    fn listen(&self) {
        let hook = &self.rig.pc.nights.w.hook;
        let (own, refused) = (Arc::downgrade(hook), Arc::clone(&self.refused));
        hook.during(move |new, old| {
            let refused = refused.lock().expect("refused").clone();
            let is_new = |path: &svapna_memory::MemoryPath| {
                let before = old.and_then(|old| old.bytes(path).ok());
                before != new.bytes(path).ok()
            };
            let changed = new.files().keys().filter(|path| is_new(path));
            let found = changed.filter(|path| {
                let at = short(path.as_str());
                refused.iter().any(|one| match one {
                    Refused::File(file) => at == *file,
                    Refused::Of(scope, name) => {
                        let is_file = matches!(path.kind(), PathKind::Node | PathKind::Bench);
                        let bytes = new.bytes(path).expect("a file");
                        let node = || NodeFile::parse(path, &bytes).expect("a node");
                        is_file && at.starts_with(scope) && what(&node().title) == *name
                    }
                })
            });
            let found = found.map(|path| problem("scripted", path.as_str()));
            own.upgrade().expect("the hook").find(found.collect());
        });
    }

    // Memory

    pub fn commit(&self) -> CommitId {
        self.rig.pc.nights.w.at()
    }

    pub fn files(&self) -> Files {
        let reader = &self.rig.pc.nights.w.reader;
        let tree = reader.tree_view(self.commit(), far()).expect("the tree");
        let paths = tree.files().keys();
        Files(
            paths
                .map(|path| (path.clone(), tree.bytes(path).expect("a file")))
                .collect(),
        )
    }

    /// The user at work in memory, through svapna's own write.
    pub fn user(&self, action: Action, change: impl FnOnce(&mut Files)) {
        let (old, refused) = (
            self.files(),
            std::mem::take(&mut *self.refused.lock().expect("one")),
        );
        let new = old.with(change);
        let is_new = |(path, bytes): &(_, &Vec<u8>)| old.0.get(*path) != Some(*bytes);
        let put = new.0.iter().filter(is_new);
        let put = put.map(|(path, bytes)| Edit::Put {
            path: path.clone(),
            bytes: bytes.clone(),
        });
        let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
        let gone = gone.map(|path| Edit::Remove { path: path.clone() });
        let changes: Vec<Edit> = put.chain(gone).collect();
        let inputs = WriteInputs {
            values: RedactionValues::default(),
            refs: Some(RefResults::default()),
        };
        let mem = &self.rig.pc.nights.w.mem;
        let made = mem.write(&changes, self.commit(), &inputs, Actor::User, action);
        made.unwrap_or_else(|e| panic!("the user's {action:?}: {e}"));
        *self.refused.lock().expect("one") = refused;
    }

    /// Where the memory of this fixture is, as `PA/bench/…`; it must be there once.
    pub fn path(&self, scope: &str, name: &str) -> String {
        let files = self.files();
        let own = files.0.iter().filter_map(|(path, bytes)| {
            let at = short(path.as_str());
            let is_file = matches!(path.kind(), PathKind::Node | PathKind::Bench);
            let is_own = is_file && at.starts_with(&format!("{scope}/"));
            let node = is_own.then(|| NodeFile::parse(path, bytes).expect("a node"))?;
            (self.what(&node.title) == name).then_some(at)
        });
        let own: Vec<String> = own.collect();
        assert_eq!(own.len(), 1, "{scope} {name}: {:?}", self.memory());
        own[0].clone()
    }

    pub fn file(&self, scope: &str, name: &str) -> NodeFile {
        self.files().node(&self.path(scope, name))
    }

    pub fn id(&self, scope: &str, name: &str) -> NodeId {
        self.file(scope, name).id
    }

    fn what(&self, title: &str) -> String {
        let known = self.mind.same.iter();
        let mut known = known.filter(|(text, _)| text.starts_with(&format!("{title}:")));
        known
            .next()
            .map_or_else(|| what(title), |(_, name)| (*name).to_owned())
    }

    /// Every memory and tombstone: `PA bench PNPM`, `user root SHORT`, `PA below TABS`, `PA gone LOGS dropped`; no index and no root.
    pub fn memory(&self) -> Vec<String> {
        let files = self.files();
        let mut all = Vec::new();
        for (path, bytes) in &files.0 {
            let at = short(path.as_str());
            let (scope, _) = at.split_once('/').expect("a scope");
            let (place, title, more) = match path.kind() {
                PathKind::Root => continue,
                PathKind::Tombstone => {
                    let stone = Tombstone::parse(path, bytes).expect("a tombstone");
                    let why: Vec<&str> = stone.reason.iter().copied().map(word_of).collect();
                    ("gone", stone.title, format!(" {}", why.join(" ")))
                }
                kind => {
                    let node = NodeFile::parse(path, bytes).expect("a node");
                    if node.kind == FileKind::Index {
                        continue;
                    }
                    let root = format!("{scope}/root");
                    // Memory that was started fresh has no root of a project yet.
                    let has_root = files.0.contains_key(&crate::build::full(&root));
                    let root = if has_root {
                        files.node(&root).links
                    } else {
                        Vec::new()
                    };
                    let place = match kind {
                        PathKind::Bench => "bench",
                        _ if root.iter().any(|link| link.to == node.id) => "root",
                        _ => "below",
                    };
                    (place, node.title, String::new())
                }
            };
            all.push(format!("{scope} {place} {}{more}", self.what(&title)));
        }
        all.sort();
        all
    }

    /// `bench`, `root`, `below`, `gone …` or `-` for a fixture in a scope.
    pub fn place(&self, scope: &str, name: &str) -> String {
        let all = self.memory().into_iter();
        let own = all.filter_map(|line| {
            let rest = line.strip_prefix(&format!("{scope} "))?;
            let (place, rest) = rest.split_once(' ')?;
            let why = rest.strip_prefix(name)?;
            (why.is_empty() || why.starts_with(' ')).then(|| format!("{place}{why}"))
        });
        let own: Vec<String> = own.collect();
        if own.is_empty() {
            "-".to_owned()
        } else {
            own.join(", ")
        }
    }

    // Dream state

    pub fn node(&self, id: &NodeId) -> NodeState {
        let state = self.rig.state();
        state.ledger.nodes.get(id).cloned().unwrap_or_default()
    }

    /// Every candidate that isn't on the bench, as `PA open(accept) SHORT`.
    pub fn candidates(&self) -> Vec<String> {
        let state = self.rig.state();
        let mut all = Vec::new();
        for (id, item) in state.candidates.values().flatten() {
            let Some(one) = Candidate::read(id, item) else {
                all.push(line_of_kept(id, &json!(item)));
                continue;
            };
            if one.state == Standing::Benched {
                continue;
            }
            let claim = one.path.as_ref().or(one.claim.as_ref()).expect("a claim");
            let name = one.path.as_deref().map_or_else(|| what(claim), name_of);
            let project = short_of(&one.project);
            all.push(format!("{project} {} {name}", crate::cast::stands(&one)));
        }
        all.sort();
        all
    }

    pub fn candidate(&self, project: &str, name: &str) -> Candidate {
        let state = self.rig.state();
        let all = state.candidates.values().flatten();
        let all = all.filter_map(|(id, item)| Candidate::read(id, item));
        let mut all = all.filter(|one| {
            let claim = one.path.as_deref().map(name_of);
            let claim = claim.or(one.claim.as_deref().map(what));
            short_of(&one.project) == project && claim.as_deref() == Some(name)
        });
        let one = all.next();
        assert!(all.next().is_none(), "two {name}");
        one.unwrap_or_else(|| panic!("no {name}: {:?}", self.candidates()))
    }

    /// An item of the waiting list that the user typed in this source.
    pub fn remember(&mut self, id: &str, text: &str, source: &str) {
        let change = self.rig.waits(id, text, source, None);
        let project = project_of(list(source)[0].chat);
        self.rig.put([to_project(change, project)]);
    }

    /// The user takes an item off the list.
    pub fn forget(&mut self, id: &str) {
        let state = self.rig.state();
        let mut scopes = state.pending.iter();
        let own = scopes.find(|(_, items)| items.contains_key(&node_id(id)));
        let (scope, items) = own.expect("the item");
        let sources = items[&node_id(id)]["source"].as_array().expect("sources");
        let text = |source: &Value, name: &str| source[name].to_string().replace('"', "");
        let sources = sources.iter();
        let sources = sources.map(|one| format!("{}:{}", text(one, "chat"), text(one, "seq")));
        self.forgotten.extend(sources);
        let scope = scope.clone();
        let Scope::Project(project) = scope.clone() else {
            panic!("a list of no project");
        };
        let left = Event::PendingLeft {
            item: node_id(id),
            project,
            why: Left::Dropped,
        };
        self.rig.put([
            Change::Event {
                key: format!("pendingLeft:{id}"),
                event: left,
            },
            Change::Remove {
                store: ItemStore::Pending,
                scope,
                id: node_id(id),
            },
        ]);
    }

    /// `gone`, `there`, or `hidden` once no task is shown it.
    pub fn item(&self, id: &str) -> &'static str {
        let state = self.rig.state();
        let mut all = state
            .pending
            .values()
            .filter_map(|items| items.get(&node_id(id)));
        match all.next() {
            None => "gone",
            Some(item) if item.get("acts") == Some(&Value::Bool(true)) => "hidden",
            Some(_) => "there",
        }
    }

    /// The reason an item left with, as the ledger has it.
    pub fn left(&self, id: &str) -> Vec<String> {
        let lines = self.ledger().into_iter();
        let own = lines.filter(|line| line["key"] == format!("pendingLeft:{id}"));
        own.map(|line| line["event"].to_string()).collect()
    }

    /// The ledger's lines.
    pub fn ledger(&self) -> Vec<Value> {
        let home = &self.rig.pc.nights.home;
        if !home.has("ledger.jsonl") {
            return Vec::new();
        }
        let text = home.text("ledger.jsonl");
        let lines = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line"));
        lines.collect()
    }

    /// The keys that start so, once each.
    pub fn keys(&self, start: &str) -> Vec<String> {
        let lines = self.ledger().into_iter();
        let keys = lines.map(|line| line["key"].as_str().expect("a key").to_owned());
        keys.filter(|key| key.starts_with(start)).collect()
    }

    // Nights

    /// Has this fixture accepted and on the bench on NIGHT(n), from two typed sources of PA.
    pub async fn two(&mut self, n: usize, fix: &Fix) {
        let done = self.night(n, &[heard(fix, &two(n))]).await;
        assert_eq!(done.asked(), "GASV");
        assert_eq!(self.place("PA", fix.name), "bench");
    }

    /// Words of this project wait to be read from this day on.
    pub fn unread(&mut self, project: &str, day: usize) {
        let own = PROJECTS.iter().find(|(name, _)| *name == project);
        let own = prj(own.expect("a project").1);
        self.unheard = vec![(Some(own), Some(date(day)))];
    }

    fn library(&self) -> (Library, Shelf) {
        let reader = &self.rig.pc.nights.w.reader;
        let commit = self.commit();
        let tree = reader.tree_view(commit, far()).expect("the tree");
        let stored = Shelf::read(commit, &tree).expect("the shelf");
        let mut library = Library::default();
        for (path, bytes) in &self.files().0 {
            let (scope, id) = (path.scope().clone(), path.id().clone());
            match path.kind() {
                PathKind::Root => {}
                PathKind::Tombstone => {
                    let stone = Tombstone::parse(path, bytes).expect("a tombstone");
                    library
                        .rejected
                        .extend(stone.told.map(|(summary, kind)| Rejection {
                            scope,
                            id,
                            kind: kind_of(kind).expect("a kind"),
                            title: stone.title,
                            summary,
                            at: stone.deleted.as_str().to_owned(),
                        }));
                }
                place => {
                    let node = NodeFile::parse(path, bytes).expect("a node");
                    library
                        .learned
                        .extend(kind_of(node.kind).map(|kind| Learned {
                            scope,
                            id,
                            benched: place == PathKind::Bench,
                            kind,
                            title: node.title,
                            summary: node.summary,
                            hint: node.open_when,
                            paths: node.code_refs.into_iter().map(|code| code.path).collect(),
                            created: node.created.as_str().to_owned(),
                        }));
                }
            }
        }
        (library, stored)
    }

    fn evening<'a>(
        &'a self,
        (days, ended): &'a (BTreeMap<ProjectId, Days>, BTreeMap<ProjectId, Days>),
        (state, library, stored): (&'a State, &'a Library, &'a Shelf),
        day: &'a Date,
    ) -> Evening<'a> {
        Evening {
            clock: &*self.rig.pc.clock,
            day,
            state,
            days,
            ended,
            library,
            shelf: stored,
            unheard: &self.unheard,
            name: &name_of_project,
            values: &self.rig.values,
        }
    }

    fn days(&self, run: &Run, n: usize) -> (BTreeMap<ProjectId, Days>, BTreeMap<ProjectId, Days>) {
        let days = self.rig.active(n);
        let ended = ended_days(&days, &*self.rig.pc.clock, run.started_at());
        (days, ended)
    }

    /// A night up to its commit.
    pub async fn ask(&mut self, now: &str, n: usize, seen: &[Observation]) -> Tonight {
        let run = self.rig.begin(now);
        self.rig.sc.maybe(self.mind.answers());
        let (before, files) = (self.rig.state(), self.files());
        let (library, stored) = self.library();
        self.rig.library = library.clone();
        let day = night_of(&*self.rig.pc.clock, run.started_at()).expect("a night");
        let mut caller = self.rig.caller(&run);
        let (mut night, mut stop) = self.rig.group_with(&mut caller, &before, seen, n).await;
        let mut found = Found::default();
        if stop != Some(Stop::Retry) {
            let days = self.days(&run, n);
            let evening = self.evening(&days, (&before, &library, &stored), &day);
            let done = evening.hold(&mut caller, &mut night).await;
            (found, stop) = done.expect("the evening");
        }
        drop(caller);
        Tonight {
            run,
            night,
            found,
            stop,
            library,
            shelf: stored,
            day,
            n,
            seen: seen.to_vec(),
            before,
            files,
        }
    }

    /// The decisions of a night.
    pub fn settled(&self, tonight: &Tonight) -> Settled {
        let days = self.days(&tonight.run, tonight.n);
        let own = (&*tonight.before, &tonight.library, &tonight.shelf);
        let settling = Settling {
            evening: &self.evening(&days, own, &tonight.day),
            night: &tonight.night,
            found: &tonight.found,
            making: Making {
                at: &Timestamp::at(tonight.run.started_at()),
                day: &tonight.day,
                model: MODEL,
                dream_logic: LOGIC,
                values: &self.rig.values,
            },
            code: &|_, path| Some(code_ref(path)),
            facts: self.facts.as_ref(),
        };
        settling.settle(self.first.clone())
    }

    /// The commit of a night, and what must hold after it.
    #[track_caller]
    #[expect(clippy::needless_pass_by_value, reason = "the night is over")]
    pub fn end(&mut self, tonight: Tonight) -> Done {
        let (trace, sent) = (self.rig.trace(&tonight.run), self.rig.sc.take());
        one_project_each(&sent);
        let mut done = Done {
            sent,
            trace,
            noted: BTreeMap::new(),
            end: None,
            built: Vec::new(),
        };
        if tonight.stop == Some(Stop::Retry) {
            tonight.run.drop_run(EndReason::Cancelled).expect("drop");
            return done;
        }
        let settled = self.settled(&tonight);
        let noted = settled.noted.into_iter();
        done.noted = noted.map(|(id, noted)| (id.to_string(), noted)).collect();
        let program = Program {
            values: &self.rig.values,
            no_code: self.no_code,
            built: Mutex::default(),
        };
        let end = tonight.run.commit_night(settled.decisions, &program);
        done.end = Some(end.unwrap_or_else(|e| panic!("NIGHT({}): {e}", tonight.n)));
        done.built = program.built.into_inner().expect("built");
        self.first.clear();
        self.check(&tonight, &done);
        done
    }

    pub async fn night_at(&mut self, now: &str, n: usize, seen: &[Observation]) -> Done {
        let tonight = self.ask(now, n, seen).await;
        self.end(tonight)
    }

    /// NIGHT(n).
    pub async fn night(&mut self, n: usize, seen: &[Observation]) -> Done {
        self.night_at(&at(n, "22:05"), n, seen).await
    }

    /// NIGHT(from) to NIGHT(to) with nothing new and no call.
    pub async fn quiet(&mut self, from: usize, to: usize) {
        for n in from..=to {
            let done = self.night(n, &[]).await;
            assert_eq!(done.asked(), "", "NIGHT({n})");
        }
    }

    /// SAMETEXT, NOLOSS, NOTEXT, and one commit at most.
    #[track_caller]
    fn check(&self, tonight: &Tonight, done: &Done) {
        let n = tonight.n;
        let after = self.files();
        for (path, bytes) in &tonight.files.0 {
            let Some(now) = after.0.get(path).filter(|_| path.kind() == PathKind::Node) else {
                continue;
            };
            let read = |bytes| NodeFile::parse(path, bytes).expect("a node");
            let (old, new) = (read(bytes), read(now));
            let says = |node: &NodeFile| {
                let texts = [&node.title, &node.summary, &node.open_when, &node.body];
                (texts.map(Clone::clone), node.kind, node.scope)
            };
            if !self.changed.contains(path.id().as_str()) {
                assert_eq!(says(&new), says(&old), "NIGHT({n}): {path}");
            }
        }
        let lines = self.ledger();
        let mut keys = BTreeSet::new();
        for line in &lines {
            let key = line["key"].as_str().expect("a key").to_owned();
            assert!(!line["event"].to_string().contains(' '), "words: {line}");
            assert!(keys.insert(key), "twice: {line}");
        }
        let lab = &self.rig.pc.nights.home.lab;
        let all = lab.hg(&["log", "--format=%B", "refs/heads/live"]);
        let own = format!("Svapna-Dream-Run: {}\n", tonight.run.id());
        assert!(all.matches(&own).count() <= 1, "NIGHT({n}): two commits");
        self.nothing_lost(tonight, done);
    }

    /// NOLOSS: every source that was handed over or kept is in a candidate, in the ledger as some memory's, or left without a group.
    #[track_caller]
    fn nothing_lost(&self, tonight: &Tonight, done: &Done) {
        let state = self.rig.state();
        let has = places(&state);
        let gone = &tonight.night.grouped.gone;
        let dropped = tonight.before.candidates.values().flatten();
        let dropped = dropped.filter(|(id, _)| {
            let was_dropped = matches!(
                done.noted.get(id.as_str()),
                Some(Noted::Dropped(_) | Noted::Expired)
            );
            gone.contains_key(*id) || was_dropped
        });
        let dropped = dropped.filter_map(|(id, item)| Candidate::read(id, item));
        let dropped: BTreeSet<String> = dropped
            .flat_map(|one| one.proofs)
            .map(|p| key(&p))
            .collect();
        let told = tonight.seen.iter().flat_map(|one| &one.citations);
        let told = told.map(|cited| format!("{}:{}", cited.chat, cited.message));
        let kept = held(&tonight.before);
        for source in told.chain(kept) {
            // Two messages of one task are one source.
            let task = source.split_once(':').map_or(&*source, |(chat, _)| chat);
            let is_same = |one: &String| *one == source || one.starts_with(&format!("{task}:"));
            let kept = has.iter().chain(&dropped).chain(&self.forgotten);
            let is_there = kept.into_iter().any(is_same);
            assert!(is_there, "NIGHT({}): lost {source}", tonight.n);
        }
    }
}

fn key(proof: &Proof) -> String {
    match &proof.place {
        Place::Chat { chat, message, .. } => format!("{chat}:{message}"),
        Place::Line { item } => format!("line {item}"),
    }
}

fn held(state: &State) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for (id, item) in state.candidates.values().flatten() {
        if let Some(one) = Candidate::read(id, item) {
            all.extend(one.proofs.iter().map(key));
        } else if let Some(one) = item.get("observation") {
            let one: Observation = serde_json::from_value(one.clone()).expect("one");
            let cited = one.citations.iter();
            all.extend(cited.map(|cited| format!("{}:{}", cited.chat, cited.message)));
        }
    }
    all
}

fn places(state: &State) -> BTreeSet<String> {
    let mut all = held(state);
    for node in state.ledger.nodes.values() {
        let sources = node.sources.iter();
        all.extend(sources.map(|one| format!("{}:{}", one.chat, one.message)));
    }
    let lines = state.candidates.values().flatten();
    let lines = lines.filter_map(|(id, item)| Candidate::read(id, item));
    all.extend(lines.flat_map(|one| one.against).map(|proof| key(&proof)));
    let helped = state
        .ledger
        .nodes
        .values()
        .flat_map(|node| &node.not_working);
    let tasks: BTreeSet<&String> = helped.collect();
    for number in (1..40).filter(|number| tasks.contains(&tk(*number))) {
        all.extend((0..60).map(|message| format!("{}:{message}", cht(number))));
    }
    all
}

/// ONEPROJECT: the words of a fixture end in `(chat, message)`, and no request has those of two projects.
#[track_caller]
fn one_project_each(sent: &[Sent]) {
    for one in sent {
        let projects = projects_in(&one.text);
        assert!(
            projects.len() <= 1,
            "{projects:?} in one call: {}",
            one.text
        );
        if ["X", "O"].contains(&one.who) {
            assert!(projects.is_empty(), "words in {}: {}", one.who, one.text);
        }
    }
}

pub fn projects_in(text: &str) -> BTreeSet<&'static str> {
    let ends = text.split('(').skip(1).filter_map(|rest| {
        let (inside, _) = rest.split_once(')')?;
        let (chat, message) = inside.split_once(", ")?;
        message.parse::<u64>().ok()?;
        chat.parse::<usize>().ok()
    });
    ends.map(project_of).collect()
}

const fn word_of(why: DeleteReason) -> &'static str {
    match why {
        DeleteReason::UserDeleted => "userDeleted",
        DeleteReason::UserRejected => "userRejected",
        DeleteReason::Undone => "undone",
        DeleteReason::Faded => "faded",
        DeleteReason::Stale => "stale",
        DeleteReason::Dropped => "dropped",
    }
}

fn kind_of(kind: FileKind) -> Option<Kind> {
    Some(match kind {
        FileKind::UserPreference => Kind::Preference,
        FileKind::Behavior => Kind::Behavior,
        FileKind::ProjectConvention => Kind::Convention,
        FileKind::ProjectPointer => Kind::Pointer,
        FileKind::AiFailure => Kind::AiFailure,
        FileKind::Index => return None,
    })
}

const fn file_kind(kind: Kind) -> FileKind {
    match kind {
        Kind::Preference => FileKind::UserPreference,
        Kind::Behavior => FileKind::Behavior,
        Kind::Convention => FileKind::ProjectConvention,
        Kind::Pointer => FileKind::ProjectPointer,
        Kind::AiFailure => FileKind::AiFailure,
    }
}

/// The item in another project's list.
fn to_project(change: Change, project: &str) -> Change {
    match change {
        Change::Put {
            store,
            id,
            mut item,
            ..
        } => {
            item.insert("project".to_owned(), project.into());
            Change::Put {
                store,
                scope: Scope::Project(prj(project)),
                id,
                item,
            }
        }
        other => other,
    }
}

// Memories that are there when a case begins

/// A live memory that a dream wrote from this fixture, with one typed item of evidence of its project.
pub fn dreamt(scope: &str, name: &str) -> NodeFile {
    let fix = fix_of(name);
    let own = written(&fix);
    let text = |field: &str| own[field].as_str().expect("a text").to_owned();
    let (project, chat) = match scope {
        "PB" => ("PB", 29),
        "PC" => ("PC", 39),
        _ => ("PA", 19),
    };
    NodeFile {
        format: Format::Two,
        title: text("title"),
        kind: file_kind(fix.kind),
        summary: text("summary"),
        open_when: text("open_when"),
        body: format!("{}\n", text("body")),
        author: dream(),
        evidence: vec![Evidence {
            hash: Evidence::hash_of_words(&cht(chat), 1, 0),
            snippet: format!("{} ({chat}, 1)", fix.words),
            ..evidence(project, "")
        }],
        ..n(name)
    }
}

/// Puts it in the root of its scope.
pub fn plant(files: &mut Files, at: &str, node: NodeFile) {
    let (scope, id) = at.split_once('/').expect("a scope");
    files.add(&format!("{scope}/nodes/{id}"), node);
    files.join(&format!("{scope}/root"), opens([id]));
}

/// What the ledger knows of the live memories that dreams wrote: a score, the approved text and where they come from.
fn files_known(files: &Files) -> Vec<Change> {
    let mut all = Vec::new();
    for (path, bytes) in &files.0 {
        if path.kind() != PathKind::Node {
            continue;
        }
        let node = NodeFile::parse(path, bytes).expect("a node");
        let id = node.id.clone();
        let mut add = |key: String, event| all.push(Change::Event { key, event });
        let hash = approved_hash(&node);
        let approved = Event::Approved {
            node: id.clone(),
            hash,
        };
        add(format!("approved:{id}"), approved);
        let score = Event::ScoreSet {
            node: id.clone(),
            value: 50_000,
            day: date(0),
        };
        add(format!("scoreSet:{id}:first"), score);
        for item in &node.evidence {
            let chat = PROJECTS
                .iter()
                .position(|(_, id)| *id == item.project.as_str());
            let chat = 10 * chat.expect("a project") + 19;
            let source = Event::Source {
                node: id.clone(),
                chat: cht(chat),
                task: Some(tk(chat)),
                message: 1,
                day: item.date.clone(),
                origin: Origin::Typed,
            };
            add(format!("source:{id}:{}:1", cht(chat)), source);
        }
    }
    all
}

/// Deletes a memory as the app does: its links go, its tombstone comes, and what it opened hangs in the root.
pub fn take_out(files: &mut Files, at: &str, reason: DeleteReason, when: &str) {
    let node = files.node(at);
    let stone = Tombstone::because(&node, crate::nodes::stamp(when), vec![reason]);
    files.gone(at);
    let to = at.replace("/nodes/", "/tombstones/");
    files.tomb(&to.replace("/bench/", "/tombstones/"), stone);
    files.unlink(node.id.as_str());
}

/// A text edit in the app: the file is the user's from then on.
pub fn edit(files: &mut Files, at: &str) {
    files.edit(at, |node| {
        node.title.push_str(" mine");
        node.protected = true;
    });
}

pub fn waits_for(done: &Done) -> Vec<&'static str> {
    let all = done.last().waiting.iter();
    let mut all: Vec<&str> = all
        .map(|(_, why)| match why {
            WaitsFor::TitleTaken => "title",
            WaitsFor::Refused(_) => "refused",
            WaitsFor::Rejection => "rejection",
            WaitsFor::RootFull => "full",
            _ => "other",
        })
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Whether the ledger says that it is on its probation.
pub fn is_on_probation(node: &NodeState) -> bool {
    let bench = node.bench.as_ref();
    bench.is_some_and(|bench| bench.state == BenchState::Probation && bench.until.is_none())
}

pub fn bad_twice() -> [A; 2] {
    [A::bad(), A::bad()]
}
