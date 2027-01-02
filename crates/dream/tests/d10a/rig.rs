//! A svapna home with real git, a chat store and dream state, and what the daemon does with them: nights, the user's own commits, undo and the cleaning after a chat.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use svapna_dream::note::{Before, Cost, NotDoneWhy, Telling};
use svapna_dream::scores::Facts;
use svapna_dream::view::{Judged, Lens, Refused, View};
use svapna_dream::{
    Behind, BenchState, Built, By, Change, Cleaning, Decision, Decisions, DreamError, DreamState,
    Event, Item, ItemStore, Keep, Lent, Night, NightEnd, Noted, Op, State, Status, Ties, Trigger,
    approved_hash, seen_in, without_chat,
};
use svapna_memory::{
    Action, AtTip, Change as Edit, CodeRef, CommitId, Date, DeleteReason, Kind, MAX_HISTORY,
    NodeFile, NodeId, RedactionValues, RefResult, RefResults, RefState, WriteInputs,
};
use svapna_protocol::{
    ChatKind, DreamNotesParams, DreamNotesResult, DreamRejectParams, DreamUndoLists,
    DreamUndoParams, SpanOrigin, UserMessageSpan,
};
use svapna_store::{
    ChatId, Clock as _, ProjectId, Purge, RunId, Store, parse_rfc3339, rfc3339_utc,
};

use crate::build::{Files, full, project_id};
use crate::cast::*;
use crate::h::{From, Lab, NewCommit, Template, TestClock, Texts, far, put_file, real_git};
use crate::home::{CH1, CH2, CH3, Home, Seam, World};
use crate::lab::{all_found, day, name};
use crate::night_rig::files_at;
use crate::nodes::{id, stamp, t0};
use crate::user::{Hand, diff, take_out};

const DAY: u64 = 24 * 60 * 60;

pub fn time(text: &str) -> SystemTime {
    parse_rfc3339(text).expect("a time")
}

/// When NIGHT(n) commits, 22:40 in Kolkata.
pub fn night_time(n: i64) -> SystemTime {
    let first = time("2026-12-22T17:10:00Z");
    let away = Duration::from_secs(n.unsigned_abs() * DAY);
    if n < 0 { first - away } else { first + away }
}

/// The program around a night.
struct Program {
    values: Option<RedactionValues>,
    missing: BTreeSet<String>,
    noted: BTreeMap<NodeId, Noted>,
    before: Vec<Before>,
    not_done: BTreeSet<NotDoneWhy>,
    cost: Vec<Cost>,
    built: Mutex<Vec<Built>>,
}

impl Lent for Program {
    fn values(&self) -> Option<RedactionValues> {
        self.values.clone()
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let mut all = RefResults::default();
        for (project, code) in refs {
            all.insert(project, code, RefResult::Present);
        }
        all
    }

    fn look_at(&self, _: &ProjectId, _: CommitId, refs: &[CodeRef]) -> Vec<RefState> {
        let state = |code: &CodeRef| RefState {
            at_commit: svapna_memory::AtCommit::Present,
            at_tip: if self.missing.contains(&code.path) {
                AtTip::PathMissing
            } else {
                AtTip::Present
            },
            tip: None,
            symbol: svapna_memory::SymbolState::None,
        };
        refs.iter().map(state).collect()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        self.built.lock().expect("built").push(built.clone());
        let telling = Telling {
            noted: &self.noted,
            before: &self.before,
            not_done: &self.not_done,
            cost: &self.cost,
        };
        telling.note(built)
    }
}

/// What one night decides.
pub struct Tonight {
    pub files: Files,
    pub state: State,
    pub day: Date,
    pub list: Vec<Decision>,
    pub events: Vec<Change>,
    pub noted: BTreeMap<NodeId, Noted>,
    pub not_done: BTreeSet<NotDoneWhy>,
    pub cost: Vec<Cost>,
    pub values: Option<RedactionValues>,
    missing: BTreeSet<String>,
}

