//! Random nights: commits, the user, outside changes, faults and cuts in any order (T-D1-51).

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use svapna_dream::{By, Change, DreamError, EndReason, ItemStore, Recovery, Trace, Trigger};
use svapna_memory::{Scope, StateName};
use svapna_store::RunId;

use crate::h::*;
use crate::lab::*;
use crate::own::*;
use crate::quiet::Draw;

/// One commit that was tried: its numbers name its score, its candidate and its node.
struct Tried {
    n: u64,
    run: RunId,
    memory: bool,
    /// None while nobody can know yet.
    happened: Option<bool>,
}

/// What must hold at the end.
#[derive(Default)]
struct Model {
    tried: Vec<Tried>,
    /// Candidates the user put, and those the user removed.
    put: BTreeSet<String>,
    removed: BTreeSet<String>,
    /// Memory nodes the user made.
    nodes: BTreeSet<String>,
    marks: BTreeMap<u64, u64>,
    answers: BTreeMap<RunId, Vec<String>>,
    accepted: bool,
}

fn item_id(n: u64) -> String {
    format!("c{n:07}")
}

fn memory_id(n: u64) -> String {
    format!("5{n:07}")
}

fn memory_path(n: u64) -> String {
    format!("user/bench/{}.md", memory_id(n))
}

const CUTS: [&str; 18] = [
    "made runs/R",
    "temp runs/R/meta.json",
    "placed runs/R/meta.json",
    "appended runs/R/observations.jsonl",
    "placed runs/R/note.json",
    "temp runs/R/result.json",
    "placed runs/R/result.json",
    "memory BlobsStored",
    "memory ReadBack",
    "memory PendingRecorded",
    "memory RefMoved",
    "memory LastRecorded",
    "appended ledger.jsonl",
    "placed candidates/user.json",
    "placed runs/R/applied",
    "deleted runs/R/result.json",
    "deleted runs/R/note.json",
    "placed ledger.snapshot.json",
];

const FAULTS: [&str; 6] = [
    "append ledger.jsonl",
    "write candidates/user.json",
    "write runs/R/applied",
    "write runs/R/result.json",
    "delete runs/R/result.json",
    "write ledger.snapshot.json",
];

struct Case {
    what: String,
    home: Home,
    w: Option<World>,
    draw: Draw,
    model: Model,
    n: u64,
}

impl Case {
    fn w(&self) -> &World {
        self.w.as_ref().expect("svapna runs")
    }

    fn restart(&mut self) {
        self.w = None;
        self.w = Some(self.home.open());
        let found = self.w().recover();
        found.unwrap_or_else(|e| panic!("{}: recover: {e}", self.what));
    }

    /// Does one act, perhaps cut at a random point; true when it was, and before svapna starts again the log of a commit is read.
    fn cut(&mut self, act: impl FnOnce(&mut Self)) -> bool {
        if self.draw.below(3) == 0 {
            let at = self.draw.of(&CUTS);
            self.w().seam.on(at, || resume_unwind(Box::new("cut")));
        }
        let done = catch_unwind(AssertUnwindSafe(|| act(self)));
        self.learn();
        self.w().seam.drop_acts();
        let Err(cause) = done else {
            return false;
        };
        if cause.downcast_ref::<&str>() != Some(&"cut") {
            resume_unwind(cause);
        }
        self.restart();
        true
    }

    /// The run must have all its answers; the handle, unless something stands in the way.
    fn begin(&mut self) -> Option<svapna_dream::Run> {
        let run = match self.w().begin(Trigger::Now) {
            Ok(run) => run,
            Err(DreamError::Memory(_) | DreamError::Unapplied { .. } | DreamError::Io { .. }) => {
                return None;
            }
            Err(other) => panic!("{}: begin: {other}", self.what),
        };
        for key in self.model.answers.entry(run.id().clone()).or_default() {
            let stored = run.stored(Trace::Observations, key).expect("stored");
            assert_eq!(stored, Some(answer(key)), "{}: {key}", self.what);
        }
        Some(run)
    }

    fn append(&mut self) {
        let Some(run) = self.begin() else { return };
        let key = format!("a{}", self.n);
        run.append(Trace::Observations, &key, &[], answer(&key))
            .expect("append");
        self.model
            .answers
            .entry(run.id().clone())
            .or_default()
            .push(key);
    }

