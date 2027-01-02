//! DREAM: a daemon on the memory BASE with its chats recorded, whose nights decide what the test says.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_daemon_lib::StepsMaker;
use svapna_dream::note::{Before, Note, Telling};
use svapna_dream::scores::Facts;
use svapna_dream::{
    BenchState, Built, By, Caller, Change, Decision, Decisions, DreamError, Dropped, Event,
    ItemStore, Keep, Lent, NightEnd, Noted, Op, Run, StepResult, Steps, approved_hash,
};
use svapna_memory::{
    CodeRef, CommitId, DeleteReason, Kind, NodeFile, NodeId, RedactionValues, RefResult,
    RefResults, RefState,
};
use svapna_provider::clock::BoxFuture;
use svapna_store::layout::{chat_dir, meta_path};
use svapna_store::{ChatId, Clock, ProjectId, rfc3339_utc_seconds};

use crate::build::{Files, full, scope_of};
use crate::cast::*;
use crate::d3::{self, FIFTY, Mem};
use crate::fc::{FakePc, Fc};
use crate::h::{From, Lab, NewCommit, Template, Texts, put, put_file};
use crate::home::{CH1, CH2, CH3, Home, day};
use crate::nodes::{PA, PB, id, stamp};
use crate::rec::{Pc, edit, end_record, tk};
use crate::script::Script;
use crate::tf::Tf;
use crate::w::*;
use crate::x::*;

/// What one night decides.
struct Plan {
    base: CommitId,
    day: String,
    list: Vec<Decision>,
    events: Vec<Change>,
    noted: BTreeMap<NodeId, Noted>,
    before: Vec<Before>,
}

/// The nights to come; one without a plan finds nothing.
#[derive(Clone, Default)]
pub struct Nights {
    queue: Arc<Mutex<VecDeque<Arc<Plan>>>>,
}

impl Nights {
    /// The steps of a run: the script's, whose last one makes the night.
    fn steps(&self, off: &Off) -> StepsMaker {
        let (nights, script, fc) = (self.clone(), off.script.clone(), off.fc.clone());
        Arc::new(move || {
            Box::new(Planned {
                nights: nights.clone(),
                script: script.steps(),
                fc: fc.clone(),
            })
        })
    }

    fn next(&self) -> Option<Arc<Plan>> {
        self.queue.lock().expect("nights").front().cloned()
    }
}

struct Planned {
    nights: Nights,
    script: Box<dyn Steps>,
    fc: Fc,
}

impl Steps for Planned {
    fn late_facts<'a>(&'a mut self, run: &'a Run) -> BoxFuture<'a, StepResult> {
        self.script.late_facts(run)
    }

    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.script.read(caller)
    }

    fn labels<'a>(&'a mut self, run: &'a Run) -> BoxFuture<'a, StepResult> {
        self.script.labels(run)
    }

    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.script.group(caller)
    }

    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.script.debate(caller)
    }

    fn promotions<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.script.promotions(caller)
    }

    fn build(&mut self, run: &Run) -> Result<NightEnd, DreamError> {
        let Some(plan) = self.nights.next() else {
            return self.script.build(run);
        };
        let decisions = Decisions {
            base: plan.base,
            at: stamp(&rfc3339_utc_seconds(self.fc.now())),
            day: day(&plan.day),
            dream_logic: "1".to_owned(),
            index_ids: BTreeMap::new(),
            events: plan.events.clone(),
            tied: Vec::new(),
            taken: BTreeMap::new(),
            list: plan.list.clone(),
            facts: Some(Facts {
                model: "01234567".to_owned(),
                ..Facts::default()
            }),
        };
        let end = run.commit_night(decisions, &Program(&plan));
        let end = end.inspect_err(|error| eprintln!("the night can't be made: {error:?}"))?;
        assert_ne!(end, NightEnd::Later, "the night is put off");
        self.nights.queue.lock().expect("nights").pop_front();
        Ok(end)
    }
}

struct Program<'a>(&'a Plan);

