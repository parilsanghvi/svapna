//! Random groups against a second, simple model of the rules (T-D5-11).

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::grouping::{Candidate, Learned, Library, Night, Proof, Standing};
use svapna_dream::reading::Observation;
use svapna_dream::{Change, State};
use svapna_memory::Scope;

use crate::lab::{node_id, pa};
use crate::rig::*;
use crate::say::*;

const STATES: usize = 120;
const NIGHT: usize = 9;

/// Numbers that are the same on every run (a linear congruential generator).
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = usize::try_from(self.0 >> 33).expect("31 bits");
        high % below
    }

    fn pick<'a>(&mut self, all: &'a [&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }

    /// A source of one of 40 tasks; no two are of the same minute.
    fn source(&mut self, minute: &mut usize) -> String {
        *minute += 1;
        let (hour, min) = (*minute / 60 % 24, *minute % 60);
        let task = 1 + self.roll(40);
        let day = self.roll(NIGHT);
        let origin = self.pick(&["typed", "typed", "typed", "reply", "pasted", "agent"]);
        let hint = self.pick(&["", "", " +rule", " +corrects", " +everywhere"]);
        format!("TK{task} m{minute} d{day} @{hour:02}:{min:02} {origin}{hint}")
    }
}

/// Whether a source can count for a preference (SO5).
fn can_count(proof: &Proof) -> bool {
    let brief = brief(proof);
    brief.contains(" typed") || brief.contains(" reply")
}

fn tasks_that_count(proofs: &[Proof]) -> BTreeSet<String> {
    let all = proofs.iter().filter(|proof| can_count(proof));
    all.map(task_of).collect()
}

/// What a known thing is, for the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Live,
    UsersLive,
    Benched,
    UsersBenched,
    Candidate,
    Rejected,
}

#[derive(Debug)]
struct Known {
    name: String,
    id: String,
    rank: Rank,
    /// Its age: the lower, the older.
    age: usize,
    tasks: BTreeSet<String>,
    /// Those of them that can count.
    counted: BTreeSet<String>,
}

struct Case {
    state: State,
    library: Library,
    known: Vec<Known>,
    read: Vec<Observation>,
    groups: Vec<Vec<String>>,
    pairs: Vec<[String; 2]>,
}

fn task_of(proof: &Proof) -> String {
    let brief = brief(proof);
    brief.split(' ').next().expect("a task").to_owned()
}

fn tasks_of(proofs: &[Proof]) -> BTreeSet<String> {
    proofs.iter().map(task_of).collect()
}

/// The places of the typed ones, without their hints.
fn typed(proofs: &[Proof]) -> BTreeSet<String> {
    let all = proofs.iter().map(brief);
    all.filter_map(|proof| Some(proof.split_once(" typed")?.0.to_owned()))
        .collect()
}

fn case(dice: &mut Dice) -> Case {
    let mut minute = 0;
    let (mut state, mut library, mut known) = (State::default(), Library::default(), Vec::new());
    for n in 0..dice.roll(41) {
        let id = format!("c{n:07}");
        let kind = dice.roll(8);
        // What the user rejected is from day 0 and older than the rest, a candidate from that day's end; a later one has cases of its own.
        let age = match kind {
            4 => 1_439,
            7 => 1 + n,
            _ => 1_440 + dice.roll(100) * 60 + n,
        };
        let clock = format!("{:02}:{:02}", age / 60 % 24, age % 60);
        let day = age / 1_440;
        let name = format!("Known {n}");
        let (rank, name, tasks, counted) = if kind < 5 {
            let sources = (0..=dice.roll(3)).map(|_| dice.source(&mut minute));
            let mut own = BTreeMap::new();
            for source in sources {
                own.entry(said(&source).task).or_insert(source);
            }
            let sources: Vec<String> = own.into_values().collect();
            let mut one = cand(&id, &SHORT, &sources.join("; "));
            one.claim = Some(name.clone());
            one.made = at(day, &clock);
            one.compared.clone_from(&one.made);
            if kind == 3 {
                one = judged(one, "reject", "too_broad", NIGHT - 1);
            }
            let (rank, stored) = if kind == 4 {
                (Rank::Rejected, turned_down(&one, day))
            } else {
                (Rank::Candidate, put(&one))
            };
            let Change::Put { id, item, .. } = stored else {
                panic!("a put");
            };
            state.candidates.entry(pa()).or_default().insert(id, item);
            let counted = tasks_that_count(&one.proofs);
            (rank, name, tasks_of(&one.proofs), counted)
        } else {
            let mut memory = Learned {
                title: name.clone(),
                summary: "S".to_owned(),
                created: stamp(day, &clock),
                ..live(&id, &SHORT)
            };
            memory.benched = dice.roll(2) == 0;
            if dice.roll(3) == 0 {
                memory = of_user(memory);
            }
            let rank = match (memory.scope == Scope::User, memory.benched) {
                _ if kind == 7 => Rank::Rejected,
                (false, false) => Rank::Live,
                (true, false) => Rank::UsersLive,
                (false, true) => Rank::Benched,
                (true, true) => Rank::UsersBenched,
            };
            if kind == 7 {
                let mut no = rejection(&id, &SHORT, day, &clock);
                (no.title, no.summary) = (memory.title, memory.summary);
                library.rejected.push(no);
            } else {
                library.learned.push(memory);
            }
            (rank, format!("{name}: S"), BTreeSet::new(), BTreeSet::new())
        };
        known.push(Known {
            name,
            id,
            rank,
            age,
            tasks,
            counted,
        });
    }
    let read = (0..=dice.roll(60)).map(|n| {
        let count = 1 + dice.roll(2);
        let sources = (0..count).map(|_| dice.source(&mut minute));
        let sources: Vec<String> = sources.collect();
        claims(&format!("New {n}"), &sources.join("; "))
    });
    let read: Vec<Observation> = read.collect();
    let mut groups: Vec<Vec<String>> = Vec::new();
    for one in &read {
        let name = one.claim.clone().expect("a claim");
        let at = dice.roll(groups.len() + 1);
        if at == groups.len() || dice.roll(3) == 0 {
            groups.push(vec![name]);
        } else {
            groups[at].push(name);
        }
    }
    let (mut pairs, news) = (Vec::new(), read.len());
    for one in &known {
        match dice.roll(4) {
            0 | 1 => {
                let at = dice.roll(groups.len());
                groups[at].push(one.name.clone());
            }
            2 if one.rank < Rank::Candidate => {
                pairs.push([format!("New {}", dice.roll(news)), one.name.clone()]);
            }
            _ => {}
        }
    }
    Case {
        state,
        library,
        known,
        read,
        groups,
        pairs,
    }
}

