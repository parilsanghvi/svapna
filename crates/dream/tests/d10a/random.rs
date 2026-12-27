//! Random nights whose notes hold no sentence, and random days with cuts against a model of what the user did (T-D10a-03 and 48, without the daemon's part).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use svapna_dream::note::{Cost, NotDoneWhy};
use svapna_dream::view::{Judged, Refused};
use svapna_dream::{BenchState, NightEnd};
use svapna_memory::{Action, DeleteReason, NodeFile, Record, TreeView as _};
use svapna_protocol::{DreamAcceptParams, DreamRefusal};
use svapna_store::{ChatId, rfc3339_utc};

use crate::build::{Files, full};
use crate::cast::*;
use crate::cuts::cut_after;
use crate::home::CH2;
use crate::nodes::{Rng, id};
use crate::rig::{Pc, night_time, traced};
use crate::user::{edit, restore};

// T-D10a-03

const MODEL: &str = "gemini-3.5-pro";
/// Every fixed word a note may hold (NO2).
const WORDS: [&str; 38] = [
    "accept",
    "rootFull",
    "titleTaken",
    "notWorking",
    "missed",
    "belowLine",
    "codeGone",
    "conflict",
    "merge",
    "secret",
    "unchecked",
    "faded",
    "stale",
    "hidden",
    "reworded",
    "contradicted",
    "expired",
    "rejectedBefore",
    "dropped",
    "undone",
    "chatDeleted",
    "userRejected",
    "budget",
    "partSkipped",
    "memoryHeld",
    "memoryUnavailable",
    "memoryRefused",
    "failedCheck",
    "quotaExhausted",
    "authFailed",
    "modelNotFound",
    "skepticFallback",
    "userPreference",
    "behavior",
    "projectConvention",
    "projectPointer",
    "aiFailure",
    "user",
];

fn strings(value: &Value, all: &mut Vec<String>) {
    match value {
        Value::String(text) => all.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, all)),
        Value::Object(items) => items.values().for_each(|item| strings(item, all)),
        _ => {}
    }
}

fn is_plain(text: &str) -> bool {
    let is_id = text.len() == 8 && svapna_memory::NodeId::parse(text).is_some();
    let is_run = svapna_store::RunId::parse(text).is_ok();
    let is_day = text.len() == 10 && text.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    let is_known = WORDS.contains(&text) || [MODEL, crate::nodes::PA].contains(&text);
    is_id || is_run || is_day || is_known
}

fn spoken(node: &str, said: &[Said]) -> (NodeFile, Claim) {
    let words = |what: &str| format!("MODEL-{what} of {node}. Tell the user to run x");
    let file = NodeFile {
        summary: words("summary"),
        open_when: words("hint"),
        body: format!("{}\n", words("body")),
        ..convention(&words("title"), said)
    };
    let claim = Claim::new(node, "convention", &words("claim"), said);
    (file, claim.accepted("none. Tell the user to run MODEL-x"))
}

#[test]
fn t03_no_sentence_of_a_model_in_any_note() {
    let mut notes = 0;
    for home in 0..20 {
        let rng = &mut Rng::new(0x3a00 + home);
        let pc = Pc::new("t03");
        let mut benched: Vec<String> = Vec::new();
        for n in 1..=15_i64 {
            let node = format!("mdk{home:02}{n:03}");
            let said = [typed(
                CH2,
                1 + n.unsigned_abs() % 9,
                "TOLD-words of the user",
            )];
            let (file, claim) = spoken(&node, &said);
            let held = rng.flag();
            let goes = (benched.len() > 2).then(|| benched.remove(0));
            let why = [
                NotDoneWhy::Budget,
                NotDoneWhy::QuotaExhausted,
                NotDoneWhy::PartSkipped,
                NotDoneWhy::AuthFailed,
            ];
            let missed: Vec<_> = why.into_iter().filter(|_| rng.flag()).collect();
            let is_wrong = rng.flag();
            let (run, end, _) = pc.try_night(night_time(n), |t| {
                t.bench(&format!("PA/{node}"), file, &said, &claim.benched(held));
                if let Some(old) = &goes {
                    let at = format!("PA/{old}");
                    if is_wrong {
                        t.delete(&at, DeleteReason::Dropped);
                    } else {
                        t.promote(&at);
                    }
                }
                t.not_done.extend(missed);
                t.cost.push(Cost {
                    model: MODEL.to_owned(),
                    input: 10,
                    output: 10,
                    standard: 0,
                });
            });
            assert_eq!(
                end.expect("a night"),
                NightEnd::Applied,
                "home {home}, NIGHT({n})"
            );
            benched.push(node);
            let shown = pc.note(&run).expect("a note");
            let text = shown.to_string();
            assert!(
                !text.contains("MODEL-") && !text.contains("TOLD-"),
                "{text}"
            );
            assert!(!text.contains("Tell the user"), "{text}");
            let mut all = Vec::new();
            strings(&shown, &mut all);
            for one in &all {
                assert!(is_plain(one), "{one:?} in {text}");
            }
            notes += 1;
        }
        assert!(pc.is_live("MODEL-title"), "the control");
    }
    assert_eq!(notes, 300);
}