impl Lent for Program<'_> {
    fn values(&self) -> Option<RedactionValues> {
        Some(RedactionValues::default())
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let mut results = RefResults::default();
        for (project, code) in refs {
            results.insert(project, code, RefResult::Present);
        }
        results
    }

    fn look_at(&self, _: &ProjectId, _: CommitId, _: &[CodeRef]) -> Vec<RefState> {
        Vec::new()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        let telling = Telling {
            noted: &self.0.noted,
            before: &self.0.before,
            not_done: &BTreeSet::new(),
            cost: &[],
        };
        telling.note(built)
    }
}

fn halves(at: &str) -> (&str, &str) {
    at.split_once('/').expect("a scope")
}

/// The decisions of one night, on memory as it is.
pub struct Deal {
    pub mem: Mem,
    pub day: String,
    list: Vec<Decision>,
    pub events: Vec<Change>,
    noted: BTreeMap<NodeId, Noted>,
}

impl Deal {
    fn add(&mut self, op: Op, own: Vec<Change>, record: Option<&Claim>) {
        let mut decision = self.mem.decide(op);
        decision.own = own;
        decision.back = Vec::new();
        if let (Some(keep), Some(record)) = (decision.keep.take(), record) {
            let item = record.item();
            decision.keep = Some(Keep { item, ..keep });
        }
        self.list.push(decision);
    }

    fn benched_as(&self, node: &str, state: BenchState) -> Change {
        bench_line(node, state, &self.day)
    }

    /// A claim whose debate was won goes on the bench.
    pub fn bench(&mut self, at: &str, file: NodeFile, record: &Claim, said: &[Said], days: usize) {
        let op = d3::bench(at, file);
        let Op::Bench { node: file, .. } = &op else {
            unreachable!("a bench");
        };
        let (scope, node) = halves(at);
        let mut own = vec![
            approved(node, file),
            self.benched_as(node, BenchState::Probation),
        ];
        own.extend(said.iter().map(|said| said.line(node)));
        own.push(record.put(scope));
        if record.0.get("item") == Some(&json!(ITEM)) {
            own.extend(waiting(ITEM, &said[0].words, &said[0], Some(node)));
        }
        self.noted.insert(id(node), Noted::Benched(days));
        self.add(op, own, Some(record));
    }

    pub fn promote(&mut self, at: &str, record: &Claim) {
        let (scope, node) = halves(at);
        let set = Change::Event {
            key: format!("scoreSet:{node}:promoted:{}", self.day),
            event: Event::ScoreSet {
                node: id(node),
                value: FIFTY,
                day: day(&self.day),
            },
        };
        let gone = Change::Remove {
            store: ItemStore::Candidates,
            scope: scope_of(scope),
            id: id(node),
        };
        let own = vec![set, self.benched_as(node, BenchState::None), gone];
        self.noted.insert(id(node), Noted::Promoted);
        self.add(d3::promote(at), own, Some(record));
    }

    pub fn learn(&mut self, at: &str, said: &[Said]) {
        let own = said.iter().map(|said| said.line(halves(at).1)).collect();
        let items: Vec<_> = said.iter().map(Said::evidence).collect();
        self.add(d3::learn(at, items), own, None);
    }

    pub fn delete(&mut self, at: &str, reason: DeleteReason) {
        self.add(d3::delete(at, reason), Vec::new(), None);
    }

    /// One on the bench goes, because the user said otherwise.
    pub fn contradicted(&mut self, at: &str) {
        let why = Noted::Dropped(Dropped::Contradicted);
        self.noted.insert(id(halves(at).1), why);
        self.delete(at, DeleteReason::Dropped);
    }

    pub fn hide(&mut self, at: &str) {
        let own = vec![self.benched_as(halves(at).1, BenchState::Stale)];
        self.add(d3::hide(at), own, None);
    }

    pub fn demote(&mut self, at: &str) {
        let own = vec![self.benched_as(halves(at).1, BenchState::Deletion)];
        self.add(d3::demote(at), own, None);
    }

    pub fn score(&mut self, node: &str, delta: i64) {
        self.events.push(Change::Event {
            key: format!("score:{node}:{}", self.day),
            event: Event::Score {
                node: id(node),
                delta,
                day: day(&self.day),
            },
        });
    }

