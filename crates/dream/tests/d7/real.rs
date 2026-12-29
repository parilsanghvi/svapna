//! The same history once more in a real svapna home: real git, the user's own commits at their times, and whole nights by `commit_night`. The home in memory is its twin.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use svapna_dream::scores::Facts;
use svapna_dream::{
    Built, By, Change, Decisions, DreamError, DreamState, LedgerState, Lent, NightEnd, Run, Trigger,
};
use svapna_memory::{
    Action, AtCommit, AtTip, CodeRef, CommitId, DeleteReason, Kind, NodeFile, NodeId,
    RedactionValues, RefResult, RefResults, RefState, SymbolState, WriteInputs,
};
use svapna_store::{Clock as _, ProjectId};

use crate::build::{Files, code_ref, opens};
use crate::built::{at, convention, memories, pointer, stone};
use crate::h::{From, Lab, NewCommit, Template, TestClock, Texts, put_file, real_git};
use crate::home::{Home as Folder, World as Svapna};
use crate::house::Home;
use crate::mem::heading;
use crate::nodes::{stamp, t0};
use crate::rig::files_at;
use crate::user::{Hand, diff, take_out};
use crate::world::*;

/// The program around the night: it finds every reference of a new memory, and says of the old ones what the case says.
#[derive(Default)]
pub struct Around {
    states: BTreeMap<String, RefState>,
    /// The project's folder can't be asked.
    pub is_away: bool,
    /// What the user does while the first look goes on.
    pub during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    pub asked: Mutex<Vec<String>>,
    pub built: Mutex<Vec<Built>>,
}

pub fn ref_state(at_tip: AtTip) -> RefState {
    RefState {
        at_commit: AtCommit::Present,
        at_tip,
        tip: None,
        symbol: SymbolState::None,
    }
}

impl Lent for Around {
    fn values(&self) -> Option<RedactionValues> {
        Some(RedactionValues::default())
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let mut all = RefResults::default();
        for (project, code) in refs {
            all.insert(project, code, RefResult::Present);
        }
        all
    }

    fn look_at(&self, project: &ProjectId, _: CommitId, refs: &[CodeRef]) -> Vec<RefState> {
        self.asked.lock().expect("asked").push(project.to_string());
        if let Some(act) = self.during.lock().expect("during").take() {
            act();
        }
        if self.is_away {
            return Vec::new();
        }
        let state = |code: &CodeRef| self.states[&code.path].clone();
        refs.iter().map(state).collect()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        self.built.lock().expect("built").push(built.clone());
        None
    }
}

pub struct Real {
    pub folder: Folder,
    svapna: Option<Svapna>,
    clock: Arc<TestClock>,
    pub run: Option<Run>,
    pub twin: Home,
    done: usize,
    /// The user's commits, as git and as the twin name them.
    names: Vec<(CommitId, CommitId)>,
}

fn path_of(node: &NodeId) -> String {
    format!("src/{node}.rs")
}

/// The memory's file as the dream wrote it long ago.
fn first_file(node: &NodeId, kind: Kind) -> NodeFile {
    let title = format!("About {node}");
    match kind {
        Kind::ProjectPointer => NodeFile {
            title,
            code_refs: vec![code_ref(&path_of(node))],
            ..pointer()
        },
        Kind::ProjectConvention => convention(&title),
        other => panic!("no file of {other:?} here"),
    }
}

/// The world's memories as files: under IDX, or open from the root.
fn first_files(world: &World) -> Files {
    let mut files = Files::default();
    files.root("user", []);
    files.root("PA", [IDX]);
    files.add(
        &at(IDX),
        heading(Kind::ProjectConvention, false, Vec::new()),
    );
    for (node, start) in world.start.iter().filter(|(node, _)| node.as_str() != IDX) {
        assert!(start.live && start.scope == pa(), "{node}");
        let file = NodeFile {
            pinned: start.pinned,
            protected: start.by_user,
            ..first_file(node, start.kind)
        };
        files.add(&at(node.as_str()), file);
        let parent = if start.in_root || start.kind == Kind::ProjectPointer {
            "PA/root".to_owned()
        } else {
            at(IDX)
        };
        files.join(&parent, opens([node.as_str()]));
    }
    files
}

