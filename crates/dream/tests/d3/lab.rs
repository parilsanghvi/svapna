//! One night on a tree in memory: memory with its ledger (MEM-D and small ones), decisions as D5 and D7 hand them over, and what a build makes of both.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::{
    Bench, BenchState, Built, Change, Decision, Decisions, Earlier, Event, Given, Item, ItemStore,
    Keep, NodeState, Op, OpKey, Origin, Seen, State, Strike, Ties, Told, approved_hash, build,
    kept, seen_in,
};
use svapna_memory::{
    Change as Edit, CommitId, Date, DeleteReason, Evidence, Format, Kind, MemoryPath, NodeFile,
    NodeId, PathKind, RedactionValues, RefResult, RefResults, Scope, Source,
};
use svapna_store::ChatId;

use crate::build::*;
use crate::gold;
use crate::mem::{dreamt, heading, mem_d};
use crate::must;
use crate::nodes::{id, sha256, stamp};

pub use crate::gold::{CH1, TK1};

/// The clock's time tonight, and its day.
pub const NIGHT: &str = "2026-12-22T22:00:00Z";
pub const TONIGHT: &str = "2026-12-23";

/// The full score, in thousandths.
pub const FIFTY: u32 = 50_000;

/// What the fixtures' words hold and no diagnostics may.
const MARK: &str = "DREAM-TEXT";

pub fn day(text: &str) -> Date {
    Date::parse(text).expect("a date")
}

/// `PA/pc000004` as a scope and an id.
pub fn name(at: &str) -> (Scope, NodeId) {
    let (scope, node) = at.split_once('/').expect("a scope");
    (scope_of(scope), id(node))
}

/// The same as a path in one of the scope's folders.
pub fn inside(at: &str, folder: &str) -> String {
    let (scope, node) = at.split_once('/').expect("a scope");
    format!("{scope}/{folder}/{node}")
}

pub fn convention(title: &str) -> NodeFile {
    dreamt(title, Kind::ProjectConvention, Source::UserTyped)
}

pub fn preference(title: &str) -> NodeFile {
    dreamt(title, Kind::UserPreference, Source::UserTyped)
}

/// A memory of this kind, by dream, with what its kind needs.
pub fn of_kind(title: &str, kind: Kind) -> NodeFile {
    let source = match kind {
        Kind::ProjectPointer => Source::Repo,
        Kind::AiFailure => Source::HarnessFact,
        _ => Source::UserTyped,
    };
    let code_refs = match kind {
        Kind::ProjectPointer => vec![code_ref(&format!("src/{}.rs", title.replace(' ', "-")))],
        _ => Vec::new(),
    };
    NodeFile {
        code_refs,
        ..dreamt(title, kind, source)
    }
}

/// The `n`th thing said, on this day.
pub fn said(n: u32, on: &str, source: Source) -> Evidence {
    Evidence {
        date: day(on),
        hash: sha256(format!("{CH1}:{n}:0").as_bytes()),
        source,
        project: project_id("PA"),
        snippet: format!("{MARK} {n}"),
        question: (source == Source::UserReply).then(|| format!("{MARK} {n}?")),
    }
}

pub fn typed(n: u32) -> Evidence {
    said(n, "2026-12-20", Source::UserTyped)
}

/// Memory, and what dreams remember of it.
#[derive(Clone, Default)]
pub struct Mem {
    pub files: Files,
    pub state: State,
}

impl Mem {
    pub fn of(files: Files) -> Self {
        let state = State::default();
        Self { files, state }
    }

    /// MEM-D with the texts of T3 and T5, and the ledger and candidates that fit it.
    pub fn d() -> Self {
        let mut mem = Self::of(mem_d().clone());
        let [.., (three, _), _, (four, _)] = gold::tombstones();
        let links = opens(["pc000006"]);
        mem.files
            .add("PA/nodes/pc000003", NodeFile { links, ..three });
        let code_refs = mem.files.node("PA/bench/pc000004").code_refs;
        let four = NodeFile { code_refs, ..four };
        mem.files.gone("PA/bench/pc000004");
        mem.benched("PA/pc000004", four);
        let habit = mem.files.node("user/bench/vb000002");
        mem.benched("user/vb000002", habit);
        for (id, score) in [
            ("vp000001", 50_000),
            ("vp000002", 30_000),
            ("vb000001", 50_000),
            ("pc000001", 50_000),
            ("pc000002", 50_000),
            ("pc000003", 4_000),
            ("pc000006", 50_000),
            ("pc000007", 50_000),
            ("pe000001", 5_000),
            ("pp000001", 15_000),
            ("ph000001", 50_000),
            ("pk000001", 2_000),
            ("ph000003", 40_000),
            ("bc000001", 50_000),
        ] {
            mem.score(id, score);
        }
        mem.bench_state("pc000003", BenchState::Deletion);
        mem.bench_state("ph000003", BenchState::Stale);
        mem
    }

