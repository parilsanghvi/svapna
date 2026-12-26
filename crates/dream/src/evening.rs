//! What the steps between the grouping and the commit work with, and what they find out (V2.5 D5 DB5, BE, US, CF).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::{Date, NodeId, RedactionValues, Scope};
use svapna_store::{Clock, ProjectId};

use crate::across::Made;
use crate::caller::{Caller, Stop};
use crate::change::{Change, Event};
use crate::debate::{Debated, Debating, Turn};
use crate::error::DreamError;
use crate::grouping::{Candidate, Library, Night, Proof, Texts};
use crate::labels::day_of;
use crate::numbers::NIGHTS;
use crate::state::{Days, State};
use crate::writer::Shelf;

/// The active days that were over when the run began, by the PC's calendar (BE2).
#[must_use]
pub fn ended_days(
    days: &BTreeMap<ProjectId, Days>,
    clock: &dyn Clock,
    began: SystemTime,
) -> BTreeMap<ProjectId, Days> {
    let today = day_of(clock, began);
    let is_over = |day: &&Date| today.as_ref().is_some_and(|today| *day < today);
    let days = days.iter().map(|(project, days)| {
        let over = days.0.iter().filter(is_over).cloned().collect();
        (project.clone(), Days(over))
    });
    days.collect()
}

/// What they work with.
#[derive(Clone, Copy)]
pub struct Evening<'a> {
    /// The calendar.
    pub clock: &'a (dyn Clock + 'a),
    /// The day on which the run's night began.
    pub day: &'a Date,
    /// What dreams remember.
    pub state: &'a State,
    /// The days each project was worked on, tonight's included.
    pub days: &'a BTreeMap<ProjectId, Days>,
    /// Those that were over when the run began, which is what a wait counts (BE2).
    pub ended: &'a BTreeMap<ProjectId, Days>,
    /// Memory as the grouping saw it.
    pub library: &'a Library,
    /// The same, file by file.
    pub shelf: &'a Shelf,
    /// Where words of the user still wait to be read, and from which day on (BE3).
    pub unheard: &'a [(Option<ProjectId>, Option<Date>)],
    /// A project's name.
    pub name: &'a (dyn Fn(&ProjectId) -> String + Send + Sync),
    /// The values that may go nowhere.
    pub values: &'a RedactionValues,
}

/// Why a memory on the bench goes without having been live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// The user said otherwise, or nobody could tell twice (BE4).
    Contradicted,
    /// The user rejected the same thing in another place (GR8).
    Rejected,
}

/// What the calls after the grouping lead to; what they say of a candidate is in the grouping's night.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// What came of the debates.
    pub debated: Debated,
    /// The lines that count whatever happens to memory.
    pub events: Vec<Change>,
    /// The memories on the bench that go.
    pub dropped: BTreeMap<NodeId, Dropped>,
    /// The memories of the user that stand for two projects' own.
    pub made: Vec<Made>,
}

impl Found {
    /// Notes that a question led to nothing tonight.
    pub(crate) fn note_asked(&mut self, what: &str, day: &Date) {
        self.events.push(Change::of(Event::Asked {
            what: what.to_owned(),
            day: day.clone(),
        }));
    }
}

impl Evening<'_> {
    /// Every call after the grouping, in the order the budget should reach them (DB5); with why it ended early, if it did.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn hold(
        &self,
        caller: &mut Caller<'_>,
        night: &mut Night,
    ) -> Result<(Found, Option<Stop>), DreamError> {
        let mut found = Found::default();
        self.oppose(night, &mut found);
        self.make_again(night, &mut found);
        if let Some(stop) = self.compare(caller, night, &mut found).await? {
            return Ok((found, Some(stop)));
        }
        let paired = self.paired(night, &found);
        let texts = |scope: &Scope, id: &NodeId| self.shelf.live(scope, id).map(Texts::of);
        let debating = Debating {
            clock: self.clock,
            day: self.day,
            state: self.state,
            days: self.days,
            library: self.library,
            texts: &texts,
            name: self.name,
            values: self.values,
            paired: &paired,
        };
        let mut is_over = false;
        for turn in [Turn::Asked, Turn::Rest] {
            if turn == Turn::Rest {
                let stop = self.check(caller, night, &paired, &mut found).await?;
                if stop.is_some() {
                    return Ok((found, stop));
                }
            }
            if is_over {
                break;
            }
            let stop;
            (is_over, stop) = debating
                .debate_some(caller, night, turn, &mut found.debated)
                .await?;
            if stop.is_some() {
                return Ok((found, stop));
            }
        }
        self.heard_in_debates(night, &mut found);
        let stop = self.share(caller, night, &mut found).await?;
        Ok((found, stop))
    }

    /// Whether a question had its nights without an answer, tonight not counted.
    pub(crate) fn is_given_up(&self, what: &str) -> bool {
        self.nights(what) >= NIGHTS
    }

    /// In how many earlier nights a question led to nothing.
    pub(crate) fn nights(&self, what: &str) -> usize {
        let nights = self.state.ledger.asked.get(what);
        nights.map_or(0, |days| {
            days.0.iter().filter(|day| *day != self.day).count()
        })
    }

    /// The live memories that a candidate speaks against, with their scope.
    pub(crate) fn faced<'n>(
        &'n self,
        candidate: &'n Candidate,
    ) -> impl Iterator<Item = (Scope, NodeId)> + 'n {
        let own = Scope::Project(candidate.project.clone());
        let ids = candidate.contradicts.iter();
        let ids = ids.filter_map(|id| NodeId::parse(id));
        ids.filter_map(move |id| {
            let mut scopes = [own.clone(), Scope::User].into_iter();
            let scope = scopes.find(|scope| self.shelf.live(scope, &id).is_some())?;
            Some((scope, id))
        })
    }

    /// CF2 and N7: what the validators said of the live memories they were shown.
    fn heard_in_debates(&self, night: &Night, found: &mut Found) {
        let mut events = Vec::new();
        for id in found.debated.outcomes.keys() {
            let Some(candidate) = night.one(self.state, id) else {
                continue;
            };
            let shown = candidate
                .proofs
                .iter()
                .filter(|proof| proof.is_typed_word());
            let shown: BTreeSet<String> = shown.map(Proof::by).collect();
            for (_, node) in self.faced(&candidate) {
                events.extend(shown.iter().map(|by| {
                    let (node, by) = (node.clone(), by.clone());
                    Change::of(Event::Checked { node, by })
                }));
            }
        }
        found.events.extend(events);
    }
}
