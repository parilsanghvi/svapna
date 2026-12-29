//! Which preferences and habits of the projects are compared tonight, and which two become one (V2.5 D5 US1 to US3).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Evidence, NodeFile, NodeId, Scope, Source};
use svapna_store::{ChatId, ProjectId, parse_rfc3339};

use super::both::{Half, Said, Shared, one_for_both};
use super::compare::{Compared, Trait, compare, shown};
use crate::DreamError;
use crate::bench::{evidence, kind_of};
use crate::caller::{Caller, Stop};
use crate::change::{Change, Event, Origin, Pair};
use crate::debate::{Came, Reach};
use crate::evening::{Evening, Found};
use crate::grouping::{Accepted, Candidate, Night, Side, Standing, Texts, digest, word};
use crate::labels::day_of;
use crate::numbers::{AFTER_REJECTION, TYPED_AFTER_REJECTION};
use crate::reading::{Kind, item_id};
use crate::state::Paired;
use crate::writer::{Decision, approved_hash, kept};

/// A memory of the user's that stands for two projects' own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its id.
    pub id: NodeId,
    /// What it is about.
    pub kind: Kind,
    /// Its texts, and whether only the user can let it go live.
    pub shared: Shared,
    /// The two, the smaller id first.
    pub sides: [Side; 2],
    /// The hash of what both say.
    pub texts: String,
    /// The last typed evidence of each.
    pub evidence: Vec<Evidence>,
    /// The memories among the two.
    pub matched: BTreeSet<NodeId>,
}

impl Made {
    fn of((id, shared): (NodeId, Shared), halves: [(&NodeId, &Known); 2], texts: String) -> Self {
        let last = halves.iter().filter_map(|(_, half)| half.evidence.last());
        let matched = halves.iter().filter(|(_, half)| half.is_memory);
        Self {
            id,
            kind: halves[0].1.kind,
            shared,
            evidence: last.cloned().collect(),
            matched: matched.map(|(id, _)| (*id).clone()).collect(),
            sides: halves.map(|(id, half)| Side {
                project: half.project.clone(),
                id: id.clone(),
            }),
            texts,
        }
    }
}

/// What the two said that a decision's memory was made of, with its id; none for any other decision.
pub(crate) fn made_of_two(decision: &Decision) -> Option<(&str, &NodeId)> {
    decision.own.iter().find_map(|change| match change {
        Change::Event {
            event:
                Event::Paired {
                    texts,
                    came: Pair::Made(id),
                    ..
                },
            ..
        } => Some((&**texts, id)),
        _ => None,
    })
}

/// What one project shows of the user, a memory or a candidate.
struct Known {
    project: ProjectId,
    kind: Kind,
    /// Its texts; none for a candidate that no debate accepted.
    texts: Option<Texts>,
    line: String,
    made: String,
    chats: Vec<ChatId>,
    typed: Vec<String>,
    evidence: Vec<Evidence>,
    held: bool,
    is_memory: bool,
    /// Whether the comparison shows it.
    is_listed: bool,
    mark: String,
}

impl Known {
    /// What it says now, with what it is.
    fn parts(&self) -> [&str; 5] {
        let texts = self
            .texts
            .as_ref()
            .map_or([&*self.line, "", "", ""], Texts::each);
        [word(self.kind), texts[0], texts[1], texts[2], texts[3]]
    }
}

type Halves = BTreeMap<NodeId, Known>;

fn texts_of(one: &Known, other: &Known) -> String {
    digest(one.parts().into_iter().chain(other.parts()))
}