/// What the user's act makes of the files.
fn does(files: &mut Files, act: &UserAct) -> Action {
    let node = act.node.as_str();
    let live = at(node);
    match act.what {
        What::Make(in_root) => {
            let made = NodeFile {
                created: stamp(&utc(act.at)),
                ..crate::lab::by_user(&format!("About {node}"))
            };
            files.add(&live, made);
            let parent = if in_root {
                "PA/root".to_owned()
            } else {
                at(IDX)
            };
            files.join(&parent, opens([node]));
            Action::Create
        }
        What::Reword => {
            files.edit(&live, |node| {
                node.body.push_str("The user's own line.\n");
                node.protected = true;
            });
            Action::Edit
        }
        What::Recode => {
            files.edit(&live, |node| {
                node.code_refs.push(code_ref("src/other.rs"));
                node.protected = true;
            });
            Action::Edit
        }
        What::Place(in_root) => {
            files.unlink(node);
            let parent = if in_root {
                "PA/root".to_owned()
            } else {
                at(IDX)
            };
            files.join(&parent, opens([node]));
            Action::Relink
        }
        What::Pin | What::Unpin => {
            files.edit(&live, |node| node.pinned = act.what == What::Pin);
            Action::Pin
        }
        What::Delete => {
            take_out(files, &live, DeleteReason::UserDeleted);
            Action::Delete
        }
        What::Restore => {
            restore(files, &act.node);
            Action::Restore
        }
    }
}

fn restore(files: &mut Files, node: &NodeId) {
    let live = at(node.as_str());
    let is_there = |files: &Files, at: &str| files.0.contains_key(&crate::build::full(at));
    if is_there(files, &live) {
        return files.edit(&live, |node| {
            node.body.push_str("An older line.\n");
            node.protected = true;
        });
    }
    let hidden = format!("PA/bench/{node}");
    let file = if is_there(files, &hidden) {
        let file = files.node(&hidden);
        files.gone(&hidden);
        file
    } else {
        files.gone(&stone(node.as_str()));
        first_file(node, Kind::ProjectConvention)
    };
    let protected = true;
    files.add(&live, NodeFile { protected, ..file });
    files.join(&at(IDX), opens([node.as_str()]));
}

impl Real {
    /// The home after `DAY(n)`, with these scores since long ago.
    pub fn after(label: &str, world: World, n: i64, scores: &[(&str, u32)]) -> Self {
        Self::of(label, Home::after(world, n, scores))
    }

    /// The home whose ledger says what the twin's does.
    pub fn of(label: &str, mut twin: Home) -> Self {
        static ROOT: Template = Template::new();
        let files = first_files(&twin.world);
        twin.mem = memories(&files);
        let root = || Texts::from([("user/root.md".to_owned(), String::new())]);
        let mut lab = Lab::copy(label, &ROOT, root);
        let puts = files
            .0
            .iter()
            .map(|(path, bytes)| put_file(path.as_str(), bytes));
        let message = "svapna memory: init\n\nSvapna-Actor: svapna\nSvapna-Action: init\n";
        let first = NewCommit::new(From::Nothing, message, puts.collect());
        lab.mem.commit = lab.import(&[first])[0];
        lab.set_live(lab.mem.commit);
        lab.record(Some(lab.mem.commit), None);
        let mut real = Self {
            folder: Folder::of(lab),
            svapna: None,
            clock: Arc::new(TestClock::new()),
            run: None,
            twin,
            done: 0,
            names: Vec::new(),
        };
        real.open();
        for line in &real.twin.lines {
            real.folder.fc.set(&line.at.replace('Z', ".000Z"));
            let (key, event) = (line.key.clone(), line.event.clone());
            let seed = vec![Change::Event { key, event }];
            real.w().change(By::User, |_| seed).expect("the seed");
        }
        real
    }

    pub fn w(&self) -> &Svapna {
        self.svapna.as_ref().expect("svapna")
    }

    pub fn open(&mut self) {
        let seam = crate::home::Seam::new(&self.folder.lab.home);
        let open = self.folder.lab.opening().seams(seam.memory()).open();
        self.clock = Arc::clone(&open.clock);
        let mem = Arc::new(open.repo);
        let _ = mem.status();
        let (home, clock) = (self.folder.lab.home.clone(), self.folder.fc.clone());
        let dreams = DreamState::open_with(home, clock, Arc::clone(&mem), seam.dreams());
        self.svapna = Some(Svapna {
            dreams: Arc::new(dreams),
            mem,
            reader: open.reader,
            hook: open.hook,
            seam,
        });
    }

    pub fn close(&mut self) {
        self.run = None;
        self.svapna = None;
    }