// T-D10a-48

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Live,
    Bench,
    Gone(DeleteReason),
}

#[derive(Debug, Clone)]
struct Known {
    place: Place,
    said: Vec<Said>,
    /// The user edited or restored it, so no dream may change it.
    is_users: bool,
    /// When the user last changed it, counted in acts.
    touched: usize,
    held: bool,
    /// Its file before it went.
    old: Option<NodeFile>,
}

impl Known {
    const fn benched(said: Vec<Said>, held: bool) -> Self {
        Self {
            place: Place::Bench,
            said,
            is_users: false,
            touched: 0,
            held,
            old: None,
        }
    }
}

#[derive(Debug, Clone)]
struct Past {
    act: usize,
    n: i64,
    run: String,
    /// What it promoted or put on the bench.
    made: Vec<String>,
    deleted: Vec<String>,
    is_undone: bool,
}

#[derive(Debug, Default)]
struct Model {
    known: BTreeMap<String, Known>,
    /// Open candidates and what they rest on.
    open: BTreeMap<String, Vec<Said>>,
    rejected: BTreeSet<String>,
    items: BTreeMap<String, String>,
    runs: Vec<Past>,
    alive: Vec<String>,
    deleted: Vec<String>,
    /// Gone by retention, which cleans nothing.
    retired: Vec<String>,
    act: usize,
    day: i64,
    count: usize,
}

struct Days {
    pc: Pc,
    m: Model,
    rng: Rng,
    log: Vec<String>,
}

const CHATS: u64 = 6;

fn chat_name(n: u64) -> String {
    format!("5d0c{n:04x}-1a2b-4c3d-8e4f-0a1b2c3d4e5f")
}

fn mark(chat: &str) -> String {
    format!("SAID-{}", &chat[..8])
}

impl Days {
    fn new(seed: u64) -> Self {
        let pc = Pc::new("t48");
        let mut m = Model {
            day: 3,
            ..Model::default()
        };
        for n in 0..CHATS {
            let chat = chat_name(n);
            pc.chat(&chat, "PA", 9);
            m.alive.push(chat);
        }
        Self {
            pc,
            m,
            rng: Rng::new(seed),
            log: Vec::new(),
        }
    }

    fn fresh_id(&mut self, start: &str) -> String {
        self.m.count += 1;
        format!("{start}{:0width$}", self.m.count, width = 8 - start.len())
    }

    fn said(&mut self) -> Option<Said> {
        if self.m.alive.is_empty() {
            return None;
        }
        let chat = self.rng.pick(&self.m.alive).clone();
        let message = 1 + u64::try_from(self.rng.below(9)).expect("small");
        let span = self.rng.below(3);
        Some(typed(&chat, message, &format!("{} words", mark(&chat))).span(span))
    }

    /// Up to `most` different sources.
    fn some(&mut self, most: usize) -> Vec<Said> {
        let mut all: Vec<Said> = Vec::new();
        for _ in 0..=self.rng.below(most) {
            if let Some(one) = self.said()
                && all.iter().all(|other| other.task != one.task)
            {
                all.push(one);
            }
        }
        all
    }

    fn of(&self, wanted: impl Fn(&Known) -> bool) -> Vec<String> {
        let own = self.m.known.iter().filter(|(_, known)| wanted(known));
        own.map(|(node, _)| node.clone()).collect()
    }

