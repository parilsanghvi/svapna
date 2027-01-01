//! Some days of the made-up user's work and the nights after them, on a daemon of their own (V2.5 D11 CH, RU2).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value, json};
use svapna_agent::gate::GateSeams;
use svapna_daemon_lib::provider::{GeminiOptions, KeyStore, RandomJitter};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{DreamSeams, MemorySeams, ModelSeams};
use svapna_dream::grouping::{Candidate, Place, Standing};
use svapna_dream::reading::{Observation, UNGROUPED};
use svapna_dream::{BenchState, Noticed, State as Dreamt};
use svapna_memory::{
    Action, Actor, Author, Change, CommitId, Evidence, Format, Hash, Kind as Sort, Link, LiveRef,
    MemoryPath, MemoryRepo, NodeFile, NodeId, PathKind, RedactionValues, Rel, Scope, Timestamp,
    WriteInputs,
};
use svapna_protocol::ChatKind;
use svapna_provider::clock::{BoxFuture, TokioClock};
use svapna_store::{ChatId, ProjectId, RunId, Store};

use crate::build::{self, Step};
use crate::lab::{AtHome, Lab, Wall, millis, moment, project_id, since_midnight};
use crate::matching::{Learned, Lost, State, Stopped};
use crate::pipe::Window;
use crate::set::{ACTS, Act, Before, Chat, Deed, EVERYWHERE, Set, Words, chat_of};
use crate::wire::Wire;

/// When the user goes to bed, and svapna dreams.
const EVENING: Duration = Duration::from_hours(22);
/// How long a read of memory may take.
const READ: Duration = Duration::from_secs(60);
/// How long a night may stand still without an answer of a model.
const STILL: Duration = Duration::from_secs(90);

/// What a look works on.
pub struct Look<'a> {
    /// The set.
    pub set: &'a Set,
    /// The chats that are there to be read; the others are there as deleted ones, so that each project has all its days.
    pub reads: BTreeSet<&'a str>,
    /// The name of its folder.
    pub name: String,
    /// Dream's model and the skeptic's.
    pub models: (&'a str, &'a str),
}

/// What it needs from outside.
#[derive(Clone)]
pub struct Outside {
    /// The key for them.
    pub keys: Arc<dyn KeyStore>,
    /// The way to the models.
    pub wire: Wire,
}

/// Picks the learned thing that an act of the user is about.
pub trait Pick: Send + Sync {
    /// Its place in the list; none when nothing was learned that fits the entry.
    fn pick<'a>(
        &'a self,
        entry: &'a str,
        learned: &'a [Learned],
    ) -> BoxFuture<'a, Result<Option<usize>, String>>;
}

/// One read of a chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// The chat.
    pub chat: String,
    /// The entries that what was kept of it could be about.
    pub seen: Vec<String>,
    /// How many things were kept that are about none.
    pub others: usize,
}

/// How a night ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evening {
    /// Which, from 1.
    pub night: u8,
    /// The chats that were read in it.
    pub read: Vec<Read>,
    /// Everything learned as it stands then.
    pub learned: Vec<Learned>,
    /// What code turned away in it.
    pub stopped: Vec<Stopped>,
    /// Points lost in it, but by age.
    pub lost: Vec<Lost>,
    /// The memories with a strike.
    pub strikes: BTreeSet<String>,
    /// The memories it blamed without being believed, with the rule.
    pub blames: BTreeMap<String, String>,
    /// The days each project was worked on, by its name.
    pub days: BTreeMap<String, usize>,
}

/// What came of a look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Played {
    /// Its nights.
    pub nights: Vec<Evening>,
    /// The acts that had nothing to be about.
    pub skipped: Vec<String>,
    /// The chats that weren't read to their end.
    pub unread: Vec<String>,
    /// Each memory's points after the last night, in thousandths.
    pub points: BTreeMap<String, u32>,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn soon() -> Instant {
    Instant::now() + READ
}

