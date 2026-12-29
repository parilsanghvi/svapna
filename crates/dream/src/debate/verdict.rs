//! What a verdict leads to, by rules alone (V2.5 D5 AF1 to AF7).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Date, NodeId, RedactionValues};

use super::answer::{Judged, Reach, ReasonCode, Verdict, Written};
use super::case::{Case, Cited};
use super::text::{
    Alone, holds_secret, is_about_one_project, is_typed_or_path, is_well_formed, lets_act_alone,
    names_an_action, only_says_what_failed, pointer_texts,
};
use crate::change::Origin;
use crate::grouping::{Candidate, Flags, Place, Proof, Texts, count};
use crate::reading::Kind;

/// A memory that may go on the bench (AF6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    /// Its texts.
    pub texts: Texts,
    /// What it is about.
    pub kind: Kind,
    /// How far it reaches.
    pub reach: Reach,
    /// Whether the user stated it as a rule (AF4).
    pub stated: bool,
    /// Whether only the user can let it go live (AF7).
    pub held: bool,
}

/// Where a debate leaves its candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came {
    /// It has all it needs.
    Ready(Ready),
    /// Its text is good, and it needs more sources (AF5).
    Short(Ready),
    /// It has to show again (AF2).
    NotYet(ReasonCode),
    /// The validator rejected it (AF1).
    Rejected(ReasonCode),
    /// Its text failed a check that ends it (AF3).
    Failed,
    /// Its text was too long or had a sign in it, which may get another try (AF3).
    Again,
}

/// All that follows from a validator's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Where the candidate goes.
    pub came: Came,
    /// The memories that the user's typed words contradict, with the places of those words (CF2).
    pub contradicts: BTreeMap<NodeId, Vec<Place>>,
    /// Whether the agent may no longer see the waiting item (D9 SL8).
    pub hides: bool,
}

/// What a verdict is worked out from.
#[derive(Clone, Copy)]
pub struct Judging<'a> {
    /// The candidate.
    pub candidate: &'a Candidate,
    /// What the roles were shown.
    pub case: &'a Case<'a>,
    /// The days its project was worked on.
    pub days: &'a BTreeSet<Date>,
    /// The values no memory may hold.
    pub values: &'a RedactionValues,
}

/// What code makes of the advocate's text and the validator's answer; the first rule that applies decides.
#[must_use]
pub fn decide(judging: &Judging<'_>, advocated: &Written, judged: &Judged) -> Outcome {
    decide_and_tell(judging, advocated, judged, &|_| {})
}

