//! A svapna home with one night's memory and dream state in it, the program around `commit_night`, and what must be so once it has ended.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use svapna_dream::{
    Built, By, Change, DreamError, Event, Lent, NightEnd, Run, State, Status, Trace, Trigger,
    WaitsFor,
};
use svapna_memory::{
    Change as Edit, CodeRef, CommitId, RedactionValues, RefResult, RefResults, RefState, Scope,
    StateName, Unchecked,
};
use svapna_store::{ProjectId, RunId};

use crate::build::{Files, short};
use crate::h::{From, Lab, NewCommit, Template, Texts, put_file};
use crate::home::{Home, World};
use crate::lab::{Mem, Night, Out, day};
use crate::must;
use crate::own::{object_id, problem};
use crate::raw::Look;
use crate::user::{Hand, night_of_the_rows};

type Act = Box<dyn Fn() + Send + Sync>;

/// The program around a dream: what it finds out, and everything it was asked and told.
#[derive(Default)]
pub struct Program {
    pub refs: RefResults,
    /// One for each attempt; the last one stays.
    pub values: Mutex<Vec<Option<RedactionValues>>>,
    pub at_look_up: Mutex<Option<Act>>,
    pub asked: Mutex<Vec<Vec<String>>>,
    pub built: Arc<Mutex<Vec<Built>>>,
}

impl Program {
    pub fn on_look_up(&self, act: impl Fn() + Send + Sync + 'static) {
        *self.at_look_up.lock().expect("an act") = Some(Box::new(act));
    }

    /// The code references looked for, one list for each time.
    pub fn asked(&self) -> Vec<Vec<String>> {
        self.asked.lock().expect("asked").clone()
    }

    /// Every night built inside a commit.
    pub fn built(&self) -> Vec<Built> {
        self.built.lock().expect("built").clone()
    }

    pub fn last(&self) -> Built {
        self.built().pop().expect("a build")
    }
}

impl Lent for Program {
    fn values(&self) -> Option<RedactionValues> {
        let mut values = self.values.lock().expect("values");
        if values.len() > 1 {
            values.remove(0)
        } else {
            values.first().cloned().unwrap_or_default()
        }
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let mut paths: Vec<String> = refs.iter().map(|(_, code)| code.path.clone()).collect();
        paths.sort();
        self.asked.lock().expect("asked").push(paths);
        if let Some(act) = &*self.at_look_up.lock().expect("an act") {
            act();
        }
        let mut results = RefResults::default();
        for (project, code) in refs {
            let known = self.refs.get(&project, &code);
            let result = known.unwrap_or(RefResult::Unchecked(Unchecked::NoCheckout));
            results.insert(project, code, result);
        }
        results
    }

    fn look_at(&self, _: &ProjectId, _: CommitId, _: &[CodeRef]) -> Vec<RefState> {
        Vec::new()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        self.built.lock().expect("built").push(built.clone());
        let told: Vec<String> = built.told.iter().map(|told| format!("{told:?}")).collect();
        let note = Map::from_iter([("told".to_owned(), json!(told))]);
        (!told.is_empty()).then_some(note)
    }
}

/// One commit as git shows it.
#[derive(Debug, Clone)]
pub struct Shown {
    pub id: CommitId,
    pub parents: Vec<CommitId>,
    pub message: String,
}

/// The commits of `live`, newest first.
pub fn line(lab: &Lab) -> Vec<Shown> {
    let args = ["log", "--format=%H%x1f%P%x1f%B%x1e", "refs/heads/live"];
    let text = lab.hg(&args);
    let commits = text.split('\u{1e}').filter(|part| !part.trim().is_empty());
    let shown = commits.map(|part| {
        let mut parts = part.trim_start().split('\u{1f}');
        let mut next = || parts.next().expect("a field");
        let (id, parents, message) = (next(), next(), next());
        let id_of = |text: &str| CommitId::parse(text).expect("a commit");
        Shown {
            id: id_of(id),
            parents: parents.split_whitespace().map(id_of).collect(),
            message: message.to_owned(),
        }
    });
    shown.collect()
}

