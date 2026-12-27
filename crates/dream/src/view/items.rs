//! `dream.items`: what waits, what was rejected and what is on the bench (V2.5 D10a SM2).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use svapna_memory::{Date, NodeId, Scope};
use svapna_protocol::{DreamItem, DreamItemState, DreamItemsParams, DreamItemsResult};
use svapna_store::{RunId, parse_rfc3339};

use super::learnings::{Told, ended, size};
use super::{
    Refused, View, candidate_title, claim_title, fitting, kind_word, project_of, scope_word,
};
use crate::DreamError;
use crate::bench::file_kind;
use crate::change::BenchState;
use crate::grouping::{Candidate, Rejected, Standing, observed};
use crate::night::night_of;
use crate::reading::Citation;
use crate::writer::Shelf;

/// The debates of the nights that are asked for, each night read once.
#[derive(Default)]
struct Debates(BTreeMap<Date, BTreeMap<NodeId, Told>>);

impl View<'_> {
    /// `dream.items`, the newest first.
    /// # Errors
    /// [`Refused`].
    pub fn items(&self, params: &DreamItemsParams) -> Result<DreamItemsResult, Refused> {
        let project = project_of(params.project_id.as_deref())?;
        let is_asked = |scope: &Scope| match scope {
            Scope::User => true,
            Scope::Project(own) => project.as_ref().is_none_or(|project| project == own),
        };
        let mut items = Vec::new();
        for (scope, waiting) in self.state.candidates.iter().filter(|(of, _)| is_asked(of)) {
            for (id, item) in waiting {
                if let Some(rejected) = Rejected::read(id, item) {
                    items.push(self.rejected(scope, &rejected));
                } else if let Some(candidate) = Candidate::read(id, item) {
                    let on_bench = candidate.state == Standing::Benched;
                    // Its memory's file says it better.
                    if !on_bench {
                        items.push(self.waiting(scope, &candidate));
                    }
                } else if let Some(seen) = observed(id, item) {
                    let day = self.newest(&seen.citations).or_else(|| self.today());
                    let day = day.map_or_else(String::new, |day| day.as_str().to_owned());
                    let title = claim_title(seen.claim.as_deref(), seen.path.as_deref());
                    items.push(DreamItem {
                        title: self.text(&title),
                        sources: self.of_citations(&seen.citations, &day),
                        kind: kind_word(file_kind(seen.kind)),
                        ..item_of(id, DreamItemState::Open, scope, day)
                    });
                }
            }
        }
        let benched = self.shelf().into_iter().flat_map(Shelf::benched);
        for (scope, node) in benched.filter(|(scope, _)| is_asked(scope)) {
            let now = self.of_memory(node, scope, true);
            let since = self.known(&node.id).and_then(|known| known.bench.as_ref());
            let day = since.map_or_else(
                || node.updated.as_str().chars().take(10).collect(),
                |bench| bench.since.as_str().to_owned(),
            );
            items.push(DreamItem {
                kind: kind_word(node.kind),
                title: now.title,
                held: now.held,
                days_left: now.days_left,
                summary: now.summary,
                open_when: now.open_when,
                body: now.body,
                sources: now.sources,
                ..item_of(&node.id, DreamItemState::Benched, scope, day)
            });
        }
        items.sort_by(|a, b| (Reverse(&a.day), &a.id).cmp(&(Reverse(&b.day), &b.id)));
        let mut debates = Debates::default();
        for item in items.iter_mut().take(super::MOST) {
            self.add_debate(item, &mut debates)?;
        }
        let (items, left) = fitting(items, |one| {
            let shown = [&one.title, &one.summary, &one.open_when, &one.body];
            let argued = [&one.supporting, &one.against];
            size(shown.into_iter().chain(argued), &one.sources)
        });
        Ok(DreamItemsResult {
            commit: self.commit(),
            items,
            left,
        })
    }

    fn rejected(&self, scope: &Scope, rejected: &Rejected) -> DreamItem {
        let day = rejected.day.as_str().to_owned();
        DreamItem {
            kind: kind_word(file_kind(rejected.kind)),
            title: self.text(&rejected.claim),
            ..item_of(&rejected.id, DreamItemState::RejectedByUser, scope, day)
        }
    }

    fn waiting(&self, scope: &Scope, candidate: &Candidate) -> DreamItem {
        let state = if candidate.state == Standing::Refused {
            DreamItemState::Refused
        } else {
            DreamItemState::Open
        };
        let debated = candidate.debated.as_ref().map(|debated| &debated.day);
        let day = debated.max(Some(&candidate.fresh));
        let day = day.map_or_else(String::new, |day| day.as_str().to_owned());
        DreamItem {
            kind: kind_word(file_kind(candidate.kind)),
            title: self.text(&candidate_title(candidate)),
            sources: self.of_proofs(&candidate.proofs),
            ..item_of(&candidate.id, state, scope, day)
        }
    }

    /// Adds how the last debate of an item ended and what was said in it, as long as the lines of that night are there.
    fn add_debate(&self, item: &mut DreamItem, debates: &mut Debates) -> Result<(), DreamError> {
        let Some(id) = NodeId::parse(&item.id) else {
            return Ok(());
        };
        let candidate = self.candidate(&id).map(|(_, candidate)| candidate);
        let Some(last) = candidate.and_then(|candidate| candidate.debated) else {
            return Ok(());
        };
        let (outcome, reason) = ended(&last.verdict, &last.reason);
        let is_new = self.bench_state(&id) == BenchState::Probation;
        item.outcome = Some(match item.state {
            DreamItemState::Benched if item.held => svapna_protocol::DreamOutcome::NeedsYou,
            DreamItemState::Benched if is_new => svapna_protocol::DreamOutcome::Benched,
            DreamItemState::Benched => svapna_protocol::DreamOutcome::Hidden,
            _ => outcome,
        });
        item.reason = Some(reason);
        if !debates.0.contains_key(&last.day) {
            let mut told = BTreeMap::new();
            for run in self.runs_of(&last.day)? {
                told.extend(self.debates(&run)?);
            }
            debates.0.insert(last.day.clone(), told);
        }
        let told = debates.0.get(&last.day).and_then(|told| told.get(&id));
        if let Some(told) = told {
            item.supporting = self.argument(told.supporting.as_ref());
            item.against = self.argument(told.against.as_ref());
        }
        Ok(())
    }

    /// The runs that began in the night of `day` and still have their lines, the oldest first.
    fn runs_of(&self, day: &Date) -> Result<Vec<RunId>, DreamError> {
        let clock = &*self.dreams.shared.clock;
        let runs = self.dreams.ended()?;
        let own = runs.iter().filter(|run| {
            let began = run.started_at.as_deref().unwrap_or(&run.ended_at);
            let night = parse_rfc3339(began).and_then(|at| night_of(clock, at));
            night.as_ref() == Some(day) && !self.is_trimmed(run)
        });
        Ok(own.map(|run| run.run.clone()).collect())
    }

    /// The local day a cited message was sent.
    pub(super) fn sent_on(&self, cited: &Citation) -> Option<String> {
        let at = parse_rfc3339(cited.sent.as_deref()?)?;
        Some(self.dreams.shared.clock.local_day(at))
    }

    fn newest(&self, citations: &[Citation]) -> Option<Date> {
        let days = citations.iter().filter_map(|cited| self.sent_on(cited));
        days.max().and_then(|day| Date::parse(&day))
    }
}

/// An item with nothing but its id, its state, its place and its day.
fn item_of(id: &NodeId, state: DreamItemState, scope: &Scope, day: String) -> DreamItem {
    DreamItem {
        id: id.to_string(),
        state,
        kind: svapna_protocol::MemoryKind::Index,
        scope: scope_word(scope),
        title: None,
        day,
        held: false,
        days_left: None,
        outcome: None,
        reason: None,
        summary: None,
        open_when: None,
        body: None,
        sources: Vec::new(),
        supporting: None,
        against: None,
    }
}