    /// Every clock at this minute.
    pub fn set(&self, minute: i64) {
        self.folder.fc.set(&utc(minute).replace('Z', ".000Z"));
        let after = time(minute).duration_since(t0());
        self.clock.at(after.expect("after T0"));
        assert_eq!(self.clock.now(), time(minute));
    }

    pub fn files(&self) -> Files {
        files_at(&self.folder.lab, self.folder.lab.live())
    }

    /// The user's commits up to this minute, each at its own time.
    pub fn acts(&mut self, until: i64) {
        while let Some(act) = self.twin.world.acts.get(self.done).cloned() {
            if act.at > until {
                break;
            }
            self.done += 1;
            self.set(act.at);
            let old = self.files();
            let mut new = old.clone();
            let action = does(&mut new, &act);
            let hand = Hand::of(self.w(), Arc::default());
            let made = hand.try_on(hand.at(), &diff(&old, &new), action);
            let made = made.unwrap_or_else(|e| panic!("{act:?}: {e}"));
            self.names.push((made, commit(act.commit)));
        }
    }

    /// Another program's commit at this minute, which puts memory on hold.
    pub fn outside(&mut self, minute: i64, message: &str, change: impl FnOnce(&mut Files)) {
        self.set(minute);
        let live = self.folder.lab.live();
        let old = self.files();
        let edits = diff(&old, &old.with(change)).into_iter();
        let edits = edits.map(|edit| match edit {
            svapna_memory::Change::Put { path, bytes } => put_file(path.as_str(), bytes),
            svapna_memory::Change::Remove { path } => crate::h::Change::Remove(path.to_string()),
        });
        let commit = NewCommit::new(From::At(live), message, edits.collect());
        let outside = self.folder.lab.import(&[commit])[0];
        self.folder.lab.set_live(outside);
        let _ = self.w().mem.recheck(Some(real_git()));
    }

    /// The user's yes to what came from outside.
    pub fn accept(&self) -> CommitId {
        let mem = &self.w().mem;
        let status = mem.status();
        let inputs = WriteInputs {
            refs: Some(crate::lab::all_found(&self.files())),
            ..WriteInputs::default()
        };
        let made = mem.acknowledge(status.live, status.last, &inputs);
        made.expect("the acknowledge")
    }

    /// What D2, D4 and D5 found out up to this night, on memory as it is now; svapna finds out the rest itself.
    pub fn ready(&mut self, n: i64) -> (Decisions, Around) {
        let now = on(n, NIGHT);
        self.acts(now);
        self.set(now);
        let mut twin = self.twin.clone();
        let from = twin.lines.len();
        let facts = twin.ready(now, now);
        let lines = twin.lines[from..].iter();
        let events = lines.map(|line| Change::Event {
            key: line.key.clone(),
            event: line.event.clone(),
        });
        let mut states = BTreeMap::from([("src/other.rs".to_owned(), ref_state(AtTip::Present))]);
        for node in twin.world.start.keys() {
            let at_tip = match twin.world.answer(node, n) {
                Some(true) => AtTip::PathMissing,
                Some(false) => AtTip::Present,
                None => AtTip::None,
            };
            states.insert(path_of(node), ref_state(at_tip));
        }
        // Of a task that is settled D7 has to find the start itself (US3).
        let mut started = facts.started.clone();
        started.retain(|task, _| !self.twin.state.labels.contains_key(task));
        let decisions = Decisions {
            base: self.folder.lab.live(),
            at: stamp(&utc(now)),
            day: day(n),
            dream_logic: "1".to_owned(),
            index_ids: BTreeMap::new(),
            events: events.collect(),
            tied: Vec::new(),
            list: Vec::new(),
            taken: BTreeMap::new(),
            facts: Some(Facts {
                model: "6a5ec930".to_owned(),
                acts: Vec::new(),
                looks: Vec::new(),
                pinned: std::collections::BTreeSet::new(),
                gave: BTreeMap::new(),
                started,
                ..facts
            }),
        };
        let around = Around {
            states,
            ..Around::default()
        };
        (decisions, around)
    }

    pub fn begin(&mut self) {
        self.run = None;
        self.run = Some(self.w().begin(Trigger::Schedule).expect("begin"));
    }

    pub fn commit(&self, decisions: Decisions, around: &Around) -> Result<NightEnd, DreamError> {
        self.run
            .as_ref()
            .expect("a run")
            .commit_night(decisions, around)
    }

