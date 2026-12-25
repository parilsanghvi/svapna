//! What all three roles are shown of a candidate, built by code alone (V2.5 D5 DB3).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use svapna_memory::{Date, NodeId};

use super::text::pointer_texts;
use crate::change::Origin;
use crate::grouping::{Candidate, Proof, Quoted, Texts};
use crate::reading::{Excerpt, Kind, Piece, is_facts_line, mark, put, quote};

/// The most sources that are shown.
const SOURCES: usize = 8;

/// A live memory that the candidate speaks against (CF1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facing {
    /// Its id, which no model sees.
    pub id: NodeId,
    /// Whether it holds in every project.
    pub is_users: bool,
    /// Its texts.
    pub texts: Texts,
}

/// What the user rejected before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    /// What it said.
    pub text: String,
    /// The local day.
    pub day: Date,
}

/// What a case is made of.
#[derive(Debug, Clone, Copy)]
pub struct Given<'a> {
    /// The candidate.
    pub candidate: &'a Candidate,
    /// Its project's name.
    pub project: &'a str,
    /// The live memories it speaks against.
    pub facing: &'a [Facing],
    /// What the user rejected.
    pub rejected: Option<&'a Rejected>,
}

/// The case, and what its ids stand for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case<'a> {
    text: String,
    sources: BTreeMap<String, &'a Proof>,
    against: BTreeMap<String, &'a Proof>,
    memories: BTreeMap<String, &'a NodeId>,
}

/// Words that an answer cites and that stand where it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cited<'a> {
    /// The source.
    pub proof: &'a Proof,
    /// Whose words they are; the agent's when they are from its question.
    pub origin: Origin,
    /// Whether the source speaks for the candidate.
    pub supports: bool,
}

impl<'a> Case<'a> {
    /// The case of a candidate.
    #[must_use]
    pub fn of(given: &Given<'a>) -> Self {
        let candidate = given.candidate;
        let mut case = Self {
            text: String::new(),
            sources: BTreeMap::new(),
            against: BTreeMap::new(),
            memories: BTreeMap::new(),
        };
        let out = &mut case.text;
        block(out, "project", given.project);
        let claim = format!("claim | {}", word(candidate.kind));
        match (&candidate.path, &candidate.claim) {
            (Some(path), _) if candidate.kind == Kind::Pointer => {
                let texts = pointer_texts(path, &candidate.applies_when);
                let _ = writeln!(out, "[{claim}]");
                put_texts(out, &texts);
            }
            (_, Some(text)) => block(out, &claim, text),
            _ => {}
        }
        block(out, "applies when", &candidate.applies_when);
        let mut shown: Vec<&Proof> = candidate
            .proofs
            .iter()
            .filter(|one| has_words(one))
            .collect();
        let is_typed = |proof: &Proof| proof.origin == Origin::Typed;
        shown.sort_by(|a, b| (is_typed(b), b.when()).cmp(&(is_typed(a), a.when())));
        shown.truncate(SOURCES);
        for (at, proof) in shown.into_iter().enumerate() {
            let id = format!("s{}", at + 1);
            put_source(out, &id, proof, "");
            case.sources.insert(id, proof);
        }
        let against = candidate.against.iter().filter(|one| has_words(one));
        for (at, proof) in against.enumerate() {
            let id = format!("x{}", at + 1);
            put_source(out, &id, proof, "contradicts | ");
            case.against.insert(id, proof);
        }
        for (at, facing) in given.facing.iter().enumerate() {
            let id = format!("m{}", at + 1);
            let users = if facing.is_users { "user " } else { "" };
            let _ = writeln!(out, "[{id} | live {users}memory]");
            put_texts(out, &facing.texts);
            case.memories.insert(id, &facing.id);
        }
        if let Some(rejected) = given.rejected {
            let head = format!("r1 | rejected by the user | {}", rejected.day.as_str());
            block(out, &head, &rejected.text);
        }
        case
    }