/// As [`decide`], and tells which rule of AF3 ended a text or kept it to one project.
pub(super) fn decide_and_tell(
    judging: &Judging<'_>,
    advocated: &Written,
    judged: &Judged,
    tell: &dyn Fn(&'static str),
) -> Outcome {
    let cited = judged.citations.iter();
    let cited = cited.filter_map(|one| judging.case.cite(&one.message, &one.quote));
    // What speaks against the claim can be cited, but carries nothing.
    let cited: Vec<Cited<'_>> = cited.filter(|one| one.supports).collect();
    let came = match judged.verdict {
        Verdict::Reject => Came::Rejected(judged.reason_code),
        Verdict::NotYet => Came::NotYet(judged.reason_code),
        Verdict::Accept => judging.text(advocated, judged, &cited, tell),
        Verdict::AcceptWithRewrite => {
            let own = judged.memory.as_ref().unwrap_or(advocated);
            judging.text(own, judged, &cited, tell)
        }
    };
    let typed = cited.iter().filter(|one| one.origin == Origin::Typed);
    let places: Vec<Place> = typed.map(|one| one.proof.place.clone()).collect();
    let against = judged.contradicts.iter();
    let against = against.filter_map(|id| judging.case.memory(id));
    let against = against.filter(|_| !places.is_empty());
    Outcome {
        came,
        contradicts: against.map(|id| (id.clone(), places.clone())).collect(),
        hides: judged.action_habit,
    }
}

impl Judging<'_> {
    /// AF3 to AF7 for a text that was accepted.
    fn text(
        &self,
        written: &Written,
        judged: &Judged,
        cited: &[Cited<'_>],
        tell: &dyn Fn(&'static str),
    ) -> Came {
        let candidate = self.candidate;
        let own = candidate.path.as_deref();
        let place = own.filter(|_| candidate.kind == Kind::Pointer);
        let (kind, texts) = match place {
            Some(path) => (Kind::Pointer, pointer_texts(path, &candidate.applies_when)),
            None => (written.kind, written.texts()),
        };
        let alone = lets_act_alone(&texts);
        let is_typed_by_user = |one: &&Cited<'_>| one.origin == Origin::Typed;
        let typed: Vec<&Proof> = cited
            .iter()
            .filter(is_typed_by_user)
            .map(|one| one.proof)
            .collect();
        let is_advice =
            kind == Kind::AiFailure && typed.is_empty() && !only_says_what_failed(&texts);
        let broken = if !may_become(candidate.kind, kind) {
            Some("D5.AF3.kind")
        } else if holds_secret(texts.each(), self.values) {
            Some("D5.AF3.secret")
        } else if !carries(kind, cited) {
            Some("D5.AF3.words")
        } else if alone == Alone::Bare {
            Some("D5.AF3.phrase")
        } else if !is_typed_or_path(&texts, &typed_words(candidate), place) {
            Some("D5.AF3.command")
        } else {
            is_advice.then_some("D5.AF3.advice")
        };
        if let Some(rule) = broken {
            tell(rule);
            return Came::Failed;
        }
        if !is_well_formed(&texts) {
            tell("D5.AF3.form");
            // Code would write the same text for a place again.
            return if place.is_some() {
                Came::Failed
            } else {
                Came::Again
            };
        }
        let flags = Flags {
            standing_rule: judged.standing_rule && typed.iter().any(|proof| proof.rule),
            reply_supported: judged.reply_supported && !typed.is_empty(),
        };
        let counted = count(candidate, kind, self.days, flags);
        let may_reach = matches!(kind, Kind::Preference | Kind::Behavior);
        let is_everywhere = judged.everywhere && typed.iter().any(|proof| says_everywhere(proof));
        let reach = if may_reach && is_everywhere && written.scope == Reach::User {
            Reach::User
        } else {
            if written.scope == Reach::User {
                tell("D5.AF3.scope");
            }
            Reach::Project
        };
        let held = judged.action_habit || alone == Alone::Negated || names_an_action(&texts);
        let ready = Ready {
            texts,
            kind,
            reach,
            stated: counted.stated,
            held,
        };
        // A reply alone may be cited, and then the memory waits for words that were typed.
        let may_rest = kind != Kind::Preference || !typed.is_empty();
        if counted.enough && may_rest {
            Came::Ready(ready)
        } else {
            Came::Short(ready)
        }
    }
}

/// Whether a debate may make one kind of another (AF3).
fn may_become(from: Kind, to: Kind) -> bool {
    let is_users = |kind| matches!(kind, Kind::Preference | Kind::Behavior | Kind::Convention);
    from == to || (is_users(from) && is_users(to))
}

/// Whether the words a verdict rests on are the kind that it needs (D4 OUT6).
fn carries(kind: Kind, cited: &[Cited<'_>]) -> bool {
    cited.iter().any(|one| match kind {
        Kind::Preference => matches!(one.origin, Origin::Typed | Origin::Reply),
        Kind::Behavior | Kind::Convention => one.origin == Origin::Typed,
        Kind::AiFailure => matches!(one.origin, Origin::Typed | Origin::Fact),
        Kind::Pointer => true,
    })
}

/// Everything the user typed for the claim, as far as it is kept.
fn typed_words(candidate: &Candidate) -> Vec<&str> {
    let typed = candidate.proofs.iter();
    let typed = typed.filter(|proof| proof.origin == Origin::Typed);
    let words = typed.filter_map(|proof| proof.words.as_ref());
    words.flat_map(|words| words.snippet.texts()).collect()
}

/// Whether the reader took it for every project, or the user asked svapna to remember it, in words that don't name one project (US1).
fn says_everywhere(proof: &Proof) -> bool {
    let words = proof.words.iter();
    let mut texts = words.flat_map(|words| words.snippet.texts());
    (proof.everywhere || proof.remembered) && !texts.any(is_about_one_project)
}