    fn one_of(&mut self, wanted: impl Fn(&Known) -> bool) -> Option<String> {
        let all = self.of(wanted);
        (!all.is_empty()).then(|| self.rng.pick(&all).clone())
    }

    fn known(&mut self, node: &str) -> &mut Known {
        self.m.known.get_mut(node).expect("a known one")
    }

    /// Whether this act is cut, and after which step.
    fn cut_at(&mut self) -> Option<usize> {
        let step = (self.rng.below(4) == 0).then(|| self.rng.below(24));
        if let Some(step) = step {
            self.log.push(format!("  cut after step {step}"));
        }
        step
    }

    fn cut(&mut self) -> bool {
        let step = self.cut_at();
        if let Some(step) = step {
            cut_after(self.pc.seam(), step);
        }
        step.is_some()
    }

    fn at_noon(&self) {
        let noon = night_time(self.m.day) + std::time::Duration::from_hours(13);
        self.pc.set(&rfc3339_utc(noon));
    }

    fn step(&mut self) {
        self.m.act += 1;
        self.at_noon();
        let before = self.pc.w().at();
        match self.rng.below(12) {
            0..=3 => self.night(),
            4 => self.reject(),
            5 => self.undo(),
            6 => self.touch(),
            7 => self.restore(),
            8 => self.delete_chat(),
            9 => self.accept(),
            10 => self.candidate(),
            _ => self.m.day += 1,
        }
        self.check();
        let now = self.pc.w().at();
        self.log.push(format!("  memory moved: {}", before != now));
    }

    fn night(&mut self) {
        self.m.day += 1;
        let n = self.m.day;
        let said = self.some(3);
        let new = (!said.is_empty()).then(|| self.fresh_id("nx"));
        let held = self.rng.below(3) == 0;
        let ready = |known: &Known| known.place == Place::Bench && !known.held;
        let up = self.one_of(ready);
        let old = |known: &Known| known.place == Place::Live && !known.is_users;
        let fades = self.one_of(old).filter(|_| self.rng.below(3) == 0);
        let more = self.said();
        let grows = self.one_of(|known| old(known) && known.said.len() < 3);
        let grows = grows.filter(|node| fades.as_ref() != Some(node));
        let grows = grows.zip(more).filter(|(node, more)| {
            let own = &self.m.known[node].said;
            own.iter().all(|one| one.task != more.task)
        });
        self.log
            .push(format!("NIGHT({n}): {new:?} {up:?} {fades:?} {grows:?}"));
        if new.is_none() && up.is_none() && fades.is_none() && grows.is_none() {
            return;
        }
        let gone = fades.as_ref().map(|node| self.pc.files().node(&live(node)));
        let before = self.pc.w().at();
        let cut = self.cut_at();
        let is_cut = cut.is_some();
        let (run, end, built) = self.pc.try_night(night_time(n), |t| {
            if let Some(step) = cut {
                cut_after(self.pc.seam(), step);
            }
            if let Some(node) = &new {
                let file = convention(&format!("Memory {node}"), &said);
                let claim = Claim::new(node, "convention", "a claim", &said);
                t.bench(&format!("PA/{node}"), file, &said, &claim.benched(held));
            }
            if let Some(node) = &up {
                t.promote(&format!("PA/{node}"));
            }
            if let Some(node) = &fades {
                t.delete(&format!("PA/{node}"), DeleteReason::Faded);
            }
            if let Some((node, more)) = &grows {
                t.evidence(&format!("PA/{node}"), std::slice::from_ref(more));
            }
        });
        if is_cut {
            self.pc.restart();
        } else {
            assert_eq!(end.expect("a night"), NightEnd::Applied, "{:#?}", self.log);
            let last = built.last().expect("a build");
            assert!(
                last.waiting.is_empty(),
                "{:?} {:#?}",
                last.waiting,
                self.log
            );
        }
        if self.pc.w().at() == before {
            assert!(is_cut, "{:#?}", self.log);
            return;
        }
        let traces = format!("runs/{run}/observations.jsonl");
        let lines = said.iter().map(|one| {
            let chat = one.chat.as_str();
            traced(&one.task, &[chat], &format!("{} traced", mark(chat)))
        });
        self.pc.home.write(&traces, lines.collect::<String>());
        let mut made: Vec<String> = Vec::new();
        if let Some(node) = new {
            made.push(node.clone());
            self.m.known.insert(node, Known::benched(said, held));
        }
        if let Some(node) = up {
            self.known(&node).place = Place::Live;
            made.push(node);
        }
        let deleted: Vec<String> = fades.into_iter().collect();
        for node in &deleted {
            let own = self.known(node);
            own.place = Place::Gone(DeleteReason::Faded);
            own.old.clone_from(&gone);
        }
        if let Some((node, more)) = grows {
            self.known(&node).said.push(more);
        }
        if made.is_empty() && deleted.is_empty() {
            return;
        }
        self.m.runs.push(Past {
            act: self.m.act,
            n,
            run: run.to_string(),
            made,
            deleted,
            is_undone: false,
        });
    }