impl Tonight {
    fn decide(&mut self, op: Op, own: Vec<Change>, keep: Option<Item>) {
        let (scope, node) = op.subject();
        let (scope, node) = (scope.clone(), node.clone());
        let made_on = seen_in(&self.files.view(), &scope, &node).expect("a file");
        let store = ItemStore::Candidates;
        let put = |item: Item| Change::Put {
            store,
            scope: scope.clone(),
            id: node.clone(),
            item,
        };
        let back = keep.clone().map(put).into_iter().collect();
        self.list.push(Decision {
            op,
            made_on,
            matched: BTreeMap::new(),
            own,
            back,
            keep: keep.map(|item| Keep {
                store,
                scope: scope.clone(),
                id: node.clone(),
                item,
            }),
            refusals: 0,
            ties: Ties::default(),
        });
    }

    fn record(&self, at: &str) -> Option<Item> {
        let (scope, node) = name(at);
        self.state.candidates.get(&scope)?.get(&node).cloned()
    }

    fn bench_line(&self, node: &str, state: BenchState) -> Change {
        bench_line(node, state, self.day.as_str())
    }

    /// A new memory for the bench, with the record that stays while it is there.
    pub fn bench(&mut self, at: &str, node: NodeFile, said: &[Said], claim: &Claim) {
        let (scope, node_id) = name(at);
        let short = node_id.to_string();
        let node = Box::new(NodeFile {
            id: node_id,
            scope: scope.kind(),
            ..node
        });
        let mut own = vec![
            approved(&node),
            self.bench_line(&short, BenchState::Probation),
        ];
        own.extend(said.iter().map(|one| one.line(&short)));
        own.push(claim.put(at.split_once('/').expect("a scope").0));
        let mut open = claim.clone().with("state", "open".into());
        open.0.as_object_mut().expect("an object").remove("bench");
        self.decide(Op::Bench { scope, node }, own, Some(open.item()));
    }

    pub fn promote(&mut self, at: &str) {
        let (scope, id) = name(at);
        let set = Event::ScoreSet {
            node: id.clone(),
            value: 50_000,
            day: self.day.clone(),
        };
        let own = vec![
            Change::Event {
                key: format!("scoreSet:{id}:promoted"),
                event: set,
            },
            self.bench_line(id.as_str(), BenchState::None),
            gone_record(at),
        ];
        let keep = self.record(at);
        let conflicts = Vec::new();
        let op = Op::Promote {
            scope,
            id,
            conflicts,
        };
        self.decide(op, own, keep);
    }

    pub fn evidence(&mut self, at: &str, said: &[Said]) {
        let (scope, id) = name(at);
        let own = said.iter().map(|one| one.line(id.as_str())).collect();
        let items = said.iter().map(Said::evidence).collect();
        self.decide(Op::AddEvidence { scope, id, items }, own, None);
    }

    pub fn delete(&mut self, at: &str, reason: DeleteReason) {
        let (scope, id) = name(at);
        let own = match self.record(at) {
            Some(_) => vec![
                self.bench_line(id.as_str(), BenchState::None),
                gone_record(at),
            ],
            None => Vec::new(),
        };
        self.decide(Op::Delete { scope, id, reason }, own, None);
    }

    /// Its code is gone, so it is hidden.
    pub fn hide(&mut self, at: &str) {
        let (scope, id) = name(at);
        let refs = self.files.node(&at.replace('/', "/nodes/")).code_refs;
        self.missing.extend(refs.into_iter().map(|code| code.path));
        let line = self.bench_line(id.as_str(), BenchState::Stale);
        self.decide(Op::BenchStale { scope, id }, vec![line], None);
    }

    pub fn demote(&mut self, at: &str) {
        let (scope, id) = name(at);
        self.decide(Op::Demote { scope, id }, Vec::new(), None);
    }

    /// The fixture FULLNIGHT.
    pub fn full(&mut self) {
        self.full_with(&[wait_said()]);
    }