    fn commit(&mut self) {
        let Some(run) = self.begin() else { return };
        self.settle();
        let (n, memory) = (self.n, self.draw.below(2) == 0);
        self.model.tried.push(Tried {
            n,
            run: run.id().clone(),
            memory,
            happened: None,
        });
        self.w().seam.take();
        let mut build = only(vec![
            score_set(&n.to_string(), &item_id(n), 1),
            candidate(Scope::User, &item_id(n)),
        ]);
        build.note = Some(note());
        if memory {
            let text = node(&memory_id(n), "a dream's");
            build.memory = Some(edits(vec![set(&memory_path(n), text)]));
        }
        let done = run.commit(self.w().at(), |_| Ok(build));
        let tried = self.model.tried.last_mut().expect("this one");
        tried.happened = match done {
            Ok(_) => Some(true),
            Err(DreamError::Unapplied { .. }) => None,
            Err(DreamError::Memory(_) | DreamError::Io { .. }) => Some(false),
            Err(other) => panic!("{}: commit: {other}", self.what),
        };
    }

    /// What the log says about a commit that was cut or left in doubt, when it says enough.
    fn learn(&mut self) {
        let (n, log) = (self.n, self.w().seam.take());
        let has = |what: &str| log.iter().any(|line| line == what);
        let tried = self.model.tried.last_mut();
        if let Some(tried) = tried.filter(|t| t.n == n && t.happened.is_none()) {
            if tried.memory {
                if has("memory LastRecorded") {
                    tried.happened = Some(true);
                } else if !has("memory PendingRecorded") {
                    tried.happened = Some(false);
                }
            } else {
                tried.happened = Some(has("placed runs/R/result.json"));
            }
        }
    }

    /// A new event, and a new item or the removal of one that is there.
    fn user_list(&mut self) -> (Vec<Change>, Option<String>) {
        let n = self.n;
        let known = self.w().read().map(|state| {
            let items = state
                .candidates
                .get(&Scope::User)
                .cloned()
                .unwrap_or_default();
            items
                .into_keys()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
        });
        let known = known.unwrap_or_default();
        let gone = (self.draw.below(2) == 0 && !known.is_empty()).then(|| {
            let ids: Vec<&str> = known.iter().map(String::as_str).collect();
            self.draw.of(&ids).to_owned()
        });
        let item = match &gone {
            Some(id) => remove_item(ItemStore::Candidates, Scope::User, id),
            None => candidate(Scope::User, &item_id(n)),
        };
        (vec![watermark(CH2, n), item], gone)
    }

    /// Asks until it is through; false when a run in doubt stands in the way.
    fn change(&self, list: &[Change]) -> bool {
        loop {
            match self.w().change(By::User, |_| list.to_vec()) {
                Ok(()) => return true,
                Err(DreamError::Unapplied { .. }) => return false,
                Err(DreamError::Io { .. }) => self.w().seam.calm(),
                Err(other) => panic!("{}: change: {other}", self.what),
            }
        }
    }

    fn write_memory(&mut self) {
        let w = self.w();
        if w.mem.status().state != StateName::Ok {
            return;
        }
        let text = node(&memory_id(self.n), "the user's");
        let inputs = svapna_memory::WriteInputs::default();
        let (user, action) = (svapna_memory::Actor::User, svapna_memory::Action::Edit);
        let made = w.mem.write(
            &[set(&memory_path(self.n), text)],
            w.at(),
            &inputs,
            user,
            action,
        );
        made.unwrap_or_else(|e| panic!("{}: the user's write: {e:?}", self.what));
        self.model.nodes.insert(memory_path(self.n));
    }

    fn outside(&mut self) {
        if self.w().mem.status().state != StateName::Ok {
            return;
        }
        let puts = vec![put_file(
            &memory_path(self.n),
            node(&memory_id(self.n), "outside"),
        )];
        let new = NewCommit::new(From::At(self.home.lab.live()), "outside", puts);
        self.home.lab.set_live(self.home.lab.import(&[new])[0]);
        self.w().reader.check_live(far()).expect("a look");
        assert_eq!(
            self.w().mem.status().state,
            StateName::Held,
            "{}",
            self.what
        );
    }

    /// The user's answer to an outside change, if there is one.
    fn release(&mut self) {
        if self.w().mem.status().state != StateName::Held {
            return;
        }
        if self.draw.below(2) == 0 {
            self.w().accept();
            self.model.accepted = true;
        } else {
            self.w().put_back();
        }
    }

    fn act(&mut self) {
        self.n += 1;
        match self.draw.below(12) {
            0..=1 => drop(self.cut(Self::append)),
            2..=5 => drop(self.cut(Self::commit)),
            6..=7 => self.change_or_cut(),
            8 => self.write_memory(),
            9 => self.outside(),
            10 => self.release(),
            _ if self.draw.below(2) == 0 => {
                let fault = self.draw.of(&FAULTS);
                self.w().seam.refuse(fault);
            }
            _ => {
                self.w().seam.calm();
                if let Some(run) = self.begin().filter(|_| self.draw.below(3) == 0) {
                    run.drop_run(EndReason::Cancelled).expect("drop");
                }
            }
        }
        self.settle();
    }