/// One thing wrong with the groups.
fn broken(dice: &mut Dice, case: &Case) -> A {
    let (mut groups, mut pairs) = (case.groups.clone(), case.pairs.clone());
    match dice.roll(4) {
        0 => {
            groups[0].remove(0);
        }
        1 => groups.push(vec![groups[0][0].clone()]),
        2 => {
            let twice = groups[0][0].clone();
            groups[0].push(twice);
        }
        _ => pairs.push([groups[0][0].clone(), groups[0][0].clone()]),
    }
    groups.retain(|group| !group.is_empty());
    A::Wrong(groups, pairs)
}

/// What a group leads to: the tasks that a memory or a candidate has, and the rejection that marks it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Memory(String, BTreeSet<String>),
    Candidate(String, BTreeSet<String>, Option<String>),
    New(String, BTreeSet<String>, Option<String>),
}

/// The sources that an observation of this file was made from.
fn said_in(one: &Observation) -> Vec<Proof> {
    let sources = one.id.splitn(3, ' ').nth(2).expect("its sources");
    list(sources).iter().map(|one| one.proof(&SHORT)).collect()
}

fn model(case: &Case) -> (BTreeSet<End>, BTreeSet<String>) {
    let (mut ends, mut gone) = (BTreeSet::new(), BTreeSet::new());
    for group in &case.groups {
        let known = case.known.iter().filter(|one| group.contains(&one.name));
        let known: Vec<&Known> = known.collect();
        let new: Vec<(String, Vec<Proof>)> = case
            .read
            .iter()
            .filter_map(|one| {
                let name = one.claim.clone().expect("a claim");
                group.contains(&name).then(|| (name, said_in(one)))
            })
            .collect();
        let mut tasks: BTreeSet<String> = new
            .iter()
            .flat_map(|(_, proofs)| tasks_of(proofs))
            .collect();
        let theirs = known.iter().filter(|one| one.rank == Rank::Candidate);
        tasks.extend(theirs.clone().flat_map(|one| one.tasks.clone()));
        let own = new.iter();
        let mut counted: BTreeSet<String> = own
            .flat_map(|(_, proofs)| tasks_that_count(proofs))
            .collect();
        counted.extend(theirs.clone().flat_map(|one| one.counted.clone()));
        let rejections = known.iter().filter(|one| one.rank == Rank::Rejected);
        // Of two candidates rejected on one day, the first is named.
        let before = rejections.rev().max_by_key(|one| one.age);
        let before = before.map(|one| one.id.clone());
        let winners = known.iter().filter(|one| one.rank != Rank::Rejected);
        let winner = winners.min_by_key(|one| (one.rank, one.age));
        let winner = winner.map(|one| (one.rank, one.id.clone()));
        let kept = winner.as_ref().map(|(_, id)| id.clone());
        gone.extend(
            theirs
                .map(|one| one.id.clone())
                .filter(|id| kept.as_ref() != Some(id)),
        );
        ends.insert(match winner {
            Some((Rank::Candidate, id)) => End::Candidate(id, tasks, before),
            // What can't count is on the ledger only (N2).
            Some(_) if counted.is_empty() => continue,
            Some((_, id)) => End::Memory(id, counted),
            None => {
                let first = new.iter().min_by_key(|(_, proofs)| {
                    let own = |is_typed: bool| {
                        let own = proofs.iter();
                        let own = own.filter(|one| !is_typed || brief(one).contains(" typed"));
                        own.map(|one| one.sent.clone()).min()
                    };
                    let oldest = own(true);
                    (oldest.is_none(), oldest.or_else(|| own(false)))
                });
                End::New(first.expect("a new one").0.clone(), tasks, before)
            }
        });
    }
    (ends, gone)
}