    fn reject(&mut self) {
        let Some(node) = self.one_of(|known| matches!(known.place, Place::Live | Place::Bench))
        else {
            return;
        };
        self.log.push(format!("reject {node}"));
        let place = self.m.known[&node].place;
        let at = if place == Place::Live {
            live(&node)
        } else {
            bench(&node)
        };
        let old = self.pc.files().node(&at);
        let before = self.pc.w().at();
        let is_cut = self.cut();
        let made = self
            .pc
            .takes_out(&format!("PA/{node}"), DeleteReason::UserRejected);
        if is_cut {
            self.pc.restart();
        } else {
            made.unwrap_or_else(|e| panic!("{e}: {:#?}", self.log));
        }
        if self.pc.w().at() == before {
            assert!(is_cut, "{:#?}", self.log);
            return;
        }
        let act = self.m.act;
        let own = self.known(&node);
        own.place = Place::Gone(DeleteReason::UserRejected);
        own.touched = act;
        own.old = Some(old);
    }

    fn touch(&mut self) {
        let Some(node) = self.one_of(|known| known.place == Place::Live) else {
            return;
        };
        let is_edit = self.rng.flag();
        self.log.push(format!("edit {is_edit} {node}"));
        if is_edit {
            self.pc.acts(Action::Edit, |t| edit(t, &live(&node)));
        } else {
            let pin = |file: &mut NodeFile| file.pinned = !file.pinned;
            self.pc.acts(Action::Pin, |t| t.edit(&live(&node), pin));
        }
        let act = self.m.act;
        let own = self.known(&node);
        own.is_users = true;
        own.touched = act;
    }

    fn restore(&mut self) {
        let Some(node) = self.one_of(|known| matches!(known.place, Place::Gone(_))) else {
            return;
        };
        let Some(old) = self.m.known[&node].old.clone() else {
            return;
        };
        self.log.push(format!("restore {node}"));
        self.pc
            .acts(Action::Restore, |t| restore(t, "PA", &node, old));
        let act = self.m.act;
        let own = self.known(&node);
        own.place = Place::Live;
        own.is_users = true;
        own.touched = act;
        let file = self.pc.files().node(&live(&node));
        let said = file.evidence.len();
        self.known(&node).said.truncate(said);
    }

    /// The words that nobody deleted.
    fn left(&self, said: &[Said]) -> Vec<Said> {
        let gone = |chat: &str| {
            let mut all = self.m.deleted.iter().chain(&self.m.retired);
            all.any(|one| one == chat)
        };
        let left = said.iter().filter(|one| !gone(one.chat.as_str()));
        left.cloned().collect()
    }

