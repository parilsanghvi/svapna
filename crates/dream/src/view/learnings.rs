//! What became of a thing a night learned, and what was said for and against it (V2.5 D10a SM1).

use std::collections::BTreeMap;

use svapna_memory::{Author, DeleteReason, NodeFile, NodeId, Scope};
use svapna_protocol::{DreamLearningNow, DreamOutcome, DreamSource, MemoryKind};
use svapna_store::RunId;

use super::{View, candidate_title, kind_word, number, source};
use crate::DreamError;
use crate::bench::file_kind;
use crate::debate::{LEFT_OUT, Line, Written, read_line};
use crate::files::Dir;
use crate::grouping::{Rejected, Standing};
use crate::run::{Trace, read_answers};
use crate::writer::days_left;

/// The word for a debate that ended without a reason to give.
pub(super) const NO_REASON: &str = "none";

/// What the trace of one night's debates says of one candidate.
#[derive(Default)]
pub(super) struct Told {
    /// The text the advocate wrote.
    pub(super) written: Option<Written>,
    pub(super) supporting: Option<String>,
    pub(super) against: Option<String>,
    /// The verdict's word and the reason's.
    pub(super) verdict: Option<(String, String)>,
}

/// Everything known now of a learning.
pub(super) struct Now {
    pub(super) is: DreamLearningNow,
    pub(super) title: Option<String>,
    pub(super) kind: Option<MemoryKind>,
    pub(super) scope: Option<Scope>,
    pub(super) held: bool,
    pub(super) days_left: Option<u32>,
    pub(super) summary: Option<String>,
    pub(super) open_when: Option<String>,
    pub(super) body: Option<String>,
    pub(super) sources: Vec<DreamSource>,
}

impl View<'_> {
    /// What a run's debates said, by candidate; nothing once its lines are trimmed.
    pub(super) fn debates(&self, run: &RunId) -> Result<BTreeMap<NodeId, Told>, DreamError> {
        let mut told: BTreeMap<NodeId, Told> = BTreeMap::new();
        let read = self.dreams.look(|now| {
            let read = read_answers(now.folders, run, Trace::Debates, |answer| {
                let Some((id, line)) = read_line(&answer.key, &answer.fields) else {
                    return;
                };
                let of = told.entry(id).or_default();
                match line {
                    Line::Ended(verdict, reason) => of.verdict = Some((verdict, reason)),
                    Line::For(advocated) => {
                        of.supporting = Some(advocated.argument);
                        of.written = Some(advocated.memory);
                    }
                    Line::Against(argument) => of.against = Some(argument),
                }
            });
            now.folders.let_go(&Dir::Run(run.clone()));
            read
        })?;
        if let Err(error) = read {
            tracing::warn!(%run, %error, "a run's debates can't all be read");
        }
        Ok(told)
    }

    /// An argument, or a mark when it holds a secret now.
    pub(super) fn argument(&self, argument: Option<&String>) -> Option<String> {
        let shown = |argument: &String| self.text(argument);
        argument.map(|argument| shown(argument).unwrap_or_else(|| LEFT_OUT.to_owned()))
    }

    /// Whether it goes live only with the user's yes, which isn't there yet.
    pub(super) fn is_held(&self, id: &NodeId) -> bool {
        let record = self.candidate(id).and_then(|(_, record)| record.bench);
        let is_accepted = self.known(id).is_some_and(|known| known.accepted);
        !is_accepted && record.is_some_and(|bench| bench.held)
    }

    /// The texts of a memory's file (NO4).
    pub(super) fn of_memory(&self, node: &NodeFile, scope: &Scope, is_benched: bool) -> Now {
        Now {
            is: if is_benched {
                DreamLearningNow::Benched
            } else {
                DreamLearningNow::Live
            },
            title: self.text(&node.title),
            kind: Some(kind_word(node.kind)),
            scope: Some(scope.clone()),
            held: is_benched && self.is_held(&node.id),
            days_left: days_left(self.ledger(), scope, &node.id, node.kind)
                .filter(|_| is_benched)
                .map(|(left, _)| number(left)),
            summary: self.text(&node.summary),
            open_when: self.text(&node.open_when),
            body: self.text(&node.body),
            sources: self.of_file(node),
        }
    }

    /// What it is now: a memory, a candidate, a rejection, or gone.
    pub(super) fn now(&self, id: &NodeId) -> Now {
        if let Some((scope, is_benched, node)) = self.shelf().and_then(|files| files.find(id)) {
            return self.of_memory(node, scope, is_benched);
        }
        if let Some((scope, tombstone)) = self.shelf().and_then(|files| files.buried(id)) {
            let is_rejected = tombstone.reason.contains(&DeleteReason::UserRejected);
            return Now {
                is: if is_rejected {
                    DreamLearningNow::Rejected
                } else {
                    DreamLearningNow::Deleted
                },
                title: self.text(&tombstone.title),
                kind: tombstone.told.as_ref().map(|(_, kind)| kind_word(*kind)),
                scope: Some(scope.clone()),
                ..gone()
            };
        }
        if let Some((scope, candidate)) = self.candidate(id) {
            let state = match candidate.state {
                Standing::Benched => DreamLearningNow::Benched,
                Standing::Refused => DreamLearningNow::Refused,
                Standing::Open | Standing::RejectedByUser => DreamLearningNow::Open,
            };
            return Now {
                is: state,
                title: self.text(&candidate_title(&candidate)),
                kind: Some(kind_word(file_kind(candidate.kind))),
                scope: Some(scope.clone()),
                held: self.is_held(id),
                sources: self.of_proofs(&candidate.proofs),
                ..gone()
            };
        }
        let mut items = self.state.candidates.iter();
        let rejected =
            items.find_map(|(scope, items)| Some((scope, Rejected::read(id, items.get(id)?)?)));
        rejected.map_or_else(gone, |(scope, rejected)| Now {
            is: DreamLearningNow::Rejected,
            title: self.text(&rejected.claim),
            kind: Some(kind_word(file_kind(rejected.kind))),
            scope: Some(scope.clone()),
            ..gone()
        })
    }
}

fn gone() -> Now {
    Now {
        is: DreamLearningNow::Deleted,
        title: None,
        kind: None,
        scope: None,
        held: false,
        days_left: None,
        summary: None,
        open_when: None,
        body: None,
        sources: Vec::new(),
    }
}

/// How a debate ended, in the words of the wire.
pub(super) fn ended(verdict: &str, reason: &str) -> (DreamOutcome, String) {
    let outcome = match verdict {
        "accept" | "notYet" | "retry" => DreamOutcome::NotYet,
        _ => DreamOutcome::Refused,
    };
    (outcome, reason.to_owned())
}

/// Whether the user wrote it, or changed what a dream wrote.
pub(super) fn is_the_users(node: &NodeFile) -> bool {
    node.protected || node.author == Author::User
}

/// How many bytes of text a learning has.
pub(super) fn size<'a>(
    texts: impl Iterator<Item = &'a Option<String>>,
    sources: &[DreamSource],
) -> usize {
    texts.flatten().map(String::len).sum::<usize>() + source::size(sources)
}