    /// Everything a night can do, all at once.
    pub fn full(&mut self) {
        let again = typed(CH2, 9, "MARK-T2 snapshots again");
        self.promote("PA/pnpm0001", &new_record());
        self.bench(
            "PA/cmmt0001",
            wait_file(),
            &wait_record(),
            &[wait_said()],
            3,
        );
        self.bench(
            "PA/psh00001",
            hold_file(),
            &hold_record(),
            &[hold_said()],
            5,
        );
        self.delete("PA/fade0001", DeleteReason::Faded);
        self.hide("PA/ptrz0001");
        self.demote("PA/rtpf0001");
        self.learn("PA/tests001", &[again]);
        self.score(TESTS, -500);
    }
}

pub fn approved(node: &str, file: &NodeFile) -> Change {
    Change::Event {
        key: format!("approved:{node}"),
        event: Event::Approved {
            node: id(node),
            hash: approved_hash(file),
        },
    }
}

pub fn new_record() -> Claim {
    Claim::new(NEW, "convention", "Use pnpm here.", &new_said()).benched(false)
}

pub fn wait_file() -> NodeFile {
    preference("Short commit messages", &[wait_said()])
}

pub fn wait_record() -> Claim {
    let claim = "Keep commit messages short.";
    let record = Claim::new(WAIT, "preference", claim, &[wait_said()]);
    record.with("item", json!(ITEM)).benched(false)
}

pub fn hold_file() -> NodeFile {
    memory("Push after the tests pass", Kind::Behavior, &[hold_said()])
}

pub fn hold_record() -> Claim {
    let claim = "The user pushes after the tests pass.";
    Claim::new(HOLD, "behavior", claim, &[hold_said()]).benched(true)
}

/// Every file of a commit, as the fixture git gives them.
fn files_at(lab: &Lab, commit: CommitId) -> Files {
    let tree = lab.tree(commit);
    let asked: String = tree
        .keys()
        .map(|path| format!("{commit}:{path}\n"))
        .collect();
    let mut text = lab.hg_in(&["cat-file", "--batch"], asked.as_bytes());
    text.push_str("\n\n\n\n");
    let (mut files, mut rest) = (Files::default(), text.as_str());
    for path in tree.keys() {
        let (head, more) = rest.split_once('\n').expect("a header");
        let size = head.rsplit(' ').next().expect("a size");
        let (bytes, more) = more.split_at(size.parse().expect("a number"));
        files.0.insert(crate::nodes::path(path), bytes.into());
        rest = &more[1..];
    }
    files
}

/// Puts this memory in a new home as one trusted commit.
fn planted(label: &str, files: &Files) -> Home {
    static ROOT: Template = Template::new();
    let root = || Texts::from([("user/root.md".to_owned(), String::new())]);
    let mut home = Home::bare(label);
    home.lab = Lab::copy(label, &ROOT, root);
    let own = files
        .0
        .iter()
        .map(|(path, bytes)| put_file(path.as_str(), bytes));
    let commit = NewCommit::new(From::Nothing, "fixture", own.collect());
    home.lab.mem.commit = home.lab.import(&[commit])[0];
    home.lab.set_live(home.lab.mem.commit);
    home.lab.record(Some(home.lab.mem.commit), None);
    home
}

/// The waiting item that a message of a chat put on the list.
type Remembered = BTreeMap<(String, u64), String>;

fn remembered(changes: &[Change]) -> Remembered {
    let mut all = Remembered::new();
    for change in changes {
        let Change::Put {
            store: ItemStore::Pending,
            id,
            item,
            ..
        } = change
        else {
            continue;
        };
        for source in item["source"].as_array().into_iter().flatten() {
            if let (Some(chat), Some(seq)) = (source["chat"].as_str(), source["seq"].as_u64()) {
                all.insert((chat.to_owned(), seq), id.to_string());
            }
        }
    }
    all
}