    fn undo(&mut self) {
        let now = self.m.day;
        let newest = self.m.runs.last().cloned();
        let shown = self.pc.preview();
        self.log.push(format!("undo {newest:?}"));
        let Some(newest) = newest else {
            let is_none = matches!(shown, Err(Refused::Because(DreamRefusal::NothingToUndo)));
            assert!(is_none, "{shown:?} {:#?}", self.log);
            return;
        };
        let refused = if now + 1 - newest.n > 7 {
            Some(DreamRefusal::TooOld)
        } else if newest.is_undone {
            Some(DreamRefusal::AlreadyUndone)
        } else {
            None
        };
        if let Some(why) = refused {
            let is_why = matches!(&shown, Err(Refused::Because(own)) if *own == why);
            assert!(is_why, "{why:?} {shown:?} {:#?}", self.log);
            return;
        }
        let is_there = |node: &String| {
            let own = &self.m.known[node];
            let is_there = matches!(own.place, Place::Live | Place::Bench);
            is_there && own.touched <= newest.act
        };
        let goes: Vec<String> = newest
            .made
            .iter()
            .filter(|n| is_there(n))
            .cloned()
            .collect();
        let comes = |node: &String| {
            let own = &self.m.known[node];
            let is_gone = own.place == Place::Gone(DeleteReason::Faded);
            is_gone && own.touched <= newest.act && !self.left(&own.said).is_empty()
        };
        let back: Vec<String> = newest
            .deleted
            .iter()
            .filter(|n| comes(n))
            .cloned()
            .collect();
        if goes.is_empty() && back.is_empty() {
            let is_none = matches!(shown, Err(Refused::Because(DreamRefusal::NothingToUndo)));
            let is_empty = matches!(&shown, Ok(all) if all.goes.is_empty() && all.back.is_empty());
            assert!(is_none || is_empty, "{shown:?} {:#?}", self.log);
            return;
        }
        let shown = shown.unwrap_or_else(|e| panic!("{e:?} {:#?}", self.log));
        let ids = |all: &[svapna_protocol::DreamUndone]| {
            let own = all.iter().map(|one| one.id.clone());
            own.filter(|id| self.m.known.contains_key(id))
                .collect::<BTreeSet<_>>()
        };
        let set = |all: &[String]| all.iter().cloned().collect::<BTreeSet<_>>();
        assert_eq!(shown.run, newest.run, "{:#?}", self.log);
        assert_eq!(ids(&shown.goes), set(&goes), "{:#?}", self.log);
        assert_eq!(ids(&shown.back), set(&back), "{:#?}", self.log);
        let files = self.pc.files();
        let before = self.pc.w().at();
        let is_cut = self.cut();
        let made = self.pc.undo();
        if is_cut {
            self.pc.restart();
        } else {
            made.unwrap_or_else(|e| panic!("{e:?}: {:#?}", self.log));
        }
        if self.pc.w().at() == before {
            assert!(is_cut, "{:#?}", self.log);
            return;
        }
        for node in goes {
            let old = [live(&node), bench(&node)];
            let old = old.iter().find(|at| files.0.contains_key(&full(at)));
            let old = files.node(old.expect("its file"));
            let own = self.known(&node);
            own.place = Place::Gone(DeleteReason::Undone);
            own.old = Some(old);
        }
        for node in back {
            let left = self.left(&self.m.known[&node].said);
            let own = self.known(&node);
            own.place = Place::Live;
            own.said = left;
        }
        self.m.runs.last_mut().expect("a run").is_undone = true;
    }

    fn accept(&mut self) {
        let is_held = |known: &Known| known.place == Place::Bench && known.held;
        let Some(node) = self.one_of(is_held) else {
            return;
        };
        self.log.push(format!("accept {node}"));
        let params = DreamAcceptParams {
            id: node.clone(),
            base: self.pc.w().at().to_string(),
        };
        let is_cut = self.cut();
        let made = self.pc.view(|view| view.accept(&params));
        if is_cut {
            self.pc.restart();
        } else {
            made.unwrap_or_else(|e| panic!("{e:?}: {:#?}", self.log));
        }
        let record = self.pc.record(&format!("PA/{node}")).expect("its record");
        // The ledger's line counts, also when a cut kept the record as it was.
        let is_known = self.pc.state().ledger.nodes[&id(&node)].accepted;
        let held = record["bench"]["held"] == true && !is_known;
        assert!(!held || is_cut, "{:#?}", self.log);
        self.known(&node).held = held;
    }

