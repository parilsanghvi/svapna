//! `dream.notes` and `dream.runs`: the nights, with a note or without (V2.5 D10a NO, SM1).

use std::collections::BTreeSet;
use std::time::SystemTime;

use serde_json::Value;
use svapna_protocol::{
    DreamChecking, DreamCost, DreamCounts, DreamGone, DreamGoneWhy, DreamLearned, DreamNeed,
    DreamNeedWhat, DreamNotDone, DreamNotDoneWhy, DreamNote, DreamNotesParams, DreamNotesResult,
    DreamRunEnd, DreamRunEntry, DreamRunsParams, DreamRunsResult, DreamSize, ProviderId,
};
use svapna_store::{RunId, parse_rfc3339, rfc3339_utc};

use super::{MOST, Refused, View, kind_word, number, scope_word};
use crate::files::Dir;
use crate::night::SPEND;
use crate::note::{GoneWhy, Need, NotDoneWhy, Note, What};
use crate::run::{Trace, read_answers};
use crate::{DreamError, RunEnd, RunSummary};

/// Tokens in and out.
type Tokens = (u64, u64);

impl View<'_> {
    /// `dream.notes`: the newest first, and what needs the user now.
    /// # Errors
    /// [`Refused`].
    pub fn notes(&self, params: &DreamNotesParams) -> Result<DreamNotesResult, Refused> {
        let before = run_of(params.before.as_deref())?;
        let runs = self.dreams.runs()?;
        let noted = self
            .ledger()
            .in_order(&runs)
            .into_iter()
            .rev()
            .filter_map(|run| Some((run, self.note_of(run)?)));
        let noted: Vec<_> = noted.collect();
        let last = before
            .as_ref()
            .and_then(|before| noted.iter().position(|(run, _)| run.run == *before));
        let is_older = |(at, (run, _)): &(usize, &(&RunSummary, Note))| match (last, &before) {
            (Some(last), _) => *at > last,
            (None, before) => before.as_ref().is_none_or(|before| run.run < *before),
        };
        let older: Vec<_> = noted
            .iter()
            .enumerate()
            .filter(is_older)
            .map(|(_, one)| one)
            .collect();
        let shown = older.iter().take(most(params.limit));
        let page: Vec<_> = shown
            .filter_map(|(run, note)| self.note(run, note))
            .collect();
        Ok(DreamNotesResult {
            needs_you: self.needs_now(&noted)?,
            left: number(older.len().saturating_sub(most(params.limit))),
            notes: page,
        })
    }

    /// `dream.runs`: every run that is over, the newest first.
    /// # Errors
    /// [`Refused`].
    pub fn runs(&self, params: &DreamRunsParams) -> Result<DreamRunsResult, Refused> {
        let before = run_of(params.before.as_deref())?;
        let runs = self.dreams.ended()?;
        let older = runs
            .iter()
            .rev()
            .filter(|run| before.as_ref().is_none_or(|before| run.run < *before));
        let older: Vec<_> = older.collect();
        let shown = older.iter().take(most(params.limit));
        let shown: Vec<_> = shown.map(|run| self.entry(run)).collect();
        Ok(DreamRunsResult {
            runs: shown.into_iter().collect::<Result<_, DreamError>>()?,
            left: number(older.len().saturating_sub(most(params.limit))),
        })
    }

    /// The note a run left; one that can't be read counts as none.
    pub(super) fn note_of(&self, run: &RunSummary) -> Option<Note> {
        match self.dreams.note(&run.run) {
            Ok(note) => Note::read(note?),
            Err(error) => {
                tracing::warn!(run = %run.run, %error, "a note can't be read");
                None
            }
        }
    }

    fn entry(&self, run: &RunSummary) -> Result<DreamRunEntry, DreamError> {
        let note = self.note_of(run);
        let (input, output) = match &note {
            Some(note) => note
                .cost
                .iter()
                .fold((0, 0), |sum, cost| add(sum, (cost.input, cost.output))),
            None => self.tokens(&run.run)?,
        };
        let counts = note.as_ref().map(|note| DreamCounts {
            learned: number(note.learned.len()),
            checking: number(note.checking.len()),
            needs_you: number(note.needs_you.len()),
            gone: number(note.gone.len()),
        });
        Ok(DreamRunEntry {
            run: run.run.to_string(),
            at: self.ledger().committed_at(run).to_owned(),
            end: match run.end {
                RunEnd::Applied => DreamRunEnd::Applied,
                RunEnd::Empty => DreamRunEnd::Empty,
                RunEnd::Cancelled => DreamRunEnd::Cancelled,
            },
            stopped: self.was_stopped(run).then_some(true),
            note: note.is_some(),
            seen: note.is_some().then(|| self.ledger().is_seen(&run.run)),
            counts,
            input,
            output,
        })
    }

    /// Whether the user stopped a night while this run was open.
    fn was_stopped(&self, run: &RunSummary) -> bool {
        let time = |at: &str| parse_rfc3339(at);
        let began = run.started_at.as_deref().and_then(time);
        let Some((began, ended)) = began.zip(time(&run.ended_at)) else {
            return false;
        };
        let stops = self.ledger().stopped.values().flatten();
        let mut stops = stops.filter_map(|at| time(at));
        stops.any(|at| began <= at && at <= ended)
    }

    /// The tokens of all the run's calls; none once its lines are trimmed.
    fn tokens(&self, run: &RunId) -> Result<Tokens, DreamError> {
        let known = self.dreams.tokens.lock();
        let known = known.unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(tokens) = known.get(run) {
            return Ok(*tokens);
        }
        drop(known);
        let mut sum = (0, 0);
        let read = self.dreams.look(|now| {
            let mut counted = BTreeSet::new();
            let read = read_answers(now.folders, run, Trace::Debates, |answer| {
                let is_done = answer.key.starts_with(SPEND) && answer.key.ends_with(":done");
                if is_done && counted.insert(answer.key) {
                    let of = |name: &str| answer.fields.get(name).and_then(Value::as_u64);
                    let tokens = (of("input"), of("output"));
                    sum = add(sum, (tokens.0.unwrap_or(0), tokens.1.unwrap_or(0)));
                }
            });
            now.folders.let_go(&Dir::Run(run.clone()));
            read
        })?;
        if let Err(error) = read {
            tracing::warn!(%run, %error, "a run's calls can't all be read");
            return Ok(sum);
        }
        let known = self.dreams.tokens.lock();
        let mut known = known.unwrap_or_else(std::sync::PoisonError::into_inner);
        known.insert(run.clone(), sum);
        Ok(sum)
    }

    /// What needs the user now; what only notes say that are still to come is for later (NO7).
    fn needs_now(&self, noted: &[(&RunSummary, Note)]) -> Result<Vec<DreamNeed>, DreamError> {
        let now = self.dreams.shared.clock.now();
        let (mut shown, mut to_come) = (BTreeSet::new(), BTreeSet::new());
        for (run, note) in noted {
            let is_shown = self.from(run).is_none_or(|from| from <= now);
            let to = if is_shown { &mut shown } else { &mut to_come };
            to.extend(note.needs_you.iter());
        }
        let needs = self.needs()?;
        let needs = needs.iter().map(|need| {
            let is_later = to_come.contains(need) && !shown.contains(need);
            DreamNeed {
                later: is_later.then_some(true),
                ..self.need(need)
            }
        });
        Ok(needs.collect())
    }

    fn from(&self, run: &RunSummary) -> Option<SystemTime> {
        self.ledger().shown_from(&*self.dreams.shared.clock, run)
    }

    /// A note with its titles (NO4).
    pub(super) fn note(&self, run: &RunSummary, note: &Note) -> Option<DreamNote> {
        let learned = note.learned.iter().map(|one| {
            let (title, gone) = self.title(&one.id);
            DreamLearned {
                id: one.id.to_string(),
                scope: scope_word(&one.scope),
                kind: kind_word(one.kind),
                title,
                gone,
            }
        });
        let checking = note.checking.iter().map(|one| {
            let (title, gone) = self.title(&one.id);
            DreamChecking {
                id: one.id.to_string(),
                scope: scope_word(&one.scope),
                kind: kind_word(one.kind),
                left: number(one.left),
                title,
                gone,
            }
        });
        let gone = note.gone.iter().map(|one| {
            let (title, gone) = if one.why == GoneWhy::RejectedBefore {
                self.rejected_title(&one.id)
            } else {
                self.title_or_buried(&one.id)
            };
            DreamGone {
                id: one.id.to_string(),
                why: gone_word(one.why),
                title,
                gone,
            }
        });
        let not_done = note.not_done.iter().map(|one| {
            let (provider, size) = of_limit(one.why);
            DreamNotDone {
                why: not_done_word(one.why),
                provider,
                size,
            }
        });
        let cost = note.cost.iter().map(|one| DreamCost {
            model: one.model.clone(),
            input: one.input,
            output: one.output,
            standard: one.standard,
        });
        Some(DreamNote {
            run: run.run.to_string(),
            at: self.ledger().committed_at(run).to_owned(),
            from: rfc3339_utc(self.from(run)?),
            seen: self.ledger().is_seen(&run.run),
            learned: learned.collect(),
            checking: checking.collect(),
            needs_you: note.needs_you.iter().map(|need| self.need(need)).collect(),
            gone: gone.collect(),
            not_done: not_done.collect(),
            cost: cost.collect(),
        })
    }

    fn need(&self, need: &Need) -> DreamNeed {
        let titled: Vec<_> = need.ids.iter().map(|id| self.title(id)).collect();
        DreamNeed {
            what: what_word(need.what),
            ids: need.ids.iter().map(ToString::to_string).collect(),
            gone: titled.iter().find_map(|(_, gone)| *gone),
            titles: titled.into_iter().map(|(title, _)| title).collect(),
            scopes: need.ids.iter().map(|id| self.scope(id)).collect(),
            later: None,
        }
    }
}