    /// The same, with WAIT resting on these words.
    pub fn full_with(&mut self, wait: &[Said]) {
        self.promote("PA/pnpm0001");
        self.bench_wait_of(wait);
        self.bench_hold();
        self.delete("PA/fade0001", DeleteReason::Faded);
        self.hide("PA/ptrz0001");
        self.demote("PA/rtpf0001");
        let more = typed(CH1, 2, "MARK-T2 snapshot tests again");
        self.evidence("PA/tests001", &[more]);
    }

    pub fn bench_wait(&mut self) {
        self.bench_wait_of(&[wait_said()]);
    }

    pub fn bench_wait_of(&mut self, said: &[Said]) {
        let claim = Claim::new(WAIT, "preference", "MARK-CW short commit messages", said)
            .with("item", ITEM.into())
            .benched(false);
        let mut item = waiting(ITEM, "MARK-W1 short commit messages", &said[0], Some(WAIT));
        self.events.extend(item.pop());
        let node = preference("Short commit messages", said);
        self.bench("PA/cmmt0001", node, said, &claim);
    }

    pub fn bench_hold(&mut self) {
        let said = [hold_said()];
        let words = "MARK-CH push after the tests";
        let claim = Claim::new(HOLD, "behavior", words, &said).benched(true);
        let node = memory("Push after the tests pass", Kind::Behavior, &said);
        self.bench("PA/psh00001", node, &said, &claim);
    }
}

fn gone_record(at: &str) -> Change {
    let (scope, id) = name(at);
    Change::Remove {
        store: ItemStore::Candidates,
        scope,
        id,
    }
}

fn approved(node: &NodeFile) -> Change {
    let hash = approved_hash(node);
    Change::Event {
        key: format!("approved:{}", node.id),
        event: Event::Approved {
            node: node.id.clone(),
            hash,
        },
    }
}

/// The computer: the home and svapna running on it, without a daemon.
pub struct Pc {
    svapna: Option<World>,
    pub home: Home,
    clock: Arc<TestClock>,
    pub store: Store,
    pub values: Mutex<Option<RedactionValues>>,
    missing: Mutex<BTreeSet<String>>,
}

impl Pc {
    /// BASE at noon of 25 Dec, with a waiting item and NEW on the bench since NIGHT(-1).
    pub fn new(label: &str) -> Self {
        Self::of(label, &base(), base_seed())
    }

    /// Any memory, with these changes of dream state.
    pub fn of(label: &str, files: &Files, seed: Vec<Change>) -> Self {
        static ROOT: Template = Template::new();
        let root = || Texts::from([("user/root.md".to_owned(), String::new())]);
        let mut lab = Lab::copy(label, &ROOT, root);
        let puts = files.0.iter();
        let puts = puts.map(|(path, bytes)| put_file(path.as_str(), bytes));
        let message = "svapna memory: init\n\nSvapna-Actor: svapna\nSvapna-Action: init\n";
        let first = NewCommit::new(From::Nothing, message, puts.collect());
        lab.mem.commit = lab.import(&[first])[0];
        lab.set_live(lab.mem.commit);
        lab.record(Some(lab.mem.commit), None);
        let home = Home::of(lab);
        let store = Store::with_clock(home.lab.home.clone(), home.fc.clone());
        let mut pc = Self {
            svapna: None,
            home,
            clock: Arc::new(TestClock::new()),
            store,
            values: Mutex::new(Some(RedactionValues::default())),
            missing: Mutex::default(),
        };
        pc.open();
        pc.set("2026-12-20T06:00:00Z");
        for (chat, project) in [(CH1, "PA"), (CH2, "PA"), (CH3, "PB")] {
            pc.chat(chat, project, 9);
        }
        pc.set("2026-12-21T17:10:00Z");
        pc.change(seed);
        pc.w().know_deleted(&pc.store).expect("the deleted chats");
        pc.set("2026-12-25T06:30:00Z");
        pc
    }

    pub fn change(&self, changes: Vec<Change>) {
        let made = self.w().change(By::User, |_| changes);
        made.expect("the change");
    }

