//! How often the user really said something, and whether that is enough (V2.5 D5 SO).

use std::collections::BTreeSet;

use svapna_memory::Date;

use super::candidate::{Candidate, Proof, Standing};
use crate::change::Origin;
use crate::labels::after;
use crate::reading::Kind;

/// How many sources a claim needs that the user has rejected before, and how many of them typed (SO6).
const AFTER_REJECTION: usize = 3;
const TYPED_AFTER_REJECTION: usize = 2;

/// The active days a behaviour's sources span at least (SO2).
const BEHAVIOR_DAYS: usize = 5;

/// How long a candidate lives without a new source (SO7).
const ACTIVE_DAYS: usize = 20;
const CALENDAR_DAYS: u32 = 60;

/// What the validator reads in the words (D5 DB, SO2, SO3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    /// They state a lasting rule.
    pub standing_rule: bool,
    /// A typed message says by itself what a reply agreed to.
    pub reply_supported: bool,
}

/// What the numbers say of a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    /// There are enough sources.
    pub enough: bool,
    /// The user stated it as a rule, read twice (AF4).
    pub stated: bool,
}

/// How many sources a kind needs by numbers alone (SO2).
const fn needed(kind: Kind) -> usize {
    match kind {
        Kind::Preference | Kind::Convention | Kind::Pointer | Kind::AiFailure => 2,
        Kind::Behavior => 4,
    }
}

/// SO2, SO3 and SO6 for `candidate` as a `kind`; `days` are the days its project was worked on.
#[must_use]
pub fn count(candidate: &Candidate, kind: Kind, days: &BTreeSet<Date>, flags: Flags) -> Counted {
    let before = candidate.rejected_before.as_ref();
    let is_after = |proof: &&Proof| {
        let said = if proof.remembered {
            &proof.sent
        } else {
            &proof.first
        };
        let said = said.as_ref().or(proof.sent.as_ref());
        before.is_none_or(|before| said.is_some_and(|said| *said > before.at))
    };
    let proofs: Vec<&Proof> = candidate.proofs.iter().filter(is_after).collect();
    let proofs: Vec<&Proof> = proofs
        .into_iter()
        .filter(|one| one.counts_for(kind))
        .collect();
    let typed = proofs.iter().filter(|proof| proof.origin == Origin::Typed);
    let typed: Vec<&Proof> = typed.copied().collect();
    let can_be_stated = matches!(kind, Kind::Preference | Kind::Convention | Kind::Behavior);
    let stated = can_be_stated && flags.standing_rule && typed.iter().any(|proof| proof.rule);
    let counted: Vec<&Proof> = match kind {
        Kind::Preference => {
            let reply = proofs.iter().find(|proof| proof.origin == Origin::Reply);
            let reply = reply.filter(|_| flags.reply_supported && !typed.is_empty());
            typed.iter().chain(reply).copied().collect()
        }
        Kind::Behavior | Kind::Convention | Kind::AiFailure | Kind::Pointer => proofs.clone(),
    };
    let is_spread = kind != Kind::Behavior || span(&counted, days) >= BEHAVIOR_DAYS;
    let by_number = |least: usize| counted.len() >= least && is_spread;
    let enough = if before.is_some() {
        let again = stated && typed.iter().any(|proof| proof.remembered);
        let least = AFTER_REJECTION.max(needed(kind));
        again || (by_number(least) && typed.len() >= TYPED_AFTER_REJECTION)
    } else {
        let corrects = matches!(kind, Kind::Preference | Kind::Convention)
            && typed.iter().any(|proof| proof.corrects);
        stated || corrects || by_number(needed(kind))
    };
    Counted { enough, stated }
}

/// The active days from the first source to the last, both counted.
fn span(proofs: &[&Proof], days: &BTreeSet<Date>) -> usize {
    let own = proofs.iter().map(|proof| &proof.day);
    let own: BTreeSet<&Date> = own.collect();
    let (Some(first), Some(last)) = (own.first(), own.last()) else {
        return 0;
    };
    let between = days.iter().filter(|day| first <= day && day <= last);
    between
        .chain(own.iter().copied())
        .collect::<BTreeSet<_>>()
        .len()
}

/// Whether the best verdict could store it, something is new since the last one or its text gets another try, and it was compared with what is known (SO4, SO5, GR6); `paired` when another project says the same (US2).
#[must_use]
pub fn is_debatable(candidate: &Candidate, days: &BTreeSet<Date>, paired: bool) -> bool {
    let best = Flags {
        standing_rule: true,
        reply_supported: true,
    };
    let could_be = || count(candidate, candidate.kind, days, best).enough;
    candidate.state == Standing::Open
        && !candidate.unseen
        && (candidate.has_news() || candidate.again)
        && ((paired && candidate.rejected_before.is_none()) || could_be())
}

/// Whether nothing new came for too long (SO7, CA4); tonight's own day isn't over, so it doesn't count.
#[must_use]
pub fn is_expired(candidate: &Candidate, days: &BTreeSet<Date>, tonight: &Date) -> bool {
    if matches!(
        candidate.state,
        Standing::RejectedByUser | Standing::Benched
    ) {
        return false;
    }
    let refused = candidate.debated.as_ref().map(|debated| &debated.day);
    let refused = refused.filter(|_| candidate.state == Standing::Refused);
    let since = refused.map_or(&candidate.fresh, |day| day.max(&candidate.fresh));
    let active = days.iter().filter(|day| *day > since);
    let last = days.iter().rfind(|day| *day <= tonight);
    let last = last.map_or(since, |day| day.max(since));
    active.filter(|day| *day < tonight).count() >= ACTIVE_DAYS
        || after(last, CALENDAR_DAYS) < *tonight
}