fn add(sum: Tokens, more: Tokens) -> Tokens {
    (sum.0.saturating_add(more.0), sum.1.saturating_add(more.1))
}

fn most(limit: u32) -> usize {
    usize::try_from(limit).map_or(MOST, |limit| limit.min(MOST))
}

fn run_of(run: Option<&str>) -> Result<Option<RunId>, Refused> {
    let run = run.map(RunId::parse).transpose();
    run.map_err(|_| Refused::InvalidParams)
}

const fn what_word(what: What) -> DreamNeedWhat {
    match what {
        What::Accept => DreamNeedWhat::Accept,
        What::RootFull => DreamNeedWhat::RootFull,
        What::TitleTaken => DreamNeedWhat::TitleTaken,
        What::NotWorking => DreamNeedWhat::NotWorking,
        What::Missed => DreamNeedWhat::Missed,
        What::BelowLine => DreamNeedWhat::BelowLine,
        What::CodeGone => DreamNeedWhat::CodeGone,
        What::Conflict => DreamNeedWhat::Conflict,
        What::Merge => DreamNeedWhat::Merge,
        What::Secret => DreamNeedWhat::Secret,
        What::Unchecked => DreamNeedWhat::Unchecked,
    }
}

const fn gone_word(why: GoneWhy) -> DreamGoneWhy {
    match why {
        GoneWhy::Faded => DreamGoneWhy::Faded,
        GoneWhy::Stale => DreamGoneWhy::Stale,
        GoneWhy::Hidden => DreamGoneWhy::Hidden,
        GoneWhy::Reworded => DreamGoneWhy::Reworded,
        GoneWhy::Contradicted => DreamGoneWhy::Contradicted,
        GoneWhy::Expired => DreamGoneWhy::Expired,
        GoneWhy::Refused => DreamGoneWhy::Refused,
        GoneWhy::RejectedBefore => DreamGoneWhy::RejectedBefore,
        GoneWhy::Dropped => DreamGoneWhy::Dropped,
        GoneWhy::LineGone => DreamGoneWhy::LineGone,
        GoneWhy::SourceGone => DreamGoneWhy::SourceGone,
        GoneWhy::Merged => DreamGoneWhy::Merged,
        GoneWhy::DebateRejected => DreamGoneWhy::DebateRejected,
        GoneWhy::UserRejected => DreamGoneWhy::UserRejected,
        GoneWhy::Undone => DreamGoneWhy::Undone,
        GoneWhy::NotPromoted => DreamGoneWhy::NotPromoted,
        GoneWhy::ChatDeleted => DreamGoneWhy::ChatDeleted,
    }
}