    pub fn with(&self, change: impl FnOnce(&mut Self)) -> Self {
        let mut next = self.clone();
        change(&mut next);
        next
    }

    pub fn known(&mut self, node: &str) -> &mut NodeState {
        self.state.ledger.nodes.entry(id(node)).or_default()
    }

    pub fn score(&mut self, node: &str, value: u32) {
        self.known(node).score = Some(value);
    }

    pub fn placed(&mut self, node: &str) {
        self.known(node).placed = Some(day("2026-12-21"));
    }

    pub fn bench_state(&mut self, node: &str, state: BenchState) {
        let since = day("2026-12-19");
        self.known(node).bench = Some(Bench {
            state,
            from: since.clone(),
            since,
            until: None,
        });
    }

    /// A live memory with a score.
    pub fn live(&mut self, at: &str, node: NodeFile, score: u32) {
        let node = from_there(at, node);
        self.files.add(&inside(at, "nodes"), node);
        self.score(name(at).1.as_str(), score);
    }

    /// A memory on probation: its file, its approved hash, its state and its candidate.
    pub fn benched(&mut self, at: &str, node: NodeFile) {
        let node = from_there(at, node);
        let (scope, node_id) = name(at);
        let path = inside(at, "bench");
        self.files.add(&path, node);
        let hash = approved_hash(&self.files.node(&path));
        self.known(node_id.as_str()).approved = Some(hash);
        self.bench_state(node_id.as_str(), BenchState::Probation);
        let items = self.state.candidates.entry(scope).or_default();
        items.insert(node_id.clone(), item(node_id.as_str(), "benched"));
    }

    /// Changes a scope's root.
    pub fn root(&mut self, scope: &str, change: impl FnOnce(&mut NodeFile)) {
        self.files.edit(&format!("{scope}/root"), change);
    }

    pub fn night(&self, ops: impl IntoIterator<Item = Op>) -> Night {
        let list = ops.into_iter().map(|op| self.decide(op)).collect();
        self.night_of(list)
    }

    pub fn night_of(&self, list: Vec<Decision>) -> Night {
        Night {
            mem: self.clone(),
            list,
            events: Vec::new(),
            refs: Some(all_found(&self.files)),
            values: RedactionValues::default(),
            refused: BTreeMap::new(),
            without_memory: false,
            earlier: Earlier::None,
            before_fresh: BTreeMap::new(),
        }
    }

    /// A decision made on this memory, with the events and the item D5 or D7 give it.
    pub fn decide(&self, op: Op) -> Decision {
        let (_, node, scope) = op.key();
        let made_on = self.seen(&scope, &node);
        let is_live = self
            .files
            .0
            .contains_key(&MemoryPath::node(scope.clone(), node.clone()));
        let state = match &op {
            Op::Bench { .. } => "open",
            Op::AddEvidence { .. } if is_live => "ungrouped",
            _ => "benched",
        };
        let store = ItemStore::Candidates;
        let keeps = matches!(
            op,
            Op::Bench { .. } | Op::Promote { .. } | Op::AddEvidence { .. }
        );
        let keep = keeps.then(|| Keep {
            store,
            scope: scope.clone(),
            id: node.clone(),
            item: item(node.as_str(), state),
        });
        let gone = Change::Remove {
            store,
            scope: scope.clone(),
            id: node.clone(),
        };
        let mut own = Vec::new();
        match &op {
            Op::Bench { node: file, .. } => {
                own.push(approved(node.as_str(), approved_hash(file)));
                own.push(bench_event(node.as_str(), BenchState::Probation));
                own.extend(file.evidence.iter().map(|item| source(&node, item)));
                own.push(put(&scope, node.as_str(), item(node.as_str(), "benched")));
            }
            Op::Promote { .. } => {
                own.push(score_set(node.as_str(), FIFTY));
                own.push(bench_event(node.as_str(), BenchState::None));
                own.push(gone);
            }
            Op::AddEvidence { items, .. } => {
                own.extend(items.iter().map(|item| source(&node, item)));
                own.extend(is_live.then_some(gone));
            }
            Op::BenchStale { .. } => own.push(bench_event(node.as_str(), BenchState::Stale)),
            Op::Unbench { .. } => own.push(bench_event(node.as_str(), BenchState::None)),
            Op::Delete { .. } if !is_live => {
                let Change::Event { key, event } = bench_event(node.as_str(), BenchState::None)
                else {
                    unreachable!("an event");
                };
                let key = format!("{key}:gone");
                own.push(Change::Event { key, event });
                own.push(gone);
            }
            Op::Demote { .. } | Op::Delete { .. } => {}
        }
        let back = keeps.then(|| put(&scope, node.as_str(), item(node.as_str(), "again")));
        Decision {
            op,
            made_on,
            matched: BTreeMap::new(),
            own,
            back: back.into_iter().collect(),
            keep,
            refusals: 0,
            ties: Ties::default(),
        }
    }