    /// A chat with this many messages of three spans each.
    pub fn chat(&self, chat: &str, project: &str, messages: usize) {
        let chat = ChatId::parse(chat).expect("a chat");
        let project = project_id(project);
        let store = &self.store;
        let made = store.create_chat_as(&chat, &project, "C:\\work", ChatKind::Chat);
        made.expect("the chat");
        for n in 0..messages {
            let span = |part: usize| UserMessageSpan {
                text: format!("said {n} {part}"),
                origin: SpanOrigin::Typed,
            };
            let spans: Vec<_> = (0..3).map(span).collect();
            let stored = store.record_user_message(&chat, &spans);
            stored.expect("the message");
        }
    }

    pub fn w(&self) -> &World {
        self.svapna.as_ref().expect("svapna")
    }

    pub fn seam(&self) -> &Seam {
        &self.w().seam
    }

    pub fn open(&mut self) {
        let seam = Seam::new(&self.home.lab.home);
        let open = self.home.lab.opening().seams(seam.memory()).open();
        self.clock = Arc::clone(&open.clock);
        self.tick();
        let mem = Arc::new(open.repo);
        let _ = mem.status();
        let (home, clock) = (self.home.lab.home.clone(), self.home.fc.clone());
        let dreams = DreamState::open_with(home, clock, Arc::clone(&mem), seam.dreams());
        self.svapna = Some(World {
            dreams: Arc::new(dreams),
            mem,
            reader: open.reader,
            hook: open.hook,
            seam,
        });
    }

    /// Ends svapna, and starts it again as the daemon does.
    pub fn restart(&mut self) {
        self.close();
        self.open();
        self.w().recover().expect("the start");
        self.clean();
    }

    /// Another computer as this one is now; svapna runs on neither.
    pub fn twin(&mut self, label: &str) -> Self {
        self.close();
        let home = self.home.twin(label);
        let store = Store::with_clock(home.lab.home.clone(), home.fc.clone());
        Self {
            svapna: None,
            home,
            clock: Arc::new(TestClock::new()),
            store,
            values: Mutex::new(self.values.lock().expect("the values").clone()),
            missing: Mutex::new(self.missing.lock().expect("the missing").clone()),
        }
    }

    pub fn close(&mut self) {
        if let Some(world) = &self.svapna {
            world.seam.calm();
        }
        self.svapna = None;
    }

    /// Memory's clock at the time of dream state's.
    fn tick(&self) {
        let now = self.home.fc.now();
        self.clock
            .at(now.duration_since(t0()).expect("after memory was made"));
    }

    pub fn set(&self, at: &str) {
        self.home.fc.set(at);
        self.tick();
    }

    pub fn files(&self) -> Files {
        files_at(&self.home.lab, self.home.lab.live())
    }

    pub fn has(&self, at: &str) -> bool {
        self.files().0.contains_key(&full(at))
    }

    pub fn state(&self) -> State {
        (*self.w().read().expect("the state")).clone()
    }

    /// One act of the user's in memory, with what follows from it.
    pub fn acts(&self, action: Action, change: impl FnOnce(&mut Files)) -> CommitId {
        let old = self.files();
        self.writes(&[], action, &old, &old.with(change))
            .expect("the user's act")
    }

    fn writes(
        &self,
        items: &[NodeId],
        action: Action,
        old: &Files,
        new: &Files,
    ) -> Result<CommitId, DreamError> {
        let edits = diff(old, new);
        let hand = Hand::of(self.w(), Arc::default());
        self.w().with_commit(items, || {
            let made = hand.try_on(hand.at(), &edits, action);
            made.map_err(DreamError::from)
        })
    }