/// Every file of a commit, as the fixture git gives them.
pub fn files_at(lab: &Lab, commit: CommitId) -> Files {
    let tree = lab.tree(commit);
    let ids = tree.values().map(|entry| {
        let id = entry.rsplit(' ').next().expect("an id");
        format!("{id}\n")
    });
    let mut text = lab.hg_in(&["cat-file", "--batch"], ids.collect::<String>().as_bytes());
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

/// Puts this memory in a home as one trusted commit.
fn plant(home: &mut Home, label: &str, files: &Files) {
    static MEM_D: Template = Template::new();
    static ROOT: Template = Template::new();
    if *files == Mem::d().files {
        let texts = || {
            let files = Mem::d().files.0.into_iter();
            let text = |bytes| String::from_utf8(bytes).expect("utf-8");
            files
                .map(|(path, bytes)| (path.to_string(), text(bytes)))
                .collect()
        };
        home.lab = Lab::copy(label, &MEM_D, texts);
    } else {
        let root = || Texts::from([("user/root.md".to_owned(), String::new())]);
        home.lab = Lab::copy(label, &ROOT, root);
        let own = files
            .0
            .iter()
            .map(|(path, bytes)| put_file(path.as_str(), bytes));
        let commit = NewCommit::new(From::Nothing, "fixture", own.collect());
        home.lab.mem.commit = home.lab.import(&[commit])[0];
        home.lab.set_live(home.lab.mem.commit);
    }
    home.lab.record(Some(home.lab.mem.commit), None);
}

/// The changes that make this dream state of none.
fn seed_of(state: &State) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut add = |key: String, event: Event| changes.push(Change::Event { key, event });
    let on = || day("2026-12-19");
    for (id, known) in &state.ledger.nodes {
        let node = || id.clone();
        if let Some(hash) = known.approved {
            add(
                format!("approved:{id}"),
                Event::Approved { node: node(), hash },
            );
        }
        if let Some(value) = known.score {
            let set = Event::ScoreSet {
                node: node(),
                value,
                day: on(),
            };
            add(format!("scoreSet:{id}:seed"), set);
        }
        if let Some(bench) = known.bench.clone() {
            let event = Event::Bench {
                node: node(),
                state: bench.state,
                since: bench.since,
                from: bench.from,
                until: bench.until,
            };
            add(format!("bench:{id}:seed"), event);
        }
        if let Some(day) = known.placed.clone() {
            add(
                format!("placedByUser:{id}:seed"),
                Event::PlacedByUser { node: node(), day },
            );
        }
    }
    for (store, items) in [
        (svapna_dream::ItemStore::Candidates, &state.candidates),
        (svapna_dream::ItemStore::Pending, &state.pending),
    ] {
        for (scope, items) in items {
            changes.extend(items.iter().map(|(id, item)| Change::Put {
                store,
                scope: scope.clone(),
                id: id.clone(),
                item: item.clone(),
            }));
        }
    }
    changes
}

/// What a caller hands to `commit_night`: decisions made on this commit, without any id for a new index.
pub fn decisions_on(night: &Night, base: CommitId) -> svapna_dream::Decisions {
    svapna_dream::Decisions {
        base,
        index_ids: BTreeMap::new(),
        ..night.decisions()
    }
}

/// Stores the ids of new indexes in the run, as one that was cut and resumed has them.
pub fn give_ids(night: &Night, run: &Run) {
    for (scope, ids) in night.decisions().index_ids {
        let scope = match scope {
            Scope::User => "user".to_owned(),
            Scope::Project(id) => id.to_string(),
        };
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        let fields = Map::from_iter([("ids".to_owned(), json!(ids))]);
        let key = format!("indexIds:{scope}");
        run.append(Trace::Debates, &key, &[], fields)
            .expect("the ids");
    }
}

/// What was there before a night was tried.
#[derive(Default, Clone)]
struct Before {
    state: State,
    texts: Texts,
}

/// One night in a home of its own.
pub struct Place {
    run: Option<Run>,
    id: Option<RunId>,
    world: Option<World>,
    pub home: Home,
    pub night: Night,
    pub program: Program,
    /// The commit the decisions were made on.
    pub base: CommitId,
    before: Mutex<Before>,
    writes: Arc<AtomicBool>,
}

impl Drop for Place {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.close();
        }
    }
}

impl Place {
    /// The home with svapna started, and no run yet.
    pub fn new(label: &str, night: Night) -> Self {
        let mut place = Self::closed(label, night);
        place.open();
        let seed = seed_of(&place.night.mem.state);
        if !seed.is_empty() {
            place.w().change(By::User, |_| seed).expect("the seed");
        }
        place
    }

    /// The home with memory in it, and svapna not started.
    pub fn closed(label: &str, night: Night) -> Self {
        let mut home = Home::bare(label);
        plant(&mut home, label, &night.mem.files);
        let base = home.lab.mem.commit;
        Self::of(home, night, base)
    }

    /// NIGHT-D in the home of the test that started this process.
    pub fn in_another(home: ManuallyDrop<Home>, base: CommitId) -> Self {
        let home = ManuallyDrop::into_inner(home);
        Self::of(home, night_of_the_rows(), base)
    }