    /// What a caller stores about this memory; it needs no other file.
    pub fn seen(&self, scope: &Scope, node: &NodeId) -> Option<Seen> {
        let own = |(path, bytes): (&MemoryPath, &Vec<u8>)| {
            (path.id() == node && path.scope() == scope).then(|| (path.clone(), bytes.clone()))
        };
        let files = Files(self.files.0.iter().filter_map(own).collect());
        seen_in(&files.view(), scope, node).expect("a file")
    }

    /// The hashes of these memories as they are now, for a decision matched against them.
    pub fn matched(&self, decision: &mut Decision, ids: &[&str]) {
        let (scope, _) = decision.op.subject();
        for node in ids {
            let of = |scope: &Scope| self.seen(scope, &id(node));
            let seen = of(scope).or_else(|| of(&Scope::User));
            decision
                .matched
                .insert(id(node), seen.map(|seen| seen.file));
        }
    }

    /// Its item, if there is one.
    pub fn item(&self, at: &str) -> Option<&Item> {
        let (scope, node) = name(at);
        self.state.candidates.get(&scope)?.get(&node)
    }

    /// The state as it is read again after a restart.
    pub fn restart(&self) -> Self {
        self.with(|mem| {
            for item in mem
                .state
                .candidates
                .values_mut()
                .flat_map(BTreeMap::values_mut)
            {
                let text = serde_json::to_string(item).expect("json");
                *item = serde_json::from_str(&text).expect("an item");
            }
        })
    }

    /// The decisions that wait in the items.
    pub fn kept(&self) -> Vec<Decision> {
        let (list, bad) = kept(&self.state);
        assert_eq!(bad, 0, "every stored decision can be read");
        list
    }

    /// The memories a live file opens.
    pub fn opens(&self, at: &str) -> Vec<String> {
        let at = match at.split_once('/') {
            Some((scope, "root")) => format!("{scope}/root"),
            _ => inside(at, "nodes"),
        };
        let links = self.files.node(&at).links.into_iter();
        let open = links.filter(|link| link.rel == svapna_memory::Rel::Open);
        open.map(|link| link.to.to_string()).collect()
    }

    pub fn has(&self, at: &str, folder: &str) -> bool {
        self.files.0.contains_key(&full(&inside(at, folder)))
    }

    pub fn text(&self, path: &str) -> String {
        String::from_utf8(self.files.0[&full(path)].clone()).expect("utf-8")
    }
}

/// An item with its id, its chat and a state.
pub fn item(node: &str, state: &str) -> Item {
    let item = json!({ "id": node, "chats": [CH1], "state": state, "text": MARK });
    match item {
        Value::Object(item) => item,
        _ => unreachable!("an object"),
    }
}

pub fn put(scope: &Scope, node: &str, item: Item) -> Change {
    Change::Put {
        store: ItemStore::Candidates,
        scope: scope.clone(),
        id: id(node),
        item,
    }
}

fn event(key: String, event: Event) -> Change {
    Change::Event { key, event }
}

pub fn score_set(node: &str, value: u32) -> Change {
    let set = Event::ScoreSet {
        node: id(node),
        value,
        day: day(TONIGHT),
    };
    event(format!("scoreSet:{node}:promoted"), set)
}

pub fn score(node: &str, delta: i64) -> Change {
    let score = Event::Score {
        node: id(node),
        delta,
        day: day(TONIGHT),
    };
    event(format!("score:{node}:{TONIGHT}"), score)
}

pub fn strike(node: &str) -> Change {
    let strike = Event::Strike {
        node: id(node),
        task: TK1.to_owned(),
        day: day(TONIGHT),
    };
    event(format!("strike:{node}:{TK1}"), strike)
}