/// Everything known by its name in the set.
#[derive(Default)]
struct Names {
    /// Each message by its chat and `seq`.
    messages: BTreeMap<(ChatId, u64), String>,
    /// The same by what a memory's evidence keeps of it.
    hashes: BTreeMap<Hash, String>,
    /// The boxes' lines by their items.
    items: BTreeMap<NodeId, String>,
    projects: BTreeMap<ProjectId, String>,
    chats: BTreeMap<ChatId, String>,
}

impl Names {
    fn message(&mut self, (own, chat): (&Chat, &ChatId), seq: u64, name: &str, spans: usize) {
        let name = format!("{}.{name}", own.id);
        for span in 0..spans.max(1) {
            let hash = Evidence::hash_of_words(chat, seq, span);
            self.hashes.insert(hash, name.clone());
        }
        self.messages.insert((chat.clone(), seq), name);
    }

    fn scope(&self, scope: &Scope) -> String {
        match scope {
            Scope::User => EVERYWHERE.to_owned(),
            Scope::Project(id) => self.project(id),
        }
    }

    fn project(&self, id: &ProjectId) -> String {
        let known = self.projects.get(id).cloned();
        known.unwrap_or_else(|| id.as_str().to_owned())
    }

    fn place(&self, place: &Place) -> String {
        match place {
            Place::Chat { chat, message, .. } => self.said(chat, *message),
            Place::Line { item } => self.items.get(item).cloned().unwrap_or_default(),
        }
    }

    fn said(&self, chat: &ChatId, seq: u64) -> String {
        let known = self.messages.get(&(chat.clone(), seq)).cloned();
        known.unwrap_or_else(|| {
            let chat = self.chats.get(chat).map_or("?", String::as_str);
            format!("{chat}#{seq}")
        })
    }
}

/// A look while it goes on.
struct Playing<'a> {
    look: &'a Look<'a>,
    outside: &'a Outside,
    lab: Lab,
    wall: Arc<Wall>,
    told: Arc<Mutex<Vec<Noticed>>>,
    names: Names,
    /// What the user rejected, as it was then.
    rejected: Vec<Learned>,
    /// How many lines of the ledger were there before tonight.
    lines: usize,
    played: Played,
}

/// Plays the set's days and nights.
/// # Errors
/// Something went wrong that says nothing about what was learned.
pub async fn play(
    look: &Look<'_>,
    outside: &Outside,
    root: &Path,
    pick: &dyn Pick,
) -> Result<Played, String> {
    let mut playing = Playing {
        lab: Lab::new(root, &look.name, look.set, look.models)?,
        look,
        outside,
        wall: Wall::new(),
        told: Arc::default(),
        names: Names::default(),
        rejected: Vec::new(),
        lines: 0,
        played: Played::default(),
    };
    outside.wire.begin(&look.name);
    for project in &look.set.projects {
        let id = project_id(&project.id)?;
        playing.names.projects.insert(id, project.id.clone());
    }
    for day in 1..=look.set.days {
        playing.day(day, pick).await?;
    }
    Ok(playing.played)
}