impl Evening<'_> {
    /// X: the one comparison of a night, when a project has something new (US2).
    pub(crate) async fn compare(
        &self,
        caller: &mut Caller<'_>,
        night: &Night,
        found: &mut Found,
    ) -> Result<Option<Stop>, DreamError> {
        let halves = self.halves(night);
        let behind = self.behind(&halves, found);
        let listed = halves.iter();
        let listed = listed.filter(|(id, half)| half.is_listed && !behind.contains(*id));
        let all = listed.map(|(id, half)| Trait {
            id: id.clone(),
            project: half.project.clone(),
            kind: half.kind,
            text: half.line.clone(),
            made: half.made.clone(),
            chats: half.chats.clone(),
            mark: half.mark.clone(),
        });
        let shown = shown(all.collect(), self.values);
        let marks = shown.iter().map(|one| &*one.mark);
        let what = digest(["x"].into_iter().chain(marks));
        if self.is_given_up(&what) {
            return Ok(None);
        }
        let (pairs, marks) = match compare(caller, &shown, &self.state.ledger.compared).await? {
            Compared::Pairs(pairs, marks) => (pairs, marks),
            Compared::Failed => {
                found.note_asked(&what, self.day);
                return Ok(None);
            }
            Compared::Nothing => return Ok(None),
            Compared::Stop(stop) => return Ok(Some(stop)),
        };
        found.events.push(Change::of(Event::Compared {
            day: self.day.clone(),
            shown: marks,
        }));
        for [one, other] in pairs {
            let known = self.state.ledger.pairs.get(&format!("{one}:{other}"));
            let (Some(a), Some(b)) = (halves.get(&one), halves.get(&other)) else {
                continue;
            };
            let texts = texts_of(a, b);
            let is_new = known
                .is_none_or(|known| matches!(known.came, Pair::Made(_)) && known.texts != texts);
            if is_new {
                let came = Pair::Waits;
                found.events.push(Change::of(Event::Paired {
                    one,
                    other,
                    texts,
                    came,
                }));
            }
        }
        Ok(None)
    }

    /// The candidates that a pair makes worth a debate (US2, N6).
    pub(crate) fn paired(&self, night: &Night, found: &Found) -> BTreeSet<NodeId> {
        let halves = self.halves(night);
        let mut paired = BTreeSet::new();
        for (one, other, _) in self.due(&halves, found) {
            for (own, other) in [(&one, &other), (&other, &one)] {
                let (Some(half), Some(other)) = (halves.get(own), halves.get(other)) else {
                    continue;
                };
                if half.texts.is_none() && other.is_listed {
                    paired.insert(own.clone());
                }
            }
        }
        paired
    }

    /// O: one text for each pair whose two sides are both accepted (US3).
    pub(crate) async fn share(
        &self,
        caller: &mut Caller<'_>,
        night: &Night,
        found: &mut Found,
    ) -> Result<Option<Stop>, DreamError> {
        let halves = self.halves(night);
        for (one, other, texts) in self.due(&halves, found) {
            // An earlier pair of tonight may stand for one of the two by now.
            let behind = self.behind(&halves, found);
            if behind.contains(&one) || behind.contains(&other) {
                continue;
            }
            let (Some(a), Some(b)) = (halves.get(&one), halves.get(&other)) else {
                continue;
            };
            let what = digest(["o", one.as_str(), other.as_str(), &*texts]);
            let is_accepted = a.texts.is_some() && b.texts.is_some() && a.kind == b.kind;
            if !is_accepted || self.is_given_up(&what) || !self.is_said_again(night, [&one, &other])
            {
                continue;
            }
            let typed =
                [a, b].map(|half| half.typed.iter().map(|text| &**text).collect::<Vec<_>>());
            let (Some(first), Some(second)) = (&a.texts, &b.texts) else {
                continue;
            };
            let asked = [
                Half {
                    id: &one,
                    texts: first,
                    typed: &typed[0],
                    held: a.held,
                    chats: &a.chats,
                },
                Half {
                    id: &other,
                    texts: second,
                    typed: &typed[1],
                    held: b.held,
                    chats: &b.chats,
                },
            ];
            let shared = match one_for_both(caller, asked, self.values).await? {
                Said::Yes(shared) => shared,
                Said::No => {
                    let came = Pair::No;
                    found.events.push(Change::of(Event::Paired {
                        one,
                        other,
                        texts,
                        came,
                    }));
                    continue;
                }
                Said::Failed => {
                    found.note_asked(&what, self.day);
                    continue;
                }
                Said::NoRoom => return Ok(None),
                Said::Stop(stop) => return Ok(Some(stop)),
            };
            // One that can't be written for three nights isn't asked about for ever.
            found.note_asked(&what, self.day);
            let seed = format!("u:{one}:{other}:{texts}");
            let in_use = |id: &NodeId| self.is_in_use(night, id);
            if let Some(id) = item_id(&seed, in_use) {
                let made = Made::of((id, shared), [(&one, a), (&other, b)], texts);
                found.made.push(made);
            }
        }
        Ok(None)
    }

    /// The memories of the user's that an earlier night couldn't write, while both sides still say the same (D3 WR12).
    pub(crate) fn make_again(&self, night: &Night, found: &mut Found) {
        let (waiting, _) = kept(self.state);
        let mut texts_kept: BTreeMap<String, (NodeId, Shared)> = BTreeMap::new();
        for decision in waiting {
            let Some((texts, id)) = made_of_two(&decision) else {
                continue;
            };
            let record = decision.own.iter().find_map(|change| match change {
                Change::Put { id: of, item, .. } if of == id => Candidate::read(of, item)?.text,
                _ => None,
            });
            if let Some(Accepted {
                texts: all, held, ..
            }) = record
            {
                let shared = Shared { texts: all, held };
                texts_kept.insert(texts.to_owned(), (id.clone(), shared));
            }
        }
        if texts_kept.is_empty() {
            return;
        }
        let halves = self.halves(night);
        for (one, other, texts) in self.due(&halves, found) {
            let (Some(a), Some(b)) = (halves.get(&one), halves.get(&other)) else {
                continue;
            };
            if self.is_said_again(night, [&one, &other])
                && let Some(kept) = texts_kept.remove(&texts)
            {
                let made = Made::of(kept, [(&one, a), (&other, b)], texts);
                found.made.push(made);
            }
        }
    }

    /// The pairs nobody has decided on for what both say now, tonight's too.
    fn due(&self, halves: &Halves, found: &Found) -> Vec<(NodeId, NodeId, String)> {
        let mut pairs = self.state.ledger.pairs.clone();
        for change in &found.events {
            if let Change::Event { event, .. } = change
                && let Event::Paired {
                    one,
                    other,
                    texts,
                    came,
                } = event
            {
                let (one, other) = (one.clone(), other.clone());
                let key = format!("{one}:{other}");
                let (texts, came) = (texts.clone(), came.clone());
                pairs.insert(
                    key,
                    Paired {
                        one,
                        other,
                        texts,
                        came,
                    },
                );
            }
        }
        let behind = self.behind(halves, found);
        let due = pairs.into_values().filter_map(|pair| {
            let Paired {
                one,
                other,
                texts: decided,
                came,
            } = pair;
            if behind.contains(&one) || behind.contains(&other) {
                return None;
            }
            let texts = texts_of(halves.get(&one)?, halves.get(&other)?);
            let is_due = match came {
                Pair::Waits => true,
                Pair::No => decided != texts,
                Pair::Made(_) => false,
            };
            is_due.then_some((one, other, texts))
        });
        due.collect()
    }

    /// The memories and candidates that a memory of the user's stands for, and those whose one the user rejected while they still say the same (N16, N17).
    fn behind(&self, halves: &Halves, found: &Found) -> BTreeSet<NodeId> {
        let mut behind = BTreeSet::new();
        for pair in self.state.ledger.pairs.values() {
            let Pair::Made(made) = &pair.came else {
                continue;
            };
            let is_there = self.shelf.live(&Scope::User, made).is_some()
                || self.shelf.benched().any(|(_, node)| node.id == *made);
            let both = (halves.get(&pair.one), halves.get(&pair.other));
            let says_the_same = || match both {
                (Some(one), Some(other)) => texts_of(one, other) == pair.texts,
                _ => true,
            };
            if is_there || (self.rejected_at(made).is_some() && says_the_same()) {
                behind.extend([pair.one.clone(), pair.other.clone()]);
            }
        }
        for made in &found.made {
            behind.extend(made.sides.iter().map(|side| side.id.clone()));
        }
        let outcomes = found.debated.outcomes.iter();
        let users = outcomes.filter(|(_, outcome)| {
            matches!(&outcome.came, Came::Ready(ready) if ready.reach == Reach::User)
        });
        behind.extend(users.map(|(id, _)| id.clone()));
        behind
    }

    fn rejected_at(&self, id: &NodeId) -> Option<&str> {
        let mut rejected = self.library.rejected.iter();
        rejected.find(|one| one.id == *id).map(|one| &*one.at)
    }

    /// SO6 over both projects, when the user rejected a memory that stood for one of the two (N17).
    fn is_said_again(&self, night: &Night, both: [&NodeId; 2]) -> bool {
        let made = self.state.ledger.made.values().filter_map(|pair| {
            let is_near = both.contains(&&pair.one) || both.contains(&&pair.other);
            match &pair.came {
                Pair::Made(made) if is_near => self.rejected_at(made),
                _ => None,
            }
        });
        let Some(at) = made.max() else {
            return true;
        };
        let day = parse_rfc3339(at).and_then(|at| day_of(self.clock, at));
        let mut sources: BTreeMap<(String, String), bool> = BTreeMap::new();
        for id in both {
            if let Some(candidate) = night.one(self.state, id)
                && candidate.state == Standing::Open
            {
                let after = candidate.counted().filter(|proof| {
                    let said = proof.first.as_ref().or(proof.sent.as_ref());
                    said.is_some_and(|said| **said > *at)
                });
                for proof in after {
                    let is_typed = proof.origin == Origin::Typed;
                    sources.insert((id.to_string(), proof.by()), is_typed);
                }
                continue;
            }
            let known = self.state.ledger.nodes.get(id);
            let known = known.into_iter().flat_map(|node| &node.sources);
            let after = known.filter(|one| day.as_ref().is_some_and(|day| one.day > *day));
            for one in after {
                let place = || format!("{}:{}", one.chat, one.message);
                let by = one.task.clone().unwrap_or_else(place);
                let is_typed = one.origin == Origin::Typed;
                *sources.entry((id.to_string(), by)).or_default() |= is_typed;
            }
        }
        let typed = sources.values().filter(|is_typed| **is_typed).count();
        sources.len() >= AFTER_REJECTION && typed >= TYPED_AFTER_REJECTION
    }

    fn is_in_use(&self, night: &Night, id: &NodeId) -> bool {
        let is_buried = self.library.rejected.iter().any(|one| one.id == *id);
        let is_known = self.state.ledger.nodes.contains_key(id);
        is_buried || is_known || self.shelf.has(id) || night.one(self.state, id).is_some()
    }

    /// Everything of the projects that could stand in a pair.
    fn halves(&self, night: &Night) -> Halves {
        let mut halves = Halves::new();
        let live = self.shelf.all_live().chain(self.shelf.benched());
        for (scope, node) in live {
            if let Scope::Project(project) = scope
                && let Some(half) = self.of_memory(night, project, node)
            {
                halves.insert(node.id.clone(), half);
            }
        }
        for candidate in night.every(self.state) {
            if candidate.state == Standing::Open
                && let Some(half) = self.of_candidate(&candidate)
            {
                halves.insert(candidate.id.clone(), half);
            }
        }
        halves
    }

    /// A memory with typed evidence; the others have nothing that could stand in the user's memory.
    fn of_memory(&self, night: &Night, project: &ProjectId, node: &NodeFile) -> Option<Known> {
        let kind = kind_of(node.kind).filter(|kind| is_of_user(*kind))?;
        let own = node.evidence.iter();
        let own = own.filter(|item| item.source == Source::UserTyped && item.project == *project);
        let mut evidence: Vec<Evidence> = own.cloned().collect();
        evidence.sort_by(|a, b| a.date.cmp(&b.date));
        if evidence.is_empty() {
            return None;
        }
        let known = self.state.ledger.nodes.get(&node.id);
        let is_as_approved = known.is_some_and(|known| known.approved == Some(approved_hash(node)));
        let sources = known.into_iter().flat_map(|known| &known.sources);
        let mut chats: Vec<ChatId> = sources.map(|source| source.chat.clone()).collect();
        chats.sort_by_key(ToString::to_string);
        chats.dedup();
        let record = night.one(self.state, &node.id);
        let bench = record.as_ref().and_then(|record| record.bench.as_ref());
        let texts = Texts::of(node);
        let mark = if is_as_approved {
            node.id.to_string()
        } else {
            digest([node.id.as_str()].into_iter().chain(texts.each()))
        };
        Some(Known {
            project: project.clone(),
            kind,
            line: format!("{}: {}", node.title, node.summary),
            made: node.created.as_str().to_owned(),
            chats,
            typed: evidence.iter().map(|item| item.snippet.clone()).collect(),
            evidence,
            held: bench.is_some_and(|bench| bench.held),
            is_memory: true,
            is_listed: true,
            mark,
            texts: Some(texts),
        })
    }

    fn of_candidate(&self, candidate: &Candidate) -> Option<Known> {
        let accepted = candidate.text.as_ref();
        let kind = accepted.map_or(candidate.kind, |accepted| accepted.kind);
        is_of_user(kind).then_some(())?;
        let typed = candidate.proofs.iter().filter(|one| one.is_typed_word());
        let typed: Vec<_> = typed.cloned().collect();
        let evidence = evidence(&candidate.project, &typed, kind, self.values);
        if evidence.is_empty() {
            return None;
        }
        let words = typed.iter().filter_map(|one| one.words.as_ref());
        let words = words.flat_map(|words| words.snippet.texts());
        // One that has to show again first is no partner for anything.
        let is_listed = accepted.is_some() || candidate.debated.is_none() || candidate.has_news();
        Some(Known {
            project: candidate.project.clone(),
            kind,
            line: accepted.map_or_else(
                || candidate.claim.clone().unwrap_or_default(),
                |accepted| format!("{}: {}", accepted.texts.title, accepted.texts.summary),
            ),
            made: candidate.made.clone(),
            chats: candidate.chats(),
            typed: words.map(ToOwned::to_owned).collect(),
            evidence,
            held: accepted.is_some_and(|accepted| accepted.held),
            is_memory: false,
            is_listed: is_listed && !candidate.unseen,
            mark: candidate.id.to_string(),
            texts: accepted.map(|accepted| accepted.texts.clone()),
        })
    }
}

/// Only what is about the user can be true in every project.
const fn is_of_user(kind: Kind) -> bool {
    matches!(kind, Kind::Preference | Kind::Behavior)
}