pub fn bench_event(node: &str, state: BenchState) -> Change {
    let bench = Event::Bench {
        node: id(node),
        state,
        since: day(TONIGHT),
        from: day(TONIGHT),
        until: None,
    };
    event(format!("bench:{node}:{state:?}:{TONIGHT}"), bench)
}

fn approved(node: &str, hash: svapna_memory::Hash) -> Change {
    let node_id = id(node);
    event(
        format!("approved:{node}"),
        Event::Approved {
            node: node_id,
            hash,
        },
    )
}

fn source(node: &NodeId, item: &Evidence) -> Change {
    let source = Event::Source {
        node: node.clone(),
        chat: ChatId::parse(CH1).expect("a chat"),
        task: Some(TK1.to_owned()),
        message: 1,
        day: item.date.clone(),
        origin: Origin::Typed,
    };
    event(format!("source:{node}:{}", item.hash), source)
}

/// A project's evidence comes from that project.
fn from_there(at: &str, mut node: NodeFile) -> NodeFile {
    for item in &mut node.evidence {
        if let Scope::Project(project) = name(at).0 {
            item.project = project;
        }
    }
    node
}

pub fn bench(at: &str, node: NodeFile) -> Op {
    let node = from_there(at, node);
    let (scope, node_id) = name(at);
    let node = Box::new(NodeFile {
        id: node_id,
        scope: scope.kind(),
        ..node
    });
    Op::Bench { scope, node }
}

pub fn promote(at: &str) -> Op {
    promote_against(at, &[])
}

pub fn promote_against(at: &str, conflicts: &[&str]) -> Op {
    let (scope, node) = name(at);
    Op::Promote {
        scope,
        id: node,
        conflicts: conflicts.iter().map(|to| id(to)).collect(),
    }
}

pub fn learn(at: &str, items: impl IntoIterator<Item = Evidence>) -> Op {
    let (scope, id) = name(at);
    let items = items.into_iter().map(|mut item: Evidence| {
        if let Scope::Project(project) = &scope {
            item.project = project.clone();
        }
        item
    });
    let items = items.collect();
    Op::AddEvidence { scope, id, items }
}

pub fn hide(at: &str) -> Op {
    let (scope, id) = name(at);
    Op::BenchStale { scope, id }
}

pub fn unbench(at: &str) -> Op {
    let (scope, id) = name(at);
    Op::Unbench { scope, id }
}

pub fn demote(at: &str) -> Op {
    let (scope, id) = name(at);
    Op::Demote { scope, id }
}

pub fn delete(at: &str, reason: DeleteReason) -> Op {
    let (scope, id) = name(at);
    Op::Delete { scope, id, reason }
}

pub fn fade(at: &str) -> Op {
    delete(at, DeleteReason::Faded)
}

/// The same decision, whose memory comes with this score.
pub fn worth(mut decision: Decision, value: u32) -> Decision {
    for change in &mut decision.own {
        if let Change::Event {
            event: Event::ScoreSet { value: old, .. },
            ..
        } = change
        {
            *old = value;
        }
    }
    decision
}

/// Every code reference of a project's memories, all found but those to `src/gone.ts`.
pub fn all_found(files: &Files) -> RefResults {
    let mut results = RefResults::default();
    for (path, bytes) in &files.0 {
        let Scope::Project(project) = path.scope() else {
            continue;
        };
        if path.kind() == PathKind::Tombstone {
            continue;
        }
        for code_ref in NodeFile::parse(path, bytes).expect("a file").code_refs {
            let result = if code_ref.path == "src/gone.ts" {
                RefResult::CommitMissing
            } else {
                RefResult::Present
            };
            results.insert(project.clone(), code_ref, result);
        }
    }
    results
}

/// One night, ready to be built.
#[derive(Clone)]
pub struct Night {
    pub mem: Mem,
    pub list: Vec<Decision>,
    /// The night's other events (D7's).
    pub events: Vec<Change>,
    pub refs: Option<RefResults>,
    pub values: RedactionValues,
    pub refused: BTreeMap<OpKey, String>,
    pub without_memory: bool,
    pub earlier: Earlier,
    /// The bench from before a fresh start, and what of it was ever live.
    pub before_fresh: BTreeMap<(Scope, NodeId), bool>,
}

/// What a night became, and memory after it.
pub struct Out {
    pub built: Built,
    pub mem: Mem,
}