/// Writes a chat with this id, whose `n`th message holds the `n`th words and is a task of its own, one a day from 10 Dec.
fn say_all(pc: &Pc, (chat, project): (&str, &str), words: &[String], remembered: &Remembered) {
    let made = pc.chat(project);
    let known = ChatId::parse(chat).expect("a chat");
    std::fs::rename(chat_dir(pc.root(), &made), chat_dir(pc.root(), &known)).expect("the chat");
    edit(&meta_path(pc.root(), &known), "chatId", Some(json!(chat)));
    let store = pc.reopened();
    let object = |value: Value| value.as_object().expect("an object").clone();
    for (n, text) in words.iter().enumerate() {
        pc.clock.set(&format!("2026-12-{}T05:00:00Z", 10 + n));
        let spans = json!([{ "text": text, "origin": "typed" }]);
        let said = match remembered.get(&(chat.to_owned(), n as u64 + 1)) {
            Some(item) => json!({ "type": "remembered", "itemId": item, "spans": spans }),
            None => json!({
                "type": "userMessage", "messageId": tk(8_100 + n), "author": "user", "spans": spans,
            }),
        };
        let said = object(said);
        let seq = store.append_message(&known, &said).expect("a message");
        assert_eq!(seq, n as u64 + 1);
    }
    for n in 1..=words.len() {
        let at = |clock: &str| format!("2026-12-{}T{clock}Z", 9 + n);
        let task = task_of(chat, n as u64);
        let begun = json!({
            "taskId": task, "startedAt": at("05:00:00"), "requestSeq": n,
            "systemPromptVersion": 4, "model": "a-model",
        });
        let ended = end_record(&task, &at("06:00:00"), "agent0", "", n as u64);
        for record in [begun, ended] {
            let stored = store.append_task(&known, &object(record));
            stored.expect("a task record");
        }
    }
    // Without its end the last task would go on after the start.
    let task = task_of(chat, words.len() as u64);
    let over = json!({ "type": "taskState", "taskId": task, "state": "finished" });
    let stored = store.append_message(&known, &object(over));
    stored.expect("the last task's end");
}

/// What a home holds before its daemon starts.
pub struct Setup {
    pub files: Files,
    pub changes: Vec<Change>,
    /// What the user typed in CH1, CH2 and CH3.
    pub words: [Vec<String>; 3],
}

impl Setup {
    /// BASE with NEW due, and the item WAIT comes from on the waiting list.
    pub fn base() -> Self {
        let files = base();
        let mut said = new_said();
        said.extend([wait_said(), hold_said(), fade_said()]);
        said.extend([
            typed(CH2, 5, "MARK-K1 prefix the branch"),
            typed(CH2, 6, "MARK-T1 use snapshot tests"),
            typed(CH2, 7, "MARK-P1 plain words"),
            typed(CH2, 9, "MARK-T2 snapshots again"),
        ]);
        let told = |chat: &str, count: u64| -> Vec<String> {
            let text = |n: u64| {
                let is_it = |one: &&Said| one.chat.as_str() == chat && one.message == n;
                let known = said.iter().find(is_it);
                known.map_or_else(|| format!("go on {n}"), |one| one.words.clone())
            };
            (1..=count).map(text).collect()
        };
        let mut changes: Vec<Change> = SCORES
            .iter()
            .map(|(node, value)| score(node, *value))
            .collect();
        // PIDX is empty, and a dream takes such an index away unless the user put it there.
        changes.push(Change::Event {
            key: format!("placedByUser:{PIDX}:first"),
            event: Event::PlacedByUser {
                node: id(PIDX),
                day: day("2026-12-10"),
            },
        });
        changes.extend([
            approved(NEW, &files.node(&bench(NEW))),
            bench_line(NEW, BenchState::Probation, "2026-12-21"),
            bench_line(FADE, BenchState::Deletion, "2026-11-20"),
            new_record().put("PA"),
        ]);
        for (node, message) in [(FADE, 4), (KID, 5), (TESTS, 6), (ROOTP, 7)] {
            changes.push(typed(CH2, message, "").line(node));
        }
        changes.extend(new_said().iter().map(|said| said.line(NEW)));
        let item = wait_said();
        changes.extend(waiting(ITEM, &item.words, &item, None));
        Self {
            files,
            changes,
            words: [told(CH1, 9), told(CH2, 9), told(CH3, 3)],
        }
    }