/// One thing of a day, at its time.
enum Doing<'a> {
    Act(&'a Act),
    Task(&'a Chat, usize),
}

impl Playing<'_> {
    async fn day(&mut self, day: u8, pick: &dyn Pick) -> Result<(), String> {
        self.wall.set(moment(day, Duration::ZERO));
        let daemon = self.start()?;
        let mut window = Window::open(&self.lab.home).await?;
        ready(&mut window).await?;
        let repo = daemon.memory_repo().ok_or("memory is closed")?;
        if day == 1 {
            self.remember_before(&repo)?;
            daemon.memory_wrote();
        }
        for (at, doing) in of(self.look, day)? {
            self.wall.set(at);
            match doing {
                Doing::Act(act) => self.act(act, &repo, &mut window, pick).await?,
                Doing::Task(chat, n) => {
                    self.task((chat, n), &daemon.store(), &repo, &mut window)
                        .await?;
                }
            }
        }
        self.wall.set(moment(day, EVENING));
        self.outside.wire.night(day);
        let dreams = daemon.dreams().ok_or("dreams are closed")?;
        let before = dreams.ended().map_err(text)?.len();
        let started = window.call("dream.now", json!({})).await?;
        if started["started"] != true {
            return Err(format!("the dream of day {day} didn't start: {started}"));
        }
        let mut still = Instant::now();
        while dreams.ended().map_err(text)?.len() == before {
            if self.outside.wire.halted().is_some() {
                return Err("nothing more is sent".to_owned());
            }
            let status = window.call("dream.status", json!({})).await?;
            if status["state"] == "running" {
                still = Instant::now();
            }
            if still.elapsed() > STILL {
                return Err(format!("the dream of day {day} stands still: {status}"));
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        let state = dreams.read().map_err(text)?;
        self.evening(day, &state, &repo)?;
        if day == self.look.set.days {
            self.last(&state, &daemon.store());
        }
        drop((state, dreams, repo, window));
        let _ = daemon.stop().await.map_err(text)?;
        Ok(())
    }

    fn start(&self) -> Result<TestDaemon, String> {
        let told = Arc::clone(&self.told);
        let listener = move |one: Noticed| {
            told.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(one);
        };
        let (dream, skeptic) = self.look.models;
        let name = self.look.name.clone();
        let drawn = Arc::new(Mutex::new(0_u32));
        let next = move |what: &str, at: SystemTime| {
            let mut drawn = drawn.lock().unwrap_or_else(PoisonError::into_inner);
            *drawn += 1;
            let ms = millis(at);
            build::id_of(
                ms + u64::from(*drawn),
                &format!("{name} {what} {ms} {drawn}"),
            )
        };
        let (runs, items) = (Arc::new(next), Arc::clone(&self.wall));
        let draw = Arc::clone(&runs);
        let dreams = svapna_dream::Seams {
            run_id: Some(Arc::new(move |at| {
                let id = runs("run", at);
                RunId::parse(&id).map_err(|_| std::io::Error::other("no run id"))
            })),
            item_id: Some(Arc::new(move || {
                item_id(&draw("item", svapna_store::Clock::now(&*items)))
            })),
            told: Some(Arc::new(listener)),
            ..svapna_dream::Seams::default()
        };
        let clock = TokioClock::new();
        TestDaemon::start_with_dreams(
            &self.lab.home,
            TestParts {
                keys: Arc::clone(&self.outside.keys),
                transport: Arc::new(self.outside.wire.clone()),
                clock: Arc::new(clock),
                jitter: Arc::new(RandomJitter),
                options: GeminiOptions {
                    input_tpm: [dream, skeptic]
                        .map(|model| (model.to_owned(), 90_000_000))
                        .into(),
                },
                resume_gate: None,
                tool_hook: None,
            },
            TestOptions {
                // The run is what decides whether Claude may dream.
                models: Some(ModelSeams {
                    dreams_on_claude: Some(true),
                    ..ModelSeams::default()
                }),
                ..TestOptions::default()
            },
            GateSeams::default(),
            MemorySeams {
                git: Some(Some(self.lab.git.clone())),
                on_step: None,
                repo: svapna_memory::Seams::default(),
                dreams,
            },
            DreamSeams {
                switched_on: Some(true),
                wall: Some(Arc::clone(&self.wall) as Arc<dyn svapna_store::Clock>),
                pc: Some(Arc::new(AtHome)),
                ..DreamSeams::default()
            },
        )
        .map_err(text)
    }

    /// The memories from before the first day.
    fn remember_before(&self, repo: &MemoryRepo) -> Result<(), String> {
        let at = svapna_store::Clock::now(&*self.wall);
        let mut roots: BTreeMap<Scope, Vec<Link>> = BTreeMap::new();
        let mut changes = Vec::new();
        for before in &self.look.set.before {
            let scope = scope_of(&before.project)?;
            let id = NodeId::parse(&before.id).ok_or_else(|| format!("{} is no id", before.id))?;
            let node = node_of(before, &scope, &id, at);
            let path = MemoryPath::node(scope.clone(), id.clone());
            let bytes = node.to_bytes(&path).map_err(text)?;
            changes.push(Change::Put { path, bytes });
            let link = Link {
                to: id,
                rel: Rel::Open,
            };
            roots.entry(scope).or_default().push(link);
        }
        let live = live_of(repo)?;
        let reader = repo.reader();
        for (scope, links) in roots {
            let path = MemoryPath::root(scope.clone());
            let own = reader.read_node(live, scope.clone(), NodeId::root(), soon());
            let root = own.unwrap_or_else(|_| NodeFile::root(scope.kind(), Timestamp::at(at)));
            let bytes = NodeFile { links, ..root }.to_bytes(&path).map_err(text)?;
            changes.push(Change::Put { path, bytes });
        }
        if changes.is_empty() {
            return Ok(());
        }
        let inputs = WriteInputs {
            values: RedactionValues::new(Vec::new()),
            refs: None,
        };
        repo.write(&changes, live, &inputs, Actor::User, Action::Create)
            .map_err(text)?;
        Ok(())
    }

    async fn act(
        &mut self,
        act: &Act,
        repo: &MemoryRepo,
        window: &mut Window,
        pick: &dyn Pick,
    ) -> Result<(), String> {
        if act.act == Deed::Preferences {
            return self.fill_in(act, window).await;
        }
        let known = self.played.nights.last();
        let known = known.map_or(&[][..], |night| &night.learned);
        let (method, word) = match act.act {
            Deed::Accept => ("dream.accept", "accept"),
            _ => ("dream.reject", "reject"),
        };
        let picked = pick.pick(&act.entry, known).await?;
        let Some(one) = picked.map(|at| known[at].clone()) else {
            self.played.skipped.push(format!(
                "skipped act: {word} {} on day {}, there was nothing to {word}",
                act.entry, act.day
            ));
            return Ok(());
        };
        let base = live_of(repo)?.to_string();
        window
            .call(method, json!({ "id": one.id, "base": base }))
            .await?;
        if act.act == Deed::Reject {
            self.rejected.push(Learned {
                state: State::Rejected,
                ..one
            });
        }
        Ok(())
    }

    async fn fill_in(&mut self, act: &Act, window: &mut Window) -> Result<(), String> {
        let project = act.project.as_deref().ok_or("a box of no project")?;
        let id = project_id(project)?;
        let span = |words: &Words| json!({ "text": words.text(), "origin": words.origin() });
        let spans: Vec<Value> = act.text.iter().map(span).collect();
        let own = json!({ "projectId": id.as_str() });
        window
            .call(
                "project.setPreferences",
                json!({ "projectId": id.as_str(), "spans": spans }),
            )
            .await?;
        let list = window.call("pending.list", own).await?;
        for item in list["items"].as_array().into_iter().flatten() {
            let Some(item) = item["id"].as_str() else {
                continue;
            };
            let name = format!("{ACTS}.{project}");
            let hash = Evidence::hash_of_item(&id, item);
            if self.names.hashes.contains_key(&hash) {
                continue;
            }
            self.names.hashes.insert(hash, name.clone());
            if let Some(item) = NodeId::parse(item) {
                self.names.items.entry(item).or_insert(name);
            }
        }
        Ok(())
    }

    async fn task(
        &mut self,
        (chat, n): (&Chat, usize),
        store: &Store,
        repo: &MemoryRepo,
        window: &mut Window,
    ) -> Result<(), String> {
        let is_read = self.look.reads.contains(chat.id.as_str());
        let started = svapna_store::Clock::now(&*self.wall);
        // A chat that nobody reads is one of its own for each task, deleted once that is over.
        let first = if is_read {
            &chat.tasks[0]
        } else {
            &chat.tasks[n]
        };
        let made = moment(first.day, since_midnight(&first.at)?);
        let name = if is_read {
            format!("chat {}", chat.id)
        } else {
            format!("chat {} {n}", chat.id)
        };
        let id = ChatId::parse(&build::id_of(millis(made), &name)).map_err(|e| format!("{e:?}"))?;
        let project = project_id(&chat.project)?;
        if n == 0 || !is_read {
            let own = self.look.set.projects.iter();
            let own = own.into_iter().find(|own| own.id == chat.project);
            let folder = self.lab.folder(own.ok_or("a chat of no project")?);
            store
                .create_chat_as(&id, &project, &folder.to_string_lossy(), ChatKind::Chat)
                .map_err(text)?;
            self.names.chats.insert(id.clone(), chat.id.clone());
        }
        let live = live_of(repo)?.to_string();
        let is_users = |memory: &str| {
            let mut before = self.look.set.before.iter();
            before.any(|own| own.id == memory && own.project == EVERYWHERE)
        };
        let (_, steps) = build::steps((chat, n), millis(started), &live, &is_users)?;
        let mut asked = 0;
        for step in steps {
            match step {
                Step::Message(name, body) => {
                    let spans = body
                        .get("spans")
                        .and_then(Value::as_array)
                        .map_or(1, Vec::len);
                    let is_users = body.get("type") == Some(&json!("userMessage"));
                    let seq = store.append_message(&id, &body).map_err(text)?;
                    if asked == 0 && is_users {
                        asked = seq;
                    }
                    if let Some(name) = name {
                        self.names.message((chat, &id), seq, &name, spans);
                    }
                }
                Step::Open(mut body) => {
                    body.insert("requestSeq".to_owned(), json!(asked));
                    self.stamp(&mut body);
                    store.append_task(&id, &body).map_err(text)?;
                }
                Step::Log(mut body) => {
                    self.stamp(&mut body);
                    store.append_log(&id, &body).map_err(text)?;
                }
                Step::Close(body, mut mirror) => {
                    let seq = store.append_message(&id, &body).map_err(text)?;
                    mirror.insert("seq".to_owned(), json!(seq));
                    mirror.insert("lastSeq".to_owned(), json!(seq));
                    self.stamp(&mut mirror);
                    store.append_task(&id, &mirror).map_err(text)?;
                }
                // Nobody reads it in a chat that is gone by the evening.
                Step::Remember(..) if !is_read => {}
                Step::Remember(name, words) => {
                    let spans = json!([{ "text": words, "origin": "typed" }]);
                    let params = json!({ "chatId": id.as_str(), "spans": spans });
                    window.call("pending.add", params).await?;
                    let seq = store.last_seq(&id).map_err(text)?;
                    if let Some(name) = name {
                        self.names.message((chat, &id), seq, &name, 1);
                    }
                }
            }
            self.wall.forward(build::tick());
        }
        if !is_read {
            store.delete_chat(&id).map_err(text)?;
        }
        Ok(())
    }

    /// Fills in the times a record left open.
    fn stamp(&self, body: &mut Map<String, Value>) {
        fn fill(value: &mut Value, now: &str) {
            match value {
                Value::Object(map) => fill_map(map, now),
                Value::Array(all) => all.iter_mut().for_each(|one| fill(one, now)),
                _ => {}
            }
        }
        fn fill_map(map: &mut Map<String, Value>, now: &str) {
            for (key, value) in map {
                if matches!(key.as_str(), "at" | "startedAt") && *value == json!("") {
                    *value = json!(now);
                }
                fill(value, now);
            }
        }
        fill_map(body, &self.wall.text());
    }

    /// What the night left behind.
    fn evening(&mut self, day: u8, state: &Dreamt, repo: &MemoryRepo) -> Result<(), String> {
        let mut evening = Evening {
            night: day,
            learned: self.remembered(state, repo)?,
            ..Evening::default()
        };
        self.candidates(state, &mut evening.learned);
        evening.learned.extend(self.rejected.iter().cloned());
        self.take_told(&mut evening);
        self.take_points(&mut evening)?;
        let days = state.ledger.days.iter();
        let days = days.map(|(id, days)| (self.names.project(id), days.0.len()));
        evening.days = days.collect();
        let struck = state.ledger.nodes.iter();
        let struck = struck.filter(|(_, known)| !known.strikes.is_empty());
        evening.strikes = struck.map(|(id, _)| id.to_string()).collect();
        self.played.nights.push(evening);
        Ok(())
    }

    /// The memories that are live or on the bench, but for those from before.
    fn remembered(&self, state: &Dreamt, repo: &MemoryRepo) -> Result<Vec<Learned>, String> {
        let (live, reader) = (live_of(repo)?, repo.reader());
        let tree = reader.read_tree(live, soon()).map_err(text)?;
        let mut all = Vec::new();
        for path in tree.whole().map_err(text)?.files.keys() {
            let is_benched = path.kind() == PathKind::Bench;
            if !is_benched && path.kind() != PathKind::Node {
                continue;
            }
            let bytes = reader.read_blob(live, path, soon()).map_err(text)?;
            let node = NodeFile::parse(path, &bytes).map_err(text)?;
            let is_before = self
                .look
                .set
                .before
                .iter()
                .any(|own| own.id == node.id.to_string());
            if node.kind == Sort::Index || is_before {
                continue;
            }
            let known = state.ledger.nodes.get(&node.id);
            let is_waiting = known
                .and_then(|known| known.bench.as_ref())
                .is_some_and(|bench| bench.state == BenchState::Probation);
            let is_held = state
                .candidates
                .values()
                .filter_map(|items| items.get(&node.id))
                .filter_map(|item| Candidate::read(&node.id, item))
                .any(|one| one.text.is_some_and(|text| text.held));
            let is_accepted = known.is_some_and(|known| known.accepted);
            let hashes = node.evidence.iter().map(|one| &one.hash);
            let mut messages: BTreeSet<String> = hashes
                .filter_map(|hash| self.names.hashes.get(hash).cloned())
                .collect();
            let sources = known.map_or(&[][..], |known| &known.sources);
            messages.extend(
                sources
                    .iter()
                    .map(|one| self.names.said(&one.chat, one.message)),
            );
            all.push(Learned {
                state: match (is_benched, is_waiting && is_held && !is_accepted) {
                    (false, _) => State::Live,
                    (true, true) => State::Held,
                    (true, false) => State::Benched,
                },
                text: said_by(&node),
                id: node.id.to_string(),
                kind: sort_name(node.kind),
                scope: self.names.scope(path.scope()),
                messages,
                stopped: None,
            });
        }
        Ok(all)
    }

    /// What is still being checked, or was refused; what stands behind a memory isn't said twice.
    fn candidates(&self, state: &Dreamt, learned: &mut Vec<Learned>) {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let rules: BTreeMap<String, &'static str> = told
            .iter()
            .filter_map(|one| match one {
                Noticed::NotLet { candidate, rule } => Some((candidate.to_string(), *rule)),
                _ => None,
            })
            .collect();
        for one in &mut *learned {
            one.stopped = rules.get(&one.id).map(|rule| (*rule).to_owned());
        }
        for (id, item) in state.candidates.values().flatten() {
            if item.get("state") == Some(&json!(UNGROUPED)) {
                continue;
            }
            let Some(one) = Candidate::read(id, item) else {
                continue;
            };
            let state = match one.state {
                Standing::Open => State::Open,
                Standing::Refused => State::Refused,
                Standing::Benched | Standing::RejectedByUser => continue,
            };
            let rule = rules.get(&id.to_string()).map(|rule| (*rule).to_owned());
            let waits = match (&one.debated, one.state) {
                (None, _) => Some("D5.SO4"),
                (Some(debated), Standing::Open) if debated.verdict == "accept" => Some("D5.AF5"),
                _ => None,
            };
            let said = one.claim.clone().or_else(|| {
                let path = one.path.as_ref()?;
                Some(format!("{path}: {}", one.applies_when))
            });
            learned.push(Learned {
                state,
                text: said.unwrap_or_default(),
                id: id.to_string(),
                kind: crate::matching::kind_name(one.kind),
                scope: self.names.project(&one.project),
                messages: one
                    .proofs
                    .iter()
                    .map(|own| self.names.place(&own.place))
                    .collect(),
                stopped: rule.or_else(|| waits.map(str::to_owned)),
            });
        }
    }

    fn take_told(&self, evening: &mut Evening) {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let set = self.look.set;
        for one in told.iter() {
            match one {
                Noticed::NotKept { chat, text, rule } => {
                    let name = self.names.chats.get(chat);
                    let own = set.chats.iter().find(|own| Some(&own.id) == name);
                    evening.stopped.push(Stopped {
                        project: own.map_or_default(|own| own.project.clone()),
                        text: text.clone(),
                        rule: (*rule).to_owned(),
                    });
                }
                Noticed::NotBlamed { memory, rule, .. } => {
                    let known = evening.blames.entry(memory.clone());
                    known.or_insert_with(|| (*rule).to_owned());
                }
                Noticed::Kept { chat, observation } => {
                    let name = self.names.chats.get(chat).cloned().unwrap_or_default();
                    self.note_read(&mut evening.read, name, observation.as_deref());
                }
                Noticed::NotLet { .. } => {}
            }
        }
        // What a debate wasn't let to do still explains its candidate on later nights.
        told.retain(|one| matches!(one, Noticed::NotLet { .. }));
    }

    /// Counts what was kept of a chat, by the entries it could be about; none for a read that kept nothing.
    fn note_read(&self, reads: &mut Vec<Read>, chat: String, kept: Option<&Observation>) {
        let known = reads.iter().position(|read| read.chat == chat);
        let at = known.unwrap_or_else(|| {
            reads.push(Read {
                chat,
                ..Read::default()
            });
            reads.len() - 1
        });
        let Some(kept) = kept else {
            return;
        };
        let cited = kept.citations.iter();
        let cited: BTreeSet<String> = cited
            .map(|one| self.names.said(&one.chat, one.message))
            .collect();
        let mut must = self.look.set.must();
        let entry = must.find(|entry| {
            entry.kinds.contains(&kept.kind) && entry.messages.iter().any(|m| cited.contains(m))
        });
        match entry {
            Some(entry) if reads[at].seen.contains(&entry.id) => {}
            Some(entry) => reads[at].seen.push(entry.id.clone()),
            None => reads[at].others += 1,
        }
    }

    /// The points that were taken tonight, by the ledger's own lines.
    fn take_points(&mut self, evening: &mut Evening) -> Result<(), String> {
        let ledger = self.lab.home.join("dreams").join("ledger.jsonl");
        let ledger = std::fs::read_to_string(ledger).map_err(text)?;
        for line in ledger.lines().skip(self.lines) {
            let line: Value = serde_json::from_str(line).map_err(text)?;
            let event = &line["event"];
            let delta = event["delta"].as_f64().filter(|delta| *delta < 0.0);
            if event["kind"] == "score"
                && let (Some(delta), Some(node)) = (delta, event["node"].as_str())
            {
                evening.lost.push(Lost {
                    memory: node.to_owned(),
                    points: delta / 1000.0,
                });
            }
        }
        self.lines = ledger.lines().count();
        Ok(())
    }

    /// What is only looked at after the last night.
    fn last(&mut self, state: &Dreamt, store: &Store) {
        for (id, name) in &self.names.chats {
            if !self.look.reads.contains(name.as_str()) {
                continue;
            }
            let read = state.ledger.watermarks.get(id).copied().unwrap_or_default();
            let mut last = 0;
            for (chat, seq) in self.names.messages.keys() {
                if chat == id {
                    last = last.max(*seq);
                }
            }
            let is_cut =
                state.ledger.skipped.contains_key(id) || state.ledger.failed.contains_key(id);
            let is_whole = read >= last && store.last_seq(id).is_ok();
            if is_cut || !is_whole {
                self.played.unread.push(name.clone());
            }
        }
        let known = state.ledger.nodes.iter();
        let points = known.filter_map(|(id, known)| Some((id.to_string(), known.score?)));
        self.played.points = points.collect();
    }
}

/// What happens on a day, in its order.
fn of<'a>(look: &Look<'a>, day: u8) -> Result<Vec<(SystemTime, Doing<'a>)>, String> {
    let mut all = Vec::new();
    for chat in &look.set.chats {
        for (n, task) in chat.tasks.iter().enumerate() {
            if task.day == day {
                let at = moment(day, since_midnight(&task.at)?);
                all.push((at, Doing::Task(chat, n)));
            }
        }
    }
    for act in look.set.acts.iter().filter(|act| act.day == day) {
        if is_about(look, &act.entry) {
            let at = moment(day, since_midnight(&act.at)?);
            all.push((at, Doing::Act(act)));
        }
    }
    all.sort_by_key(|(at, _)| *at);
    Ok(all)
}

/// Whether the look has a chat of the entry; the look at the whole set has them all.
fn is_about(look: &Look<'_>, entry: &str) -> bool {
    let is_whole = look.reads.len() == look.set.read_chats().count();
    let mut all = look.set.must().chain(look.set.may());
    is_whole
        || all.find(|own| own.id == entry).is_some_and(|entry| {
            let mut chats = entry.messages.iter().filter_map(|one| chat_of(one));
            chats.any(|chat| look.reads.contains(chat))
        })
}

/// Waits until memory can be used.
async fn ready(window: &mut Window) -> Result<(), String> {
    let since = Instant::now();
    loop {
        let status = window.call("memory.getStatus", json!({})).await?;
        if status["state"] == "ok" {
            return Ok(());
        }
        if since.elapsed() > READ {
            return Err(format!("memory isn't ready: {status}"));
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn live_of(repo: &MemoryRepo) -> Result<CommitId, String> {
    match repo.reader().read_live(soon()).map_err(text)? {
        LiveRef::At(commit) => Ok(commit),
        other => Err(format!("memory has no commit: {other}")),
    }
}

fn scope_of(project: &str) -> Result<Scope, String> {
    if project == EVERYWHERE {
        return Ok(Scope::User);
    }
    project_id(project).map(Scope::Project)
}

/// What a memory says; a place says when to look there only in its hint.
fn said_by(node: &NodeFile) -> String {
    let body = node.body.trim();
    if node.kind == Sort::ProjectPointer {
        format!("{} {body}", node.open_when)
    } else {
        body.to_owned()
    }
}

/// A waiting item's id out of a longer one.
fn item_id(from: &str) -> NodeId {
    const LETTERS: &[u8] = b"23456789abcdefghjkmnpqrstvwxyz";
    let bytes = from.bytes().rev().filter(u8::is_ascii_hexdigit).take(16);
    let digits: Vec<u8> = bytes.collect();
    let letters = digits.chunks(2).map(|pair| {
        let sum = pair
            .iter()
            .fold(0_usize, |sum, byte| sum * 31 + usize::from(*byte));
        char::from(LETTERS[sum % LETTERS.len()])
    });
    NodeId::parse(&letters.collect::<String>()).unwrap_or_else(NodeId::root)
}

const fn sort_name(sort: Sort) -> &'static str {
    match sort {
        Sort::Index => "index",
        Sort::UserPreference => "preference",
        Sort::ProjectConvention => "convention",
        Sort::ProjectPointer => "pointer",
        Sort::Behavior => "behavior",
        Sort::AiFailure => "aiFailure",
    }
}

fn node_of(before: &Before, scope: &Scope, id: &NodeId, at: SystemTime) -> NodeFile {
    use svapna_dream::reading::Kind;
    let kind = match before.kind {
        Kind::Preference => Sort::UserPreference,
        Kind::Convention => Sort::ProjectConvention,
        Kind::Pointer => Sort::ProjectPointer,
        Kind::Behavior => Sort::Behavior,
        Kind::AiFailure => Sort::AiFailure,
    };
    NodeFile {
        format: Format::One,
        id: id.clone(),
        title: before.title.clone(),
        kind,
        scope: scope.kind(),
        summary: before.summary.clone(),
        open_when: before.applies_when.clone(),
        links: Vec::new(),
        code_refs: Vec::new(),
        pinned: false,
        protected: true,
        immune: false,
        stated: false,
        holds: None,
        author: Author::User,
        created: Timestamp::at(at),
        updated: Timestamp::at(at),
        evidence: Vec::new(),
        body: format!("{}\n", before.text.trim_end()),
    }
}