    /// One night, which must come to its end; the twin sleeps on.
    #[track_caller]
    pub fn alone(&mut self, n: i64) {
        let (decisions, around) = self.ready(n);
        self.begin();
        let end = self.commit(decisions, &around);
        let end = end.unwrap_or_else(|e| panic!("NIGHT({n}): {e}"));
        assert_ne!(end, NightEnd::Later, "NIGHT({n})");
        self.run = None;
        for built in around.built.lock().expect("built").iter() {
            assert!(built.waiting.is_empty(), "NIGHT({n}): {:?}", built.waiting);
            assert!(built.faults.is_empty(), "NIGHT({n}): {:?}", built.faults);
        }
    }

    /// The same night in both homes, which must come out the same.
    #[track_caller]
    pub fn night(&mut self, n: i64) {
        self.alone(n);
        self.twin.night(n);
        self.same(n);
    }

    #[track_caller]
    pub fn sleep(&mut self, nights: impl IntoIterator<Item = i64>) {
        for n in nights {
            self.night(n);
        }
    }

    /// The ledger's lines but those of D8, with the twin's names for the commits.
    pub fn lines(&self) -> Vec<(String, Value)> {
        let mut text = self.folder.text("ledger.jsonl").replace(".000Z", "Z");
        for (real, twin) in &self.names {
            text = text.replace(&real.to_string(), &twin.to_string());
        }
        let lines = text.lines().map(|line| {
            let mut line: Value = serde_json::from_str(line).expect("a line");
            let key = line["key"].as_str().expect("a key").to_owned();
            (key, line["event"].take())
        });
        let of_d8 = |key: &str| key.starts_with("dreamed:") || key.starts_with("userChanged:");
        lines.filter(|(key, _)| !of_d8(key)).collect()
    }

    pub fn keys(&self) -> Vec<String> {
        self.lines().into_iter().map(|(key, _)| key).collect()
    }

    /// The keys about a memory that D7 wrote, without what was there before.
    pub fn about(&self, node: &str) -> Vec<String> {
        let known: Vec<_> = self
            .twin
            .lines
            .iter()
            .filter(|line| line.night < 0)
            .collect();
        let mut own = self.keys();
        own.retain(|key| key.contains(node) && !known.iter().any(|line| line.key == *key));
        own
    }

    pub fn state(&self) -> LedgerState {
        self.w().read().expect("the state").ledger.clone()
    }

    pub fn score(&self, node: &str) -> Option<u32> {
        self.state().nodes.get(&id(node))?.score
    }

    /// Both homes have the same lines, the same state and the same memories.
    #[track_caller]
    pub fn same(&self, n: i64) {
        let mut got = self.lines();
        let own = self.twin.lines.iter();
        let mut want: Vec<_> = own
            .map(|line| (line.key.clone(), json!(line.event)))
            .collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        want.sort_by(|a, b| a.0.cmp(&b.0));
        let more = |a: &[(String, Value)], b: &[(String, Value)]| {
            let own = a.iter().filter(|line| !b.contains(line));
            own.cloned().collect::<Vec<_>>()
        };
        let (only_real, only_twin) = (more(&got, &want), more(&want, &got));
        assert_eq!(only_real, only_twin, "NIGHT({n}): the lines");
        assert_eq!(got.len(), want.len(), "NIGHT({n}): no line is there twice");
        let plain = |state: LedgerState| {
            let nodes = state.nodes.into_iter().map(|(id, mut node)| {
                node.cleared = node.cleared.map(|at| at.replace(".000Z", "Z"));
                (id, node)
            });
            (
                nodes.collect::<BTreeMap<_, _>>(),
                state.decayed,
                state.looked,
            )
        };
        let (got, want) = (plain(self.state()), plain(self.twin.state.clone()));
        assert_eq!(got, want, "NIGHT({n}): the state");
        let brief = |all: &BTreeMap<NodeId, svapna_dream::scores::Memory>| {
            let own = all.iter().filter(|(_, one)| one.kind != Kind::Index);
            let own = own.map(|(id, one)| {
                (
                    id.to_string(),
                    one.live,
                    one.in_root,
                    one.pinned,
                    one.by_user,
                )
            });
            own.collect::<Vec<_>>()
        };
        let got = brief(&memories(&self.files()));
        assert_eq!(got, brief(&self.twin.mem), "NIGHT({n}): the memories");
    }
}