    /// The text, which is the same for each role.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The memory that `id` stands for.
    #[must_use]
    pub fn memory(&self, id: &str) -> Option<&'a NodeId> {
        self.memories.get(id).copied()
    }

    /// The source in which `quote` stands under `id`, as D4 looks for it (D4 OUT3).
    #[must_use]
    pub fn cite(&self, id: &str, quote: &str) -> Option<Cited<'a>> {
        let (proof, supports) = match self.sources.get(id) {
            Some(proof) => (*proof, true),
            None => (*self.against.get(id)?, false),
        };
        let words = proof.words.as_ref()?;
        let is_odd = |text: &str| proof.origin == Origin::Fact && !is_facts_line(text);
        if words.snippet.texts().any(is_odd) {
            return None;
        }
        let origin = if words.snippet.texts().any(|text| stands_in(quote, text)) {
            proof.origin
        } else if words
            .question
            .as_deref()
            .is_some_and(|text| stands_in(quote, text))
        {
            Origin::Agent
        } else {
            return None;
        };
        Some(Cited {
            proof,
            origin,
            supports,
        })
    }
}

/// Whether `quote` stands in one piece of a text, so that none runs over what is left out.
fn stands_in(quote: &str, text: &str) -> bool {
    let whole = 0..text.len();
    quote::has_length(quote, text) && quote::find(text, &[whole], quote).is_some()
}

fn has_words(proof: &Proof) -> bool {
    proof.words.is_some()
}

/// Every text of a case as it is stored, for the look for secrets.
pub(super) fn texts<'a>(given: &Given<'a>) -> Vec<&'a str> {
    let candidate = given.candidate;
    let mut all = vec![given.project, &*candidate.applies_when];
    all.extend(candidate.claim.as_deref());
    all.extend(candidate.path.as_deref());
    let proofs = candidate.proofs.iter().chain(&candidate.against);
    for Quoted { snippet, question } in proofs.filter_map(|proof| proof.words.as_ref()) {
        all.extend(snippet.texts());
        all.extend(question.as_deref());
    }
    for facing in given.facing {
        all.extend(facing.texts.each());
    }
    all.extend(given.rejected.map(|rejected| &*rejected.text));
    all
}

/// The word for a kind, as the prompts have it.
pub(super) const fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Preference => "preference",
        Kind::Behavior => "behavior",
        Kind::Convention => "convention",
        Kind::Pointer => "pointer",
        Kind::AiFailure => "aiFailure",
    }
}

/// A header and its text, or nothing for an empty one.
pub(super) fn block(out: &mut String, head: &str, text: &str) {
    if !text.is_empty() {
        let _ = writeln!(out, "[{head}]");
        put(out, text);
    }
}

fn put_source(out: &mut String, id: &str, proof: &Proof, against: &str) {
    let Some(words) = &proof.words else {
        return;
    };
    let origin = match proof.origin {
        Origin::Typed => "typed by the user",
        Origin::Reply => "reply of the user",
        Origin::Pasted => "pasted by the user",
        Origin::Agent => "the agent",
        Origin::Fact => "facts from svapna",
    };
    let _ = writeln!(out, "[{id} | {against}{origin} | {}]", proof.day.as_str());
    if let Some(question) = &words.question {
        block(out, "the agent had asked", question);
        let _ = writeln!(out, "[the user answered]");
    }
    put_excerpt(out, &words.snippet);
}

fn put_excerpt(out: &mut String, excerpt: &Excerpt) {
    for piece in &excerpt.0 {
        match piece {
            Piece::Text(text) => put(out, text),
            Piece::LeftOut(left) => {
                let _ = writeln!(out, "{}", mark(*left));
            }
        }
    }
}

/// The four texts of a memory, each behind its name.
pub(super) fn put_texts(out: &mut String, texts: &Texts) {
    let named = ["title", "summary", "hint", "body"].into_iter();
    for (name, text) in named.zip(texts.each()) {
        put(out, &format!("{name}: {text}"));
    }
}