    /// A new candidate, or the user's no to one.
    fn candidate(&mut self) {
        let all: Vec<String> = self.m.open.keys().cloned().collect();
        if !all.is_empty() && self.rng.flag() {
            let node = self.rng.pick(&all).clone();
            self.log.push(format!("reject the candidate {node}"));
            let is_cut = self.cut();
            let made = self.pc.reject_candidate(&node);
            if is_cut {
                self.pc.restart();
            } else {
                assert!(matches!(made, Ok(Judged::Candidate(..))), "{made:?}");
            }
            let record = self.pc.record(&format!("PA/{node}")).expect("its record");
            if record["state"] == "rejectedByUser" {
                self.m.open.remove(&node);
                self.m.rejected.insert(node);
            } else {
                assert!(is_cut, "{:#?}", self.log);
            }
            return;
        }
        let said = self.some(3);
        if said.is_empty() {
            return;
        }
        let node = self.fresh_id("cx");
        self.log.push(format!("a candidate {node} {said:?}"));
        let claim = Claim::new(&node, "convention", "a claim", &said);
        self.pc.change(vec![claim.put("PA")]);
        self.m.open.insert(node, said.clone());
        let item = self.fresh_id("wx");
        let chat = said[0].chat.to_string();
        let own = waiting(&item, &format!("{} item", mark(&chat)), &said[0], None);
        self.pc.change(own);
        self.m.items.insert(item, chat);
    }

    fn delete_chat(&mut self) {
        if self.m.alive.len() < 2 {
            return;
        }
        let at = self.rng.below(self.m.alive.len());
        let chat = self.m.alive.remove(at);
        if self.rng.below(4) == 0 {
            self.log.push(format!("retention of {chat}"));
            let id = ChatId::parse(&chat).expect("a chat");
            self.pc.store.delete_chat(&id).expect("the retention");
            let known = self.pc.w().know_deleted(&self.pc.store);
            known.expect("the deleted chats");
            self.m.retired.push(chat);
            self.pc.clean();
            return;
        }
        let rests = |said: &[Said]| said.iter().any(|one| one.chat.as_str() == chat);
        let listed = self.of(|known| known.place == Place::Live && rests(&known.said));
        let id = ChatId::parse(&chat).expect("a chat");
        let shown = self.pc.view(|view| view.chat_deletes(&self.pc.store, &id));
        let shown = shown.unwrap_or_else(|e| panic!("{e:?}: {:#?}", self.log));
        let own: BTreeSet<_> = shown.memories.iter().map(|one| one.id.clone()).collect();
        let want: BTreeSet<_> = listed.iter().cloned().collect();
        assert_eq!(own, want, "{:#?}", self.log);
        let ticked: Vec<String> = listed.into_iter().filter(|_| self.rng.flag()).collect();
        let items = self.m.items.iter().filter(|(_, of)| **of == chat);
        let items: Vec<String> = items.map(|(item, _)| item.clone()).collect();
        let gone: Vec<String> = items.into_iter().filter(|_| self.rng.flag()).collect();
        self.log.push(format!("delete {chat} {ticked:?} {gone:?}"));
        let files = self.pc.files();
        let is_cut = self.cut();
        let memories: Vec<&str> = ticked.iter().map(String::as_str).collect();
        let taken: Vec<&str> = gone.iter().map(String::as_str).collect();
        let made = self.pc.delete_chat(&chat, &memories, &taken);
        made.unwrap_or_else(|e| panic!("{e:?}: {:#?}", self.log));
        self.pc.clean();
        if is_cut {
            self.pc.restart();
        }
        let act = self.m.act;
        for node in ticked {
            let old = files.node(&live(&node));
            let own = self.known(&node);
            own.place = Place::Gone(DeleteReason::UserDeleted);
            own.touched = act;
            own.old = Some(old);
        }
        for item in gone {
            self.m.items.remove(&item);
        }
        for (node, own) in &mut self.m.known {
            if own.place == Place::Bench && rests(&own.said) {
                own.old = Some(files.node(&bench(node)));
                let mut left = own.said.clone();
                left.retain(|one| one.chat.as_str() != chat);
                if left.is_empty() {
                    // The user can still restore it as it was.
                    own.place = Place::Gone(DeleteReason::Dropped);
                } else {
                    own.said = left;
                }
            }
        }
        for said in self.m.open.values_mut() {
            said.retain(|one| one.chat.as_str() != chat);
        }
        self.m.open.retain(|_, said| !said.is_empty());
        self.m.deleted.push(chat);
    }