impl Night {
    pub fn decisions(&self) -> Decisions {
        let scopes = ["user", "PA", "PB", "PC"];
        let ids = |(scope, letter): (&str, char)| {
            let mut free = (1..).map(|n| id(&format!("n{letter}{n:06}")));
            let used = |node: &NodeId| self.mem.files.0.keys().any(|path| path.id() == node);
            let ids = std::iter::from_fn(|| free.by_ref().find(|node| !used(node)));
            (scope_of(scope), ids.take(10).collect())
        };
        let letters = ['v', 'x', 'y', 'z'];
        Decisions {
            base: CommitId::parse(&"0a".repeat(32)).expect("a commit"),
            at: stamp(NIGHT),
            day: day(TONIGHT),
            dream_logic: "1".to_owned(),
            index_ids: scopes.into_iter().zip(letters).map(ids).collect(),
            events: self.events.clone(),
            tied: Vec::new(),
            list: self.list.clone(),
            taken: BTreeMap::new(),
            facts: None,
        }
    }

    /// Builds it, and holds the result to everything that must be so after any night.
    #[track_caller]
    pub fn run(&self) -> Out {
        let out = self.just_build();
        must::hold(self, &out);
        out
    }

    /// Builds it twice, and once with its operations in reverse order, with the same bytes.
    #[track_caller]
    pub fn just_build(&self) -> Out {
        let view = self.mem.files.view();
        let given = Given {
            values: &self.values,
            refs: self.refs.as_ref(),
            refused: &self.refused,
            without_memory: self.without_memory,
            earlier: self.earlier.clone(),
            before_fresh: &self.before_fresh,
            knows: &|_| false,
            around: None,
        };
        let made = |decisions: &Decisions| {
            build(&self.mem.state, &view, decisions, &given).expect("a night")
        };
        let mut decisions = self.decisions();
        let built = made(&decisions);
        assert_eq!(built, made(&decisions), "twice the same");
        let mut keys: Vec<_> = decisions.list.iter().map(|d| d.op.key()).collect();
        keys.sort();
        if keys.windows(2).all(|two| two[0] != two[1]) {
            decisions.list.reverse();
            assert_eq!(made(&decisions).files, built.files, "in reverse order");
        }
        let mut mem = self.mem.clone();
        for edit in &built.files {
            match edit {
                Edit::Put { path, bytes } => {
                    mem.files.0.insert(path.clone(), bytes.clone());
                }
                Edit::Remove { path } => {
                    mem.files.0.remove(path).expect("a file to remove");
                }
            }
        }
        let mut lines = BTreeSet::new();
        for change in &built.changes {
            // A key the ledger has counts once (D1 L2).
            if !matches!(change, Change::Event { key, .. } if !lines.insert(key.as_str())) {
                take(&mut mem.state, change);
            }
        }
        Out { built, mem }
    }

    /// Changes one decision's list of memories it was matched against.
    pub fn matching(mut self, at: &str, ids: &[&str]) -> Self {
        let mem = self.mem.clone();
        let (scope, node) = name(at);
        let mut list = self.list.iter_mut();
        let decision = list.find(|d| d.op.subject() == (&scope, &node));
        mem.matched(decision.expect("a decision"), ids);
        self
    }
}

/// Adds one change to dream state, as D1's rules say.
fn take(state: &mut State, change: &Change) {
    let event = match change {
        Change::Put {
            store,
            scope,
            id,
            item,
        } => {
            assert_eq!(*store, ItemStore::Candidates);
            let items = state.candidates.entry(scope.clone()).or_default();
            items.insert(id.clone(), item.clone());
            return;
        }
        Change::Remove { store, scope, id } => {
            assert_eq!(*store, ItemStore::Candidates);
            if let Some(items) = state.candidates.get_mut(scope) {
                items.remove(id);
            }
            return;
        }
        Change::Event { event, .. } => event.clone(),
    };
    let node = event.node().cloned().expect("an event of a memory");
    let known = state.ledger.nodes.entry(node).or_default();
    match event {
        Event::ScoreSet { value, .. } => known.score = Some(value),
        Event::Score { delta, .. } => {
            let old = known.score.expect("a score to change");
            let new = (i64::from(old) + delta).clamp(0, 100_000);
            known.score = Some(u32::try_from(new).expect("a score"));
        }
        Event::Bench {
            state,
            since,
            from,
            until,
            ..
        } => {
            known.bench = (state != BenchState::None).then_some(Bench {
                state,
                since,
                from,
                until,
            });
        }
        Event::Strike { task, day, .. } => known.strikes.push(Strike { task, day }),
        Event::Source { .. } => {}
        Event::Approved { hash, .. } => known.approved = Some(hash),
        Event::PlacedByUser { day, .. } => known.placed = Some(day),
        other => panic!("an event no operation has: {other:?}"),
    }
}