    /// Another program's commit, and the user's yes to it.
    pub fn outside(&self, change: impl FnOnce(&mut Files)) {
        let old = self.files();
        let edits = diff(&old, &old.with(change)).into_iter();
        let edits = edits.map(|edit| match edit {
            Edit::Put { path, bytes } => put_file(path.as_str(), bytes),
            Edit::Remove { path } => crate::h::Change::Remove(path.to_string()),
        });
        let live = self.home.lab.live();
        let commit = NewCommit::new(From::At(live), "by another program", edits.collect());
        let outside = self.home.lab.import(&[commit])[0];
        self.home.lab.set_live(outside);
        let mem = &self.w().mem;
        let _ = mem.recheck(Some(real_git()));
        let status = mem.status();
        let inputs = inputs(&self.files(), &[]);
        let made = mem.acknowledge(status.live, status.last, &inputs);
        made.expect("the acknowledge");
    }

    /// NIGHT(n), which must come to its end with everything it decided.
    #[track_caller]
    pub fn night(&self, n: i64, decide: impl FnOnce(&mut Tonight)) -> RunId {
        let (run, end, built) = self.try_night(night_time(n), decide);
        let end = end.unwrap_or_else(|e| panic!("NIGHT({n}): {e}"));
        assert_ne!(end, NightEnd::Later, "NIGHT({n})");
        let last = built.last().expect("a build");
        assert!(last.waiting.is_empty(), "NIGHT({n}): {:?}", last.waiting);
        assert!(last.faults.is_empty(), "NIGHT({n}): {:?}", last.faults);
        run
    }

    /// A night at any time, however it ends, with all that was built.
    pub fn try_night(
        &self,
        at: SystemTime,
        decide: impl FnOnce(&mut Tonight),
    ) -> (RunId, Result<NightEnd, DreamError>, Vec<Built>) {
        let text = rfc3339_utc(at);
        self.set(&text);
        let run = self.w().begin(Trigger::Schedule).expect("begin");
        let before = rfc3339_utc(at - Duration::from_secs(DAY));
        let ended = Event::Day {
            project: project_id("PA"),
            day: day(&before[..10]),
        };
        let mut tonight = Tonight {
            files: self.files(),
            state: self.state(),
            day: day(&text[..10]),
            list: Vec::new(),
            events: vec![Change::Event {
                key: ended.own_key().expect("a key"),
                event: ended,
            }],
            noted: BTreeMap::new(),
            not_done: BTreeSet::new(),
            cost: Vec::new(),
            values: self.values.lock().expect("the values").clone(),
            missing: self.missing.lock().expect("the code").clone(),
        };
        decide(&mut tonight);
        let mut missing = self.missing.lock().expect("the code");
        missing.clone_from(&tonight.missing);
        drop(missing);
        let before = self.w().notes_before(&*self.home.fc);
        let program = Program {
            values: tonight.values,
            missing: tonight.missing,
            noted: tonight.noted,
            before: before.expect("the older notes"),
            not_done: tonight.not_done,
            cost: tonight.cost,
            built: Mutex::default(),
        };
        let decisions = Decisions {
            base: self.w().at(),
            at: stamp(&format!("{}Z", &text[..19])),
            day: tonight.day,
            dream_logic: "1".to_owned(),
            index_ids: BTreeMap::new(),
            events: tonight.events,
            tied: Vec::new(),
            list: tonight.list,
            taken: BTreeMap::new(),
            facts: Some(Facts {
                model: "6a5ec930".to_owned(),
                ..Facts::default()
            }),
        };
        let end = run.commit_night(decisions, &program);
        let built = program.built.into_inner().expect("built");
        (run.id().clone(), end, built)
    }

    /// The note of a run, as its file has it.
    pub fn note(&self, run: &RunId) -> Option<Value> {
        let files = self.home.run_files(run);
        let text = files.get("note.json")?;
        Some(serde_json::from_str(text).expect("a note"))
    }