fn ends_of(night: &Night, case: &Case) -> (BTreeSet<End>, BTreeSet<String>) {
    let grouped = &night.grouped;
    let mut ends = BTreeSet::new();
    for ((_, id, _), proofs) in &grouped.evidence {
        ends.insert(End::Memory(id.to_string(), tasks_of(proofs)));
    }
    for (id, one) in &grouped.candidates {
        let tasks = tasks_of(&one.proofs);
        assert_eq!(
            tasks.len(),
            one.proofs.len(),
            "counted twice: {}",
            line_of(one)
        );
        let before = one.rejected_before.as_ref().map(|one| one.id.to_string());
        let id = id.to_string();
        let is_known = case.known.iter().any(|known| known.id == id);
        ends.insert(if is_known {
            assert_eq!(one.state, stays(one), "{}", line_of(one));
            End::Candidate(id, tasks, before)
        } else {
            End::New(one.claim.clone().expect("a claim"), tasks, before)
        });
    }
    let gone = grouped.gone.keys().map(ToString::to_string).collect();
    (ends, gone)
}

/// A refused one with news is open again (CA4).
fn stays(one: &Candidate) -> Standing {
    if one.has_news() {
        Standing::Open
    } else {
        Standing::Refused
    }
}

/// What a new one contradicts gets nothing from its group, and is told what the user typed.
fn check_pair(night: &Night, case: &Case, [new, memory]: &[String; 2]) {
    let known = |name: &String| case.known.iter().find(|one| one.name == *name);
    let id = node_id(&known(memory).expect("a memory").id);
    let mut evidence = night.grouped.evidence.keys();
    assert!(!evidence.any(|(_, node, _)| *node == id), "{memory}");
    let group = case.groups.iter().find(|group| group.contains(new));
    let group = group.expect("a group");
    let own = case.read.iter();
    let own = own.filter(|one| {
        one.claim
            .as_ref()
            .is_some_and(|claim| group.contains(claim))
    });
    let words = typed(&own.flat_map(said_in).collect::<Vec<_>>());
    let is_candidate = !group
        .iter()
        .filter_map(known)
        .any(|one| one.rank < Rank::Candidate);
    let told = night
        .grouped
        .conflicts
        .iter()
        .filter(|one| one.memory == id);
    let told: Vec<BTreeSet<String>> = told.map(|one| typed(&one.proofs)).collect();
    if is_candidate && !words.is_empty() {
        assert!(told.contains(&words), "{new} against {memory}: {told:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t11_random_groups() {
    let mut rig = Rig::new("d5t11");
    let mut dice = Dice(20_261_226);
    let mut run = rig.begin(&at(NIGHT, "22:05"));
    for n in 0..STATES {
        if n % 100 == 99 {
            run.drop_run(svapna_dream::EndReason::Cancelled)
                .expect("drop");
            drop(run);
            run = rig.begin(&at(NIGHT, "22:05"));
        }
        let case = case(&mut dice);
        rig.library = case.library.clone();
        if dice.roll(2) == 0 {
            rig.sc.answer([broken(&mut dice, &case), A::bad()]);
            let (night, stop) = rig.group(&run, &case.state, &case.read, NIGHT).await;
            assert_eq!(stop, None, "state {n}");
            assert_eq!(rig.sc.take().len(), 2, "state {n}");
            assert_eq!(night.grouped, Night::default().grouped, "state {n}");
            let changes = night.changes(&case.state);
            assert_eq!(changes.len(), case.read.len(), "state {n}");
            let is_kept = |change: &Change| matches!(change, Change::Put { item, .. } if item["state"] == "ungrouped");
            assert!(changes.iter().all(is_kept), "state {n}");
            continue;
        }
        rig.sc
            .answer([A::Named(case.groups.clone(), case.pairs.clone())]);
        let (night, stop) = rig.group(&run, &case.state, &case.read, NIGHT).await;
        assert_eq!((stop, rig.sc.take().len()), (None, 1), "state {n}");
        assert_eq!(ends_of(&night, &case), model(&case), "state {n}");
        for pair in &case.pairs {
            check_pair(&night, &case, pair);
        }
        let (again, _) = rig.group(&run, &case.state, &case.read, NIGHT).await;
        assert_eq!(rig.sc.take().len(), 0, "state {n}: it has its answer");
        assert_eq!(again, night, "state {n}");
    }
    drop(run);
}