    /// A PC on which svapna isn't running, at this local time in December.
    pub fn off(self, label: &str, now: &str) -> Off {
        let home = planted(label, &self.files);
        let w = home.open();
        let pc = Pc::on(crate::rec::Nights { w, home });
        let remembered = remembered(&self.changes);
        let [one, two, three] = &self.words;
        for (chat, project, words) in [(CH1, PA, one), (CH2, PA, two), (CH3, PB, three)] {
            say_all(&pc, (chat, project), words, &remembered);
        }
        let changes = self.changes;
        let seeded = pc.nights.w.change(By::User, |_| changes);
        seeded.expect("dream state");
        let crate::rec::Nights { w, home } = pc.nights;
        drop(w);
        let off = Off::on(home, now);
        has_pa(&off);
        off
    }

    /// The night before had its run while the PC was off, so it comes first.
    pub async fn on(self, label: &str, now: &str) -> Story {
        let mut s = self.at_once(label, now).await;
        s.dd.fc.advance(Duration::from_mins(11));
        s.dd.settle().await;
        let runs = s.dd.runs();
        let is_over = runs.len() == 1 && !runs[0]["ended"].is_null();
        if !is_over {
            let memory = s.dd.a.call("memory.getStatus", json!({})).await;
            let dreams = s.dd.a.call("dream.status", json!({})).await;
            panic!("{runs:?} {memory} {dreams}");
        }
        s
    }

    /// As [`Setup::on`], right after the start.
    pub async fn at_once(self, label: &str, now: &str) -> Story {
        Story::begins(self.off(label, now)).await
    }
}

/// PA is a project that svapna knows.
pub fn has_pa(off: &Off) {
    let folder = crate::h24::long(&off.folder("pa")).display().to_string();
    let record = json!({
        "v": 1, "projectId": PA, "rootCommits": [], "lastKnownPath": folder,
        "createdAt": "2026-12-09T09:00:00Z",
    });
    let projects = off.home.lab.home.join("projects");
    put(&projects.join(format!("{PA}.json")), record.to_string());
}

/// A daemon on BASE whose nights the test writes.
pub struct Story {
    pub dd: Dd,
    nights: Nights,
    pub how: How,
}

impl Story {
    /// The start on a PC that a test made ready itself.
    pub async fn begins(off: Off) -> Self {
        off.script.nothing();
        let nights = Nights::default();
        let how = How {
            steps: Some(nights.steps(&off)),
            ..How::default()
        };
        let mut dd = off.start(&how).await;
        assert_eq!(memory_started(&mut dd).await["state"], "ok");
        Self { dd, nights, how }
    }
}

/// A cleaning that waits is tried again three times, ten minutes apart, and then once more at this moment.
pub async fn tries(dd: &Dd, when: &str) {
    for _ in 0..3 {
        dd.fc.advance(Duration::from_mins(10));
        dd.settle().await;
    }
    let left = crate::fc::at(when).duration_since(dd.fc.wall());
    dd.fc.advance(left.expect("a later moment"));
    dd.settle().await;
}