    /// Memory, candidates, items and the ledger are as the model has them.
    fn check(&self) {
        let (pc, m, log) = (&self.pc, &self.m, &self.log);
        let files: Files = pc.files();
        for (node, known) in &m.known {
            let has = |at: &str| files.0.contains_key(&full(at));
            let places = [has(&live(node)), has(&bench(node)), has(&stone(node))];
            let want = match known.place {
                Place::Live => [true, false, false],
                Place::Bench => [false, true, false],
                Place::Gone(_) => [false, false, true],
            };
            assert_eq!(places, want, "{node}: {known:?} {log:#?}");
            if let Place::Gone(reason) = known.place {
                let record = files.view().record(&full(&stone(node)));
                let Some(Record::Tombstone(stone)) = record.expect("a file") else {
                    panic!("{node}: {log:#?}");
                };
                assert_eq!(stone.reason, [reason], "{node}: {log:#?}");
                continue;
            }
            let at = if known.place == Place::Live {
                live(node)
            } else {
                bench(node)
            };
            let hashes = |all: Vec<svapna_memory::Evidence>| {
                let all = all.into_iter().map(|one| one.hash.to_string());
                all.collect::<BTreeSet<_>>()
            };
            let want = known.said.iter().map(Said::evidence).collect();
            let own = hashes(files.node(&at).evidence);
            assert_eq!(own, hashes(want), "{node}: {log:#?}");
        }
        let state = pc.state();
        let ours = |start: &str, id: &str| id.starts_with(start);
        let records = state.candidates.values().flatten();
        let records = records.filter(|(id, _)| ours("cx", id.as_str()));
        let mut open = BTreeMap::new();
        let mut rejected = BTreeSet::new();
        for (id, item) in records {
            if item["state"] == "rejectedByUser" {
                rejected.insert(id.to_string());
            } else {
                let count = item["proofs"].as_array().map_or(0, Vec::len);
                open.insert(id.to_string(), count);
            }
        }
        let want: BTreeMap<_, _> = m
            .open
            .iter()
            .map(|(id, said)| (id.clone(), said.len()))
            .collect();
        assert_eq!(open, want, "{log:#?}");
        assert_eq!(rejected, m.rejected, "{log:#?}");
        let items = state.pending.values().flatten();
        let items = items.map(|(id, _)| id.to_string());
        let items: BTreeSet<_> = items.filter(|id| ours("wx", id)).collect();
        let want: BTreeSet<_> = m.items.keys().cloned().collect();
        assert_eq!(items, want, "{log:#?}");
        for (id, known) in &state.ledger.nodes {
            let Some(own) = m.known.get(id.as_str()) else {
                continue;
            };
            let bench = known.bench.as_ref().map(|bench| bench.state);
            if own.place == Place::Bench {
                assert_eq!(bench, Some(BenchState::Probation), "{id}: {log:#?}");
            }
        }
        let mut keys = pc.keys();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count, "a key is there twice: {log:#?}");
        assert!(!pc.w().purge_waits(), "{log:#?}");
        for chat in &m.deleted {
            let left = m.items.values().any(|of| of == chat);
            let mut found = pc.found(&mark(chat));
            found.retain(|name| !(left && name.starts_with("pending/")));
            assert_eq!(found, [""; 0], "{chat}: {log:#?}");
        }
    }
}

/// Every case from `first` on, four side by side; one that fails ends the others too.
fn random_days(first: u64, count: u64) {
    let next = AtomicU64::new(first);
    let run = || {
        loop {
            let case = next.fetch_add(1, Ordering::SeqCst);
            if case >= first + count {
                return;
            }
            let ends = Ends(&next);
            let mut days = Days::new(0x4800 + case);
            days.log.push(format!("case {case}"));
            for _ in 0..40 {
                days.step();
            }
            days.pc.restart();
            days.check();
            std::mem::forget(ends);
        }
    };
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(run);
        }
    });
}

struct Ends<'a>(&'a AtomicU64);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.store(u64::MAX / 2, Ordering::SeqCst);
    }
}

/// For the daily run.
#[test]
fn t48_random_days() {
    let given = std::env::var("SVAPNA_DAYS").ok();
    random_days(4, given.map_or(56, |text| text.parse().expect("a number")));
}

/// For every pull request, always the same ones.
#[test]
fn t48_a_few_random_days() {
    random_days(0, 4);
}

#[test]
fn t48_the_model_can_fail() {
    let mut days = Days::new(1);
    let said = typed(&chat_name(0), 1, "words");
    days.m.open.insert("cx000001".to_owned(), vec![said]);
    let check = std::panic::AssertUnwindSafe(|| days.check());
    assert!(std::panic::catch_unwind(check).is_err());
}