    /// The user's change; one that is cut is asked for again after the restart.
    fn change_or_cut(&mut self) {
        let (list, gone) = self.user_list();
        let mut through = false;
        if self.cut(|case| through = case.change(&list)) {
            assert!(self.change(&list), "{}: the user asks again", self.what);
            through = true;
        }
        if !through {
            return;
        }
        self.model.marks.insert(self.n, self.n);
        match gone {
            Some(id) => drop(self.model.removed.insert(id)),
            None => drop(self.model.put.insert(item_id(self.n))),
        }
    }

    /// Learns from the files whether a commit that nobody could judge has happened.
    fn settle(&mut self) {
        let Some(tried) = self.model.tried.last_mut().filter(|t| t.happened.is_none()) else {
            return;
        };
        let folder = self.home.d().join("runs").join(tried.run.as_str());
        if !folder.join("result.json").exists() || folder.join("applied").exists() {
            tried.happened = Some(folder.join("applied").exists());
        }
    }

    fn assert_end(mut self) {
        self.w().seam.calm();
        self.restart();
        self.release();
        let found = self
            .w()
            .recover()
            .unwrap_or_else(|e| panic!("{}: {e}", self.what));
        assert!(
            !matches!(found, Recovery::Waiting { .. }),
            "{}: {found:?}",
            self.what
        );
        self.settle();
        let what = &self.what;
        let state = self.w().read().unwrap_or_else(|e| panic!("{what}: {e}"));
        let tree = self.home.lab.tree(self.home.lab.live());
        let mut items = self.model.put.clone();
        for tried in &self.model.tried {
            let what = format!("{what}: commit {} of {}", tried.n, tried.run);
            let happened = tried
                .happened
                .unwrap_or_else(|| panic!("{what}: still not known"));
            let id = item_id(tried.n);
            let scored = state.ledger.nodes.contains_key(&node_id(&id));
            assert_eq!(scored, happened, "{what}: its event");
            if happened {
                items.insert(id);
            }
            let node = tree.contains_key(&memory_path(tried.n));
            assert!(
                node == (happened && tried.memory) || self.model.accepted,
                "{what}: its node"
            );
            assert!(
                node || !(happened && tried.memory),
                "{what}: its node is lost"
            );
        }
        items.retain(|id| !self.model.removed.contains(id));
        let stored = state
            .candidates
            .get(&Scope::User)
            .cloned()
            .unwrap_or_default();
        let stored: BTreeSet<String> = stored.into_keys().map(|id| id.to_string()).collect();
        let mut want = items;
        if !self.model.removed.contains(C4) {
            want.insert(C4.to_owned());
        }
        assert_eq!(stored, want, "{what}: the items");
        for path in &self.model.nodes {
            assert!(tree.contains_key(path), "{what}: {path}");
        }
        if let Some(most) = self.model.marks.keys().max() {
            assert!(
                state.ledger.watermarks[&chat(CH2)] >= *most,
                "{what}: the user's events"
            );
        }
        let ledger = self.home.text("ledger.jsonl");
        let mut keys = BTreeSet::new();
        for line in ledger.lines() {
            let key = line.split('"').nth(5).expect("a key").to_owned();
            assert!(keys.insert(key), "{what}: twice: {line}");
        }
        for (run, answers) in &self.model.answers {
            let text = self
                .home
                .run_files(run)
                .remove("observations.jsonl")
                .unwrap_or_default();
            for key in answers {
                assert!(
                    text.contains(&format!("\"key\":\"{key}\"")),
                    "{what}: {key} is lost"
                );
            }
        }
        self.home.assert_quiet(what);
    }
}

pub fn random_nights(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let home = Home::seeded("random-nights");
        let w = Some(home.open());
        // Numbers from 100 on, clear of SEED's.
        let mut case = Case {
            what: format!("seed {seed}"),
            home,
            w,
            draw: Draw::new(0x5eed_0051 + seed * 7919),
            model: Model::default(),
            n: 100,
        };
        for _ in 0..30 {
            case.act();
        }
        case.assert_end();
    }
}

#[test]
fn t51_random_nights_a() {
    random_nights(0..4);
}

#[test]
fn t51_random_nights_b() {
    random_nights(4..8);
}

#[test]
fn t51_random_nights_c() {
    random_nights(8..12);
}