/// `kind id`.
pub fn said_of((kind, node, _): &OpKey) -> String {
    format!("{kind:?} {node}")
}

impl Out {
    /// What waits, each with its reason, in the order of the ids.
    pub fn waits(&self) -> Vec<String> {
        let say = |(key, why): &(OpKey, svapna_dream::WaitsFor)| {
            format!("{} {}", said_of(key), why.as_str())
        };
        let mut all: Vec<_> = self.built.waiting.iter().map(say).collect();
        all.sort();
        all
    }

    pub fn applied(&self) -> Vec<String> {
        self.built.touched.keys().map(said_of).collect()
    }

    pub fn faults(&self) -> Vec<String> {
        self.built
            .faults
            .iter()
            .map(|(key, _)| said_of(key))
            .collect()
    }

    /// The note's lines, sorted.
    pub fn told(&self) -> Vec<String> {
        let say = |told: &Told| match told {
            Told::Waits(_, id, why) => format!("waits {id} {}", why.as_str()),
            Told::Kept(_, id) => format!("kept {id}"),
            Told::NotApproved(_, id) => format!("notApproved {id}"),
            Told::RefusedThrice(_, id) => format!("refusedThrice {id}"),
            Told::Outside(_, id) => format!("outside {id}"),
            Told::WithoutMemory => "withoutMemory".to_owned(),
            other => panic!("a night without scores says {other:?}"),
        };
        let mut all: Vec<_> = self.built.told.iter().map(say).collect();
        all.sort();
        all
    }

    /// The keys of the night's ledger lines; a repeated one makes no second line (D1 L2).
    pub fn keys(&self) -> Vec<&str> {
        let mut seen = BTreeSet::new();
        let keys = self.built.changes.iter().filter_map(|change| match change {
            Change::Event { key, .. } => seen.insert(key.as_str()).then_some(key.as_str()),
            _ => None,
        });
        keys.collect()
    }

    /// The changed files, in short form.
    pub fn changed(&self) -> Vec<String> {
        let files = self.built.files.iter();
        files.map(|edit| short(edit.path().as_str())).collect()
    }

    pub fn has_key(&self, start: &str) -> bool {
        self.keys().iter().any(|key| key.starts_with(start))
    }
}

/// A file the user wrote: `v = 1`, with no evidence.
pub fn by_user(title: &str) -> NodeFile {
    let node = n(title);
    assert_eq!(node.format, Format::One);
    node
}

/// The index of conventions, and the one that follows it.
pub const INDEX: &str = "PA/xx000001";
pub const MORE: &str = "PA/xx000002";

/// The memory most small cases promote.
pub const NEW: &str = "PA/zz000001";

/// PA whose root opens the index with `count` conventions, the last link the next index with `more` of them.
pub fn conventions(count: usize, more: Option<usize>) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.root("PA", ["xx000001"]);
    let kind = Kind::ProjectConvention;
    let ids = |letter: char, count| (0..count).map(move |k| nth(letter, k));
    let first: Vec<String> = ids('k', count).collect();
    let second: Vec<String> = ids('m', more.unwrap_or(0)).collect();
    for node in first.iter().chain(&second) {
        mem.live(&format!("PA/{node}"), convention(node), 90_000);
    }
    let mut links = opens(first.iter().map(String::as_str));
    if more.is_some() {
        links.extend(opens(["xx000002"]));
        let below = opens(second.iter().map(String::as_str));
        let next = heading(kind, true, below);
        mem.files.add(&inside(MORE, "nodes"), next);
    }
    let index = heading(kind, false, links);
    mem.files.add(&inside(INDEX, "nodes"), index);
    mem
}

/// The same with [`NEW`], a convention, on the bench.
pub fn with_new(mut mem: Mem) -> Mem {
    mem.benched(NEW, convention("The new one"));
    mem
}

/// The most bytes [`longer`] can add.
pub const LONGER: usize = 320;

/// Makes a memory's entry line this much longer, by its summary and then its hint.
pub fn longer(files: &mut Files, at: &str, more: usize) {
    let first = more.min(180);
    files.edit(at, |node| {
        node.summary.push_str(&"x".repeat(first));
        node.open_when.push_str(&"x".repeat(more - first));
    });
}