    pub fn view<T>(&self, look: impl FnOnce(&View<'_>) -> T) -> T {
        let values = self.values.lock().expect("the values").clone();
        let lens = Lens {
            memory: Some((&self.w().reader, self.w().at())),
            values: values.as_ref(),
            deadline: far(),
        };
        look(&self.w().view(lens).expect("a view"))
    }

    pub fn notes(&self) -> DreamNotesResult {
        let (before, limit) = (None, 10);
        let params = DreamNotesParams { before, limit };
        let notes = self.view(|view| view.notes(&params));
        notes.expect("the notes")
    }

    pub fn preview(&self) -> Result<DreamUndoLists, Refused> {
        self.preview_without(&[])
    }

    /// The same, where the code of these memories can't be found.
    pub fn preview_without(&self, code: &[&str]) -> Result<DreamUndoLists, Refused> {
        let no_code = code.iter().map(|node| id(node)).collect();
        self.view(|view| {
            let undoing = view.undoing(&self.store, &no_code)?;
            Ok(view.show_undo(&undoing))
        })
    }

    /// `dream.undo` of the newest night, right after its preview.
    pub fn undo(&self) -> Result<CommitId, Refused> {
        let shown = self.preview()?;
        self.undo_as(&shown.run, &shown.base, &[])
    }

    pub fn undo_as(&self, run: &str, base: &str, code: &[&str]) -> Result<CommitId, Refused> {
        let params = DreamUndoParams {
            run: run.to_owned(),
            base: base.to_owned(),
        };
        let no_code = code.iter().map(|node| id(node)).collect();
        let undoing = self.view(|view| {
            view.may_undo(&params)?;
            let undoing = view.undoing(&self.store, &no_code)?;
            view.is_as_shown(&undoing, &params)?;
            Ok::<_, Refused>(undoing)
        })?;
        let inputs = inputs(&self.files(), &undoing.changes);
        let items = undoing.items.iter();
        let items: Vec<NodeId> = items.map(|(_, item)| item.clone()).collect();
        self.w().with_commit(&items, || {
            let mem = &self.w().mem;
            let made = mem.write_undo(&undoing.changes, undoing.base, &inputs, &undoing.run);
            made.map_err(|error| Refused::Failed(error.into()))
        })
    }

    /// `dream.reject` of what is no memory yet.
    pub fn reject_candidate(&self, node: &str) -> Result<Judged, Refused> {
        let params = DreamRejectParams {
            id: node.to_owned(),
            base: self.w().at().to_string(),
            orphans: None,
        };
        self.view(|view| view.reject(&params))
    }

    /// A dream's commit that changes nothing but places, so that no later night counts as the newest.
    pub fn dream_moves(&self, change: impl FnOnce(&mut Files)) {
        let old = self.files();
        let edits = diff(&old, &old.with(change));
        let run = self.w().begin(Trigger::Schedule).expect("begin");
        let night = Night {
            memory: Some(crate::home::edits(edits)),
            ..Night::default()
        };
        let done = run.commit(self.w().at(), |_| Ok(night));
        done.expect("the moves");
    }

    /// The index of pointers that a night made in PB.
    pub fn pointers(&self) -> String {
        let links = self.files().node("PB/root").links;
        assert_eq!(links.len(), 1);
        links[0].to.to_string()
    }

    /// Makes the task a chat's words are from.
    pub fn task(&self, said: &Said) {
        let record = json!({ "taskId": said.task, "outcome": "completed" });
        let record = record.as_object().expect("an object");
        let stored = self.store.append_task(&said.chat, record);
        stored.expect("the task");
    }

    /// Damages the ledger, and lets the user start dreams fresh.
    pub fn fresh(&self) {
        self.home.write("ledger.jsonl", "damaged\ndamaged\n");
        let w = self.w();
        let _ = w.recover();
        let Status::Unavailable { reason } = w.status() else {
            panic!("dream state isn't damaged: {:?}", w.status());
        };
        w.start_fresh(&reason).expect("the fresh start");
    }

    /// The user's reject of a memory without children, from the commit on.
    pub fn reject(&self, at: &str) -> CommitId {
        self.takes_out(at, DeleteReason::UserRejected)
            .expect("the reject")
    }

    pub fn takes_out(&self, at: &str, reason: DeleteReason) -> Result<CommitId, DreamError> {
        let (_, node) = name(at);
        let state = self.state();
        let items = state.pending.values().flatten();
        let items = items.filter(|(_, item)| item.get("candidate") == Some(&node.as_str().into()));
        let items: Vec<_> = items.map(|(item, _)| item.clone()).collect();
        let old = self.files();
        let live = at.replace('/', "/nodes/");
        let place = if old.0.contains_key(&full(&live)) {
            live
        } else {
            at.replace('/', "/bench/")
        };
        let new = old.with(|t| take_out(t, &place, reason));
        self.writes(&items, Action::Delete, &old, &new)
    }

    /// `chat.delete` with these ticks, up to the moment at which the chat is gone.
    pub fn delete_chat(
        &self,
        chat: &str,
        memories: &[&str],
        items: &[&str],
    ) -> Result<(), Refused> {
        let chat = ChatId::parse(chat).expect("a chat");
        let own = |all: &[&str]| all.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let (memories, items) = (own(memories), own(items));
        let purge = self.view(|view| view.ticked(&self.store, &chat, (&memories, &items)))?;
        self.delete_with(&chat, purge);
        Ok(())
    }

    pub fn delete_with(&self, chat: &ChatId, purge: Purge) {
        self.w().mark_deleted(chat, &purge);
        let gone = self.store.delete_chat_with(chat, Some(purge));
        gone.expect("the delete");
    }

    /// The cleaning after every deleted chat; what fails waits.
    pub fn clean(&self) {
        self.w()
            .know_deleted(&self.store)
            .expect("the deleted chats");
        for chat in self.w().purges() {
            if self.clean_one(&chat).is_err() {
                assert!(self.w().purge_waits());
            }
        }
    }

    pub fn clean_one(&self, chat: &ChatId) -> Result<(), DreamError> {
        let deleted = self.store.deleted_chats().expect("the deleted chats");
        let known = deleted.into_iter().find(|deleted| deleted.chat == *chat);
        let known = known.expect("a deleted chat");
        let cleaning = self.w().clean(chat, known.shape)?;
        let head = self.forget(&cleaning)?;
        cleaning.settle(&self.w().reader.tree_view(head, far())?)?;
        self.store.purged(chat).map_err(DreamError::from)?;
        drop(cleaning);
        self.w().unmark(chat);
        Ok(())
    }

    fn forget(&self, cleaning: &Cleaning<'_>) -> Result<CommitId, DreamError> {
        let w = self.w();
        loop {
            let head = w.at();
            let mut behind = cleaning.behind(&w.reader, head, far())?;
            let is_ours = |one: &svapna_dream::Resting| {
                let place = (&one.scope, &one.id);
                let all = w.reader.memory_history(head, place, MAX_HISTORY, far());
                let entries = all.expect("the history").entries.into_iter();
                let mut trailers = entries.filter_map(|entry| entry.trailers);
                trailers.any(|own| own.chat_deleted.as_ref() == Some(cleaning.chat()))
            };
            behind.listed.retain(|one| !is_ours(one));
            if behind == Behind::default() {
                return Ok(head);
            }
            let spare = behind.listed.iter().take(10);
            let spare = spare.map(|_| w.reader.new_id(head, far()));
            let spare = spare.collect::<Result<Vec<_>, _>>()?;
            let tree = w.reader.tree_view(head, far())?;
            let values = self.values.lock().expect("the values").clone();
            let values = values.unwrap_or_default();
            let changes = without_chat(&tree, &behind, spare, &values, self.home.fc.now())?;
            let inputs = WriteInputs {
                values,
                ..inputs(&self.files(), &changes)
            };
            let chat = cleaning.chat();
            let made = w.mem.write_chat_deleted(&changes, head, &inputs, chat)?;
            if made == head {
                return Ok(head);
            }
        }
    }

    /// The keys of the ledger's lines.
    pub fn keys(&self) -> Vec<String> {
        let text = self.home.text("ledger.jsonl");
        let keys = text.lines().map(|line| {
            let line: Value = serde_json::from_str(line).expect("a line");
            line["key"].as_str().expect("a key").to_owned()
        });
        keys.collect()
    }

    pub fn is_deleted(&self, chat: &ChatId) -> bool {
        let origin = self.store.chat_origin(chat).expect("a read");
        origin.is_none_or(|origin| origin.deleted)
    }

    /// Dream state's files change no more once this step is reached, as if svapna had ended there.
    pub fn ends_at(&self, step: &str) {
        let seam = self.seam().clone();
        if ["write ", "append ", "delete "]
            .iter()
            .any(|op| step.starts_with(op))
        {
            seam.refuse(step);
            return;
        }
        let own = seam.clone();
        seam.on(step, move || {
            for op in ["mkdir ", "write ", "append ", "rename ", "delete "] {
                own.refuse(op);
            }
        });
    }

    /// Whether a word is in memory now.
    pub fn is_live(&self, word: &str) -> bool {
        let mut files = self.files().0.into_values();
        files.any(|bytes| String::from_utf8_lossy(&bytes).contains(word))
    }

    /// The files below `dreams\` that hold a word.
    pub fn found(&self, word: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut folders = vec![self.home.lab.home.join("dreams")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("a folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let bytes = std::fs::read(&path).expect("a file");
                if String::from_utf8_lossy(&bytes).contains(word) {
                    found.push(self.seam().name(&path));
                }
            }
        }
        found.sort();
        found
    }

    pub fn record(&self, at: &str) -> Option<Item> {
        let (scope, node) = name(at);
        self.state().candidates.get(&scope)?.get(&node).cloned()
    }

    pub fn waits(&self, item: &str) -> Option<Item> {
        let (scope, node) = name(&format!("PA/{item}"));
        self.state().pending.get(&scope)?.get(&node).cloned()
    }
}

/// Every code reference is found.
fn inputs(old: &Files, changes: &[Edit]) -> WriteInputs {
    let new = old.with(|t| {
        for change in changes {
            if let Edit::Put { path, bytes } = change {
                t.0.insert(path.clone(), bytes.clone());
            }
        }
    });
    WriteInputs {
        refs: Some(all_found(&new)),
        ..WriteInputs::default()
    }
}

/// The dream state of BASE.
pub fn base_seed() -> Vec<Change> {
    let mut seed: Vec<Change> = SCORES.iter().map(|(node, at)| score(node, *at)).collect();
    seed.push(bench_line(FADE, BenchState::Deletion, "2026-11-25"));
    seed.push(kept_index());
    let text = "MARK-W1 short commit messages";
    seed.extend(waiting(ITEM, text, &wait_said(), None));
    let new = base().node(&bench(NEW));
    seed.extend(on_the_bench(NEW, &new, &new_said()));
    let claim = Claim::new(NEW, "convention", "MARK-CN use pnpm", &new_said());
    seed.push(claim.benched(false).put("PA"));
    seed
}

/// PIDX is empty, and a dream would take it away if the user hadn't put it there.
fn kept_index() -> Change {
    let day = day("2026-12-10");
    let node = id(PIDX);
    Change::Event {
        key: format!("placedByUser:{PIDX}:first"),
        event: Event::PlacedByUser { node, day },
    }
}

/// The ledger's lines of a memory on probation.
pub fn on_the_bench(node: &str, file: &NodeFile, said: &[Said]) -> Vec<Change> {
    let mut lines = vec![
        approved(&NodeFile {
            id: id(node),
            ..file.clone()
        }),
        bench_line(node, BenchState::Probation, "2026-12-21"),
    ];
    lines.extend(said.iter().map(|one| one.line(node)));
    lines
}

/// One line of a trace, resting on these chats.
pub fn traced(key: &str, chats: &[&str], words: &str) -> String {
    let line = json!({ "v": 1, "key": key, "chats": chats, "text": words });
    format!("{line}\n")
}