/// What memory says once its start steps are over.
async fn memory_started(dd: &mut Dd) -> Value {
    let since = Instant::now();
    loop {
        let status = ok(&mut dd.a, "memory.getStatus", json!({})).await;
        if status["state"] != "starting" {
            return status;
        }
        assert!(since.elapsed() < Duration::from_mins(2), "{status}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

impl Story {
    /// BASE on 25 Dec at 21:45, before NIGHT(3).
    pub async fn new(label: &str) -> Self {
        Setup::base().on(label, "25 21:45").await
    }

    /// FULLNIGHT was NIGHT(3), and it is the next morning; with the run.
    pub async fn full(label: &str) -> (Self, String) {
        let mut s = Self::new(label).await;
        s.plan(25, Deal::full);
        let run = s.night(25).await;
        s.dd.to("26 08:00").await;
        (s, run)
    }

    /// The night of this day decides this, on memory as it is now.
    pub fn plan(&self, date: u32, make: impl FnOnce(&mut Deal)) {
        let mut deal = Deal {
            mem: Mem::of(self.files()),
            day: format!("2026-12-{date}"),
            list: Vec::new(),
            events: Vec::new(),
            noted: BTreeMap::new(),
        };
        make(&mut deal);
        let plan = Plan {
            base: self.dd.lab().live(),
            day: deal.day,
            list: deal.list,
            events: deal.events,
            noted: deal.noted,
            before: notes(self.dd.home()),
        };
        let mut queue = self.nights.queue.lock().expect("nights");
        queue.push_back(Arc::new(plan));
    }

    /// Lets this day's night come and end; its run.
    pub async fn night(&mut self, date: u32) -> String {
        self.dd.to(&format!("{date} 22:15")).await;
        let mut runs = self.dd.runs();
        let evening = format!("2026-12-{date}T16:29");
        runs.retain(|run| run["startedAt"].as_str().expect("a time") > evening.as_str());
        assert_eq!(runs.len(), 1, "one run on {date}: {runs:?}");
        assert!(!runs[0]["ended"].is_null(), "{}", runs[0]);
        self.newest()
    }

    /// The newest run there is.
    pub fn newest(&self) -> String {
        let folder = self.dd.home().join("dreams").join("runs");
        let names = std::fs::read_dir(folder).expect("runs").flatten();
        let names = names.map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.max().expect("a run")
    }

    pub async fn restart(self) -> Self {
        let how = How {
            keyless: true,
            config: None,
            ..self.how
        };
        let dd = self.dd.restart(&how).await;
        Self { dd, how, ..self }
    }

    /// Another PC with a copy of this home, whose time goes its own way from here.
    pub async fn twin(&self) -> Self {
        let mut off = self.dd.image();
        off.fc = Fc::new(&self.dd.fc.label());
        off.pc = FakePc::new(&off.fc);
        off.tf = Tf::new(&off.fc);
        off.script = Script::short(&off.fc);
        Self::begins(off).await
    }

    /// This daemon is gone, and one starts on the home as it was in `image`.
    pub async fn starts_on(self, image: Off) -> Self {
        let Self { dd, nights, how } = self;
        dd.drop_daemon().await;
        image.script.nothing();
        // A key belongs to the home it was stored for.
        let how = How {
            keyless: false,
            config: None,
            steps: Some(nights.steps(&image)),
            ..how
        };
        let mut dd = image.start(&how).await;
        memory_started(&mut dd).await;
        Self { dd, nights, how }
    }

    /// What the model is sent when a new task opens in PA.
    pub async fn opening(&mut self) -> String {
        let task = self.dd.task().await;
        self.dd.end(task).await;
        let asked = self.dd.tf.tt.model_requests();
        asked.last().expect("a request").body.to_string()
    }

    /// The waiting items that the next task in PA is shown, by what the window is told.
    pub async fn waiting(&mut self) -> Vec<String> {
        let list = ok(&mut self.dd.a, "pending.list", json!({ "projectId": PA })).await;
        let items = list["items"].as_array().expect("items").iter();
        let shown = items.filter(|item| item["shown"] == true);
        shown
            .map(|item| item["id"].as_str().expect("an id").to_owned())
            .collect()
    }

    /// Where svapna holds these words now: files by their place in the home, and memories.
    pub fn found(&self, words: &str) -> Vec<String> {
        let home = self.dd.home();
        let has = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains(words);
        let place = |path: &Path| {
            let path = path.strip_prefix(home).expect("in the home").display();
            path.to_string().replace('\\', "/")
        };
        let files = crate::support::all_files(home).into_iter();
        let files = files.filter(|(_, bytes)| has(bytes));
        let mut all: Vec<String> = files.map(|(path, _)| place(&path)).collect();
        let memories = self.files().0.into_iter();
        let memories = memories.filter(|(_, bytes)| has(bytes));
        all.extend(
            memories.map(|(path, _)| format!("live {}", crate::build::short(path.as_str()))),
        );
        all.sort();
        all
    }

    pub fn files(&self) -> Files {
        files_at(self.dd.lab(), self.dd.lab().live())
    }

    pub fn live(&self) -> String {
        self.dd.lab().live().to_string()
    }

    /// The text of a file of memory, such as `PA/nodes/pnpm0001`.
    pub fn text(&self, at: &str) -> Option<String> {
        let bytes = self.files().0.remove(&full(at))?;
        Some(String::from_utf8(bytes).expect("utf-8"))
    }

    /// The `reason` line of a tombstone of PA.
    #[track_caller]
    pub fn reason(&self, node: &str) -> String {
        let text = self.text(&stone(node));
        let text = text.unwrap_or_else(|| panic!("no tombstone of {node}"));
        let line = text.lines().find(|line| line.starts_with("reason"));
        line.unwrap_or_else(|| panic!("{text}")).to_owned()
    }

    /// The message of memory's newest commit.
    pub fn message(&self) -> String {
        let args = ["log", "-1", "--format=%B", "refs/heads/live"];
        self.dd.lab().hg(&args).trim_end().to_owned()
    }

    pub fn commits(&self) -> usize {
        let args = ["rev-list", "--count", "refs/heads/live"];
        let count = self.dd.lab().hg(&args);
        count.trim().parse().expect("a number")
    }

    /// The ledger's lines of one kind.
    pub fn events(&self, kind: &str) -> Vec<Value> {
        let mut all = ledger(self.dd.home());
        all.retain(|line| line["event"]["kind"] == kind);
        all
    }

    /// The items of PA in `candidates` or `pending`, by id.
    pub fn items(&self, store: &str) -> BTreeMap<String, Value> {
        let file = self.dd.home().join("dreams").join(store);
        let text = std::fs::read_to_string(file.join(format!("{PA}.json")));
        let file: Value = text.map_or(Value::Null, |text| {
            serde_json::from_str(&text).expect("json")
        });
        let items = file["items"].as_object().cloned().unwrap_or_default();
        items.into_iter().collect()
    }

    pub async fn preview(&mut self) -> Value {
        ok(&mut self.dd.a, "dream.undoPreview", json!({})).await
    }

    /// The undo of what the preview shows, which it gives.
    pub async fn undo(&mut self) -> Value {
        let shown = self.preview().await;
        let params = json!({ "run": shown["run"], "base": shown["base"] });
        let done = ok(&mut self.dd.a, "dream.undo", params).await;
        assert_eq!(done, json!({ "commit": self.live() }));
        shown
    }

    /// Dream state and the trusted commit, byte for byte.
    pub fn snap(&self) -> BTreeMap<String, Vec<u8>> {
        let files = crate::support::all_files(&self.dd.home().join("dreams")).into_iter();
        let mut all: BTreeMap<String, Vec<u8>> = files
            .map(|(path, bytes)| (path.display().to_string(), bytes))
            .collect();
        all.insert("live".to_owned(), self.live().into_bytes());
        all
    }
}

pub fn ledger(home: &Path) -> Vec<Value> {
    let file = home.join("dreams").join("ledger.jsonl");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines()
        .map(|line| serde_json::from_str(line).expect("a line"))
        .collect()
}

/// The older notes, the newest first.
fn notes(home: &Path) -> Vec<Before> {
    let folder = home.join("dreams").join("runs");
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let of = |folder: &Path| -> Option<(String, Before)> {
        let read = |name: &str| -> Option<Map<String, Value>> {
            let text = std::fs::read_to_string(folder.join(name)).ok()?;
            serde_json::from_str(&text).ok()
        };
        let mut fields = read("note.json")?;
        fields.remove("v");
        fields.remove("run");
        let at = read("meta.json")?["startedAt"].as_str()?.to_owned();
        let note = Note::read(fields).expect("a note");
        let day = day(&at[..10]);
        Some((at, Before { day, note }))
    };
    let mut all: Vec<_> = entries
        .flatten()
        .filter_map(|entry| of(&entry.path()))
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.into_iter().map(|(_, before)| before).collect()
}

/// The ids of a list of an answer.
#[track_caller]
pub fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().expect("a list").iter();
    list.map(|one| one["id"].as_str().expect("an id")).collect()
}