    fn of(home: Home, night: Night, base: CommitId) -> Self {
        let program = Program {
            refs: night.refs.clone().unwrap_or_default(),
            values: Mutex::new(vec![Some(night.values.clone())]),
            ..Program::default()
        };
        Self {
            run: None,
            id: None,
            world: None,
            base,
            home,
            night,
            program,
            before: Mutex::default(),
            writes: Arc::default(),
        }
    }

    /// The same with an open run.
    pub fn begun(label: &str, night: Night) -> Self {
        let mut place = Self::new(label, night);
        place.begin();
        place
    }

    pub fn w(&self) -> &World {
        self.world.as_ref().expect("svapna")
    }

    pub fn run(&self) -> &Run {
        self.run.as_ref().expect("a run")
    }

    /// The run of tonight, also while svapna isn't running.
    pub fn id(&self) -> &RunId {
        self.id.as_ref().expect("a run")
    }

    pub fn hand(&self) -> Hand {
        Hand::of(self.w(), Arc::clone(&self.writes))
    }

    pub fn open(&mut self) {
        self.world = Some(self.home.open());
    }

    /// svapna started again, and every run it begins has this id.
    pub fn reopen_for(&mut self, run: &RunId) {
        self.close();
        let run = run.clone();
        let draw = move |seams| svapna_dream::Seams {
            run_id: Some(Arc::new(move |_| Ok(run.clone()))),
            ..seams
        };
        let world = self.home.starting_with(|opening| opening, draw);
        let _ = world.mem.status();
        self.world = Some(world);
    }

    /// The ids for new indexes that the run has stored for a scope.
    pub fn index_ids(&self, scope: &Scope) -> Vec<String> {
        let key = match scope {
            Scope::User => "indexIds:user".to_owned(),
            Scope::Project(id) => format!("indexIds:{id}"),
        };
        let stored = self.run().stored(Trace::Debates, &key).expect("stored");
        let stored = stored.expect("ids");
        let ids = stored["ids"].as_array().expect("a list").iter();
        ids.map(|id| id.as_str().expect("an id").to_owned())
            .collect()
    }

    pub fn open_no_git(&mut self) {
        self.world = Some(self.home.open_no_git());
    }

    pub fn close(&mut self) {
        // What the user still has to do holds memory open.
        if let Some(w) = &self.world {
            w.seam.drop_acts();
        }
        *self.program.at_look_up.lock().expect("an act") = None;
        self.run = None;
        self.world = None;
    }

    /// Ends svapna and starts it again, with no run in hand.
    pub fn restart(&mut self) {
        self.close();
        self.open();
    }

    /// Takes the open run, or a new one with the ids of the goldens.
    pub fn begin(&mut self) {
        self.run = None;
        self.begin_plain();
        if !self.run().resumed() {
            give_ids(&self.night, self.run());
        }
    }

    /// The same, and the run draws its own ids.
    pub fn begin_plain(&mut self) {
        self.run = None;
        let run = self.w().begin(Trigger::Schedule).expect("begin");
        self.id = Some(run.id().clone());
        self.run = Some(run);
    }