const fn not_done_word(why: NotDoneWhy) -> DreamNotDoneWhy {
    match why {
        NotDoneWhy::Budget => DreamNotDoneWhy::Budget,
        NotDoneWhy::PartSkipped => DreamNotDoneWhy::PartSkipped,
        NotDoneWhy::MemoryHeld => DreamNotDoneWhy::MemoryHeld,
        NotDoneWhy::MemoryUnavailable => DreamNotDoneWhy::MemoryUnavailable,
        NotDoneWhy::MemoryRefused => DreamNotDoneWhy::MemoryRefused,
        NotDoneWhy::FailedCheck => DreamNotDoneWhy::FailedCheck,
        NotDoneWhy::QuotaExhausted => DreamNotDoneWhy::QuotaExhausted,
        NotDoneWhy::SpendLimit => DreamNotDoneWhy::SpendLimit,
        NotDoneWhy::CreditUsedUp => DreamNotDoneWhy::CreditUsedUp,
        NotDoneWhy::Declined => DreamNotDoneWhy::Declined,
        NotDoneWhy::AuthFailed => DreamNotDoneWhy::AuthFailed,
        NotDoneWhy::ModelNotFound => DreamNotDoneWhy::ModelNotFound,
        NotDoneWhy::SkepticFallback => DreamNotDoneWhy::SkepticFallback,
        NotDoneWhy::DailyShare { .. } => DreamNotDoneWhy::DailyShare,
        NotDoneWhy::DailyLimit { .. } => DreamNotDoneWhy::DailyLimit,
        NotDoneWhy::LimitUnreadable { .. } => DreamNotDoneWhy::LimitUnreadable,
        NotDoneWhy::LimitTooSmall { .. } => DreamNotDoneWhy::LimitTooSmall,
    }
}

/// Whose limit left it undone, and the sizes when it is too small (b6 D5d, D8).
fn of_limit(why: NotDoneWhy) -> (Option<ProviderId>, Option<DreamSize>) {
    let size = |(needed, share)| DreamSize { needed, share };
    match why {
        NotDoneWhy::DailyShare { provider }
        | NotDoneWhy::DailyLimit { provider }
        | NotDoneWhy::LimitUnreadable { provider } => (Some(provider), None),
        NotDoneWhy::LimitTooSmall { provider, size: of } => (Some(provider), of.map(size)),
        _ => (None, None),
    }
}