    /// The checker finds these too: the first list in the first night built, the second in the next one, and so on.
    pub fn refuse(&self, rounds: Vec<Vec<(&'static str, String)>>) {
        let built = Arc::clone(&self.program.built);
        let users = Arc::clone(&self.hand().writes);
        let hook = Arc::downgrade(&self.w().hook);
        self.w().hook.during(move |_, _| {
            let round = built.lock().expect("built").len();
            let is_users = users.load(Ordering::SeqCst);
            let found = rounds.get(round.wrapping_sub(1)).filter(|_| !is_users);
            let found = found.into_iter().flatten();
            let found = found.map(|(code, path)| problem(code, path));
            hook.upgrade().expect("the hook").find(found.collect());
        });
    }

    /// No scripted refusals from here on.
    pub fn refuse_nothing(&self) {
        self.w().hook.during(|_, _| {});
        self.w().hook.find(Vec::new());
    }

    /// Another night on the memory and dream state as they are now.
    pub fn next(&mut self, make: impl FnOnce(&Mem) -> Night) {
        self.run = None;
        let mem = self.mem();
        self.night = make(&mem);
        self.base = self.home.lab.live();
        self.program = Program {
            refs: self.night.refs.clone().unwrap_or_default(),
            values: Mutex::new(vec![Some(self.night.values.clone())]),
            ..Program::default()
        };
        self.begin();
    }

    /// Memory and dream state as they are now.
    pub fn mem(&self) -> Mem {
        let state = self.w().read().expect("the state");
        Mem {
            files: files_at(&self.home.lab, self.home.lab.live()),
            state: (*state).clone(),
        }
    }

    pub fn commit(&self) -> Result<NightEnd, DreamError> {
        *self.before.lock().expect("before") = Before {
            state: (*self.w().read().expect("the state")).clone(),
            texts: self.home.files(),
        };
        self.commit_again()
    }

    /// The same, held to what was there before the call before it.
    pub fn commit_again(&self) -> Result<NightEnd, DreamError> {
        let decisions = decisions_on(&self.night, self.base);
        self.run().commit_night(decisions, &self.program)
    }

    /// Commits the night, which must work, and holds the end to every rule.
    #[track_caller]
    pub fn applies(&self, what: &str) -> Out {
        let end = self.commit().unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(end, NightEnd::Applied, "{what}");
        self.applied(what)
    }

    /// Holds a night that was applied to every rule that doesn't depend on its case.
    #[track_caller]
    pub fn applied(&self, what: &str) -> Out {
        let lab = &self.home.lab;
        let (built, live) = (self.program.last(), lab.live());
        let commits = line(lab);
        let own = self.own_commits(&commits);
        let after = files_at(lab, live);
        let before = if built.files.is_empty() {
            assert_eq!(own.len(), 0, "{what}: no commit without a change");
            after.clone()
        } else {
            assert_eq!(own.len(), 1, "{what}: one commit");
            assert_eq!(own[0].id, live, "{what}: it is the last");
            assert_eq!(own[0].parents.len(), 1, "{what}");
            files_at(lab, own[0].parents[0])
        };
        let mut want = before.clone();
        for edit in &built.files {
            match edit {
                Edit::Put { path, bytes } => drop(want.0.insert(path.clone(), bytes.clone())),
                Edit::Remove { path } => drop(want.0.remove(path)),
            }
        }
        assert_eq!(names(&after), names(&want), "{what}: the files");
        assert!(after == want, "{what}: the bytes");
        let mut night = self.night.clone();
        night.mem.files = before;
        night.mem.state = self.before.lock().expect("before").state.clone();
        for id in self.placed(&commits) {
            night.mem.placed(&id);
        }
        for (key, why) in &built.waiting {
            if let WaitsFor::Refused(code) = why {
                night.refused.insert(key.clone(), code.clone());
            }
        }
        let state = (*self.w().read().expect("the state")).clone();
        let mem = Mem {
            files: after,
            state,
        };
        let out = Out { built, mem };
        must::hold(&night, &out);
        self.assert_ledger(what, &out.keys());
        let files = self.home.run_files(self.id());
        assert!(files.contains_key("applied"), "{what}: {:?}", files.keys());
        assert!(!files.contains_key("result.json"), "{what}");
        self.assert_memory_ok(what);
        out
    }

    pub fn assert_memory_ok(&self, what: &str) {
        let status = self.w().mem.status();
        let got = (status.state, status.last);
        assert_eq!(got, (StateName::Ok, Some(self.home.lab.live())), "{what}");
    }

    /// The commits of this run on `live`.
    pub fn own_commits<'a>(&self, line: &'a [Shown]) -> Vec<&'a Shown> {
        let trailer = format!("\nSvapna-Dream-Run: {}\n", self.id());
        let own = line
            .iter()
            .filter(|commit| commit.message.contains(&trailer));
        own.collect()
    }

    /// The memories the user moved after the decisions were made, by the test's own look at the trees.
    fn placed(&self, line: &[Shown]) -> BTreeSet<String> {
        let mut placed = BTreeSet::new();
        for commit in line.iter().take_while(|commit| commit.id != self.base) {
            let by_user = commit.message.contains("\nSvapna-Actor: user\n");
            if !by_user || commit.message.contains("\nSvapna-Action: delete\n") {
                continue;
            }
            let look = |id| Look::at(&files_at(&self.home.lab, id));
            let (before, after) = (look(commit.parents[0]), look(commit.id));
            let both = before
                .live
                .keys()
                .filter(|name| after.live.contains_key(name));
            let moved = both.filter(|name| before.parents(name) != after.parents(name));
            placed.extend(moved.map(|(_, id)| id.clone()));
        }
        placed
    }

    /// Fails unless the night is over, on whatever way: this tree, and the ledger and candidates that belong to it, each line once.
    #[track_caller]
    pub fn ended(&self, what: &str, files: &Files, want: &Out) {
        let lab = &self.home.lab;
        let after = files_at(lab, lab.live());
        assert_eq!(names(&after), names(files), "{what}: the files");
        for (path, bytes) in &files.0 {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(text(&after.0[path]), text(bytes), "{what}: {path}");
        }
        let count = usize::from(!want.built.files.is_empty());
        assert_eq!(self.own_commits(&line(lab)).len(), count, "{what}: commits");
        let mut own = self.lines_of(self.id());
        let mut keys: Vec<_> = want.keys().into_iter().map(str::to_owned).collect();
        own.sort();
        keys.sort();
        assert_eq!(own, keys, "{what}: the run's lines");
        self.assert_no_line_twice(what);
        let state = self.w().read().expect("the state");
        let items = |state: &State| {
            let mut all = state.candidates.clone();
            all.retain(|_, items| !items.is_empty());
            all
        };
        let (got, want) = (items(&state), items(&want.mem.state));
        assert_eq!(got, want, "{what}: the candidates");
        let files = self.home.run_files(self.id());
        let has_ended = files.contains_key("applied") || files["meta.json"].contains("\"empty\"");
        assert!(has_ended, "{what}: {:?}", files.keys());
        assert_eq!(self.w().status(), Status::Ready, "{what}");
    }

    /// ONCE: the run's lines are these, and no key is on two lines.
    #[track_caller]
    fn assert_ledger(&self, what: &str, keys: &[&str]) {
        let run = self.id();
        let mut own = self.lines_of(run);
        let before = &self.before.lock().expect("before").texts;
        let old = before.get("ledger.jsonl").map_or("", String::as_str);
        let known: BTreeSet<String> = lines(old).into_iter().map(|(_, key)| key).collect();
        let mut want: Vec<_> = keys.iter().map(|key| (*key).to_owned()).collect();
        want.retain(|key| !known.contains(key));
        own.sort();
        want.sort();
        assert_eq!(own, want, "{what}: the run's lines");
        self.assert_no_line_twice(what);
    }

    #[track_caller]
    pub fn assert_no_line_twice(&self, what: &str) {
        let mut seen = BTreeSet::new();
        for (_, key) in lines(&self.home.text("ledger.jsonl")) {
            assert!(seen.insert(key.clone()), "{what}: {key} is there twice");
        }
    }

    /// The keys of the lines this run wrote.
    pub fn lines_of(&self, run: &RunId) -> Vec<String> {
        let all = lines(&self.home.text("ledger.jsonl")).into_iter();
        let own = all.filter(|(by, _)| by == run.as_str());
        own.map(|(_, key)| key).collect()
    }

    /// Fails unless nothing has happened and the run is open with its answers.
    #[track_caller]
    pub fn assert_nothing(&self, what: &str) {
        let line = line(&self.home.lab);
        assert_eq!(self.own_commits(&line).len(), 0, "{what}: no commit");
        let before = self.before.lock().expect("before").texts.clone();
        assert_eq!(self.home.files(), before, "{what}: dream state");
        let files = self.home.run_files(self.id());
        let names: Vec<&str> = files.keys().map(String::as_str).collect();
        assert_eq!(names, ["debates.jsonl", "meta.json"], "{what}: the run");
        assert!(files["meta.json"].contains("\"ended\":null"), "{what}");
        assert_eq!(self.w().status(), Status::Ready, "{what}");
        let ids = self.run().stored(Trace::Debates, "indexIds:user");
        assert!(ids.expect("stored").is_some(), "{what}: its answers");
    }

    /// Whether git has an object with these bytes.
    pub fn has_blob(&self, bytes: &[u8]) -> bool {
        self.objects()
            .contains(&object_id("blob", bytes).to_string())
    }

    pub fn objects(&self) -> BTreeSet<String> {
        let args = [
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname)",
        ];
        self.home.lab.hg(&args).lines().map(str::to_owned).collect()
    }
}

/// Who wrote each line, and its key.
fn lines(ledger: &str) -> Vec<(String, String)> {
    let all = ledger.lines().map(|line| {
        let line: Value = serde_json::from_str(line).expect("a line");
        let text = |key: &str| line[key].as_str().expect("text").to_owned();
        (text("by"), text("key"))
    });
    all.collect()
}

fn names(files: &Files) -> Vec<String> {
    files.0.keys().map(|path| short(path.as_str())).collect()
}

/// The text of a file of memory.
pub fn text_of(files: &Files, at: &str) -> String {
    let path = crate::build::full(at);
    let bytes = files.0.get(&path).unwrap_or_else(|| panic!("no {at}"));
    String::from_utf8(bytes.clone()).expect("utf-8")
}

/// The full path of `PA/nodes/pc000004` as a problem names it.
pub fn at(place: &str) -> String {
    crate::build::full(place).to_string()
}
