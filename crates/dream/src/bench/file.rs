//! The finished file of a memory that goes on the bench (V2.5 D5 BE1, D3 OPS2).

use svapna_memory::{
    Author, CodeRef, Date, Evidence, Format, Hash, Kind as FileKind, NodeFile, NodeId,
    RedactionValues, ScopeKind, Source, TextKind, Timestamp, check_text, escape_line, limits,
};
use svapna_store::ProjectId;

use crate::change::Origin;
use crate::debate::{Reach, holds_secret};
use crate::grouping::{Place, Proof, Texts};
use crate::reading::{Excerpt, Kind};
use crate::writer::with_evidence;

/// Who writes it, and when.
#[derive(Debug, Clone, Copy)]
pub struct Making<'a> {
    /// The time of the night.
    pub at: &'a Timestamp,
    /// Its day.
    pub day: &'a Date,
    /// The model of the validator.
    pub model: &'a str,
    /// The version of the dream's logic.
    pub dream_logic: &'a str,
    /// The values no memory may hold.
    pub values: &'a RedactionValues,
}

/// What it says, as a debate accepted it.
#[derive(Debug, Clone, Copy)]
pub struct Saying<'a> {
    /// Its texts.
    pub texts: &'a Texts,
    /// What it is about.
    pub kind: Kind,
    /// How far it reaches.
    pub reach: Reach,
    /// Whether the user stated it as a rule.
    pub stated: bool,
}

/// The file, with its evidence chosen from each project's sources; `code` is a pointer's place.
#[must_use]
pub fn file(
    id: &NodeId,
    says: &Saying<'_>,
    sources: &[(&ProjectId, &[Proof])],
    code: Option<(&ProjectId, CodeRef)>,
    making: &Making<'_>,
) -> NodeFile {
    let texts = says.texts;
    let node = NodeFile {
        format: Format::Two,
        id: id.clone(),
        title: texts.title.clone(),
        kind: file_kind(says.kind),
        scope: match says.reach {
            Reach::Project => ScopeKind::Project,
            Reach::User => ScopeKind::User,
        },
        summary: texts.summary.clone(),
        open_when: texts.open_when.clone(),
        links: Vec::new(),
        code_refs: code.iter().map(|(_, code)| code.clone()).collect(),
        pinned: false,
        protected: false,
        immune: false,
        stated: says.stated,
        holds: None,
        author: Author::Dream {
            model: Some(making.model.to_owned()),
            dream_logic: making.dream_logic.to_owned(),
        },
        created: making.at.clone(),
        updated: making.at.clone(),
        evidence: Vec::new(),
        body: body(&texts.body),
    };
    let mut items: Vec<Evidence> = sources
        .iter()
        .flat_map(|(project, proofs)| evidence(project, proofs, says.kind, making.values))
        .collect();
    items.extend(code.map(|(project, code)| in_the_code(project, &code, making.day)));
    with_evidence(&node, &items)
}

/// The evidence that these sources of a project give a memory of this kind, in the order they were sent.
#[must_use]
pub fn evidence(
    project: &ProjectId,
    proofs: &[Proof],
    kind: Kind,
    values: &RedactionValues,
) -> Vec<Evidence> {
    let mut proofs: Vec<&Proof> = proofs.iter().filter(|one| one.counts_for(kind)).collect();
    proofs.sort_by(|a, b| a.when().cmp(&b.when()));
    let items = proofs.into_iter().filter_map(|proof| {
        let words = proof.words.as_ref()?;
        let question = words.question.as_deref();
        let source = match proof.origin {
            Origin::Typed => Source::UserTyped,
            Origin::Reply => Source::UserReply,
            Origin::Pasted => Source::UserPasted,
            Origin::Fact => Source::HarnessFact,
            Origin::Agent => return None,
        };
        let asked = question.filter(|_| source == Source::UserReply);
        let item = Evidence {
            date: proof.day.clone(),
            hash: hash_of(project, proof),
            source,
            project: project.clone(),
            snippet: line(&part(&words.snippet), limits::SNIPPET),
            question: asked.map(|text| line(text, limits::QUESTION)),
        };
        let texts = [Some(&*item.snippet), item.question.as_deref()];
        let is_empty = texts.iter().flatten().any(|text| text.is_empty());
        let is_reply = source == Source::UserReply;
        let is_whole = !is_empty && is_reply == item.question.is_some();
        (is_whole && !holds_secret(texts.into_iter().flatten(), values)).then_some(item)
    });
    items.collect()
}

fn hash_of(project: &ProjectId, proof: &Proof) -> Hash {
    match &proof.place {
        Place::Chat {
            chat,
            task: Some(task),
            ..
        } if proof.origin == Origin::Fact => Evidence::hash_of_fact(chat, task),
        Place::Chat {
            chat,
            message,
            span,
            ..
        } => Evidence::hash_of_words(chat, *message, *span),
        Place::Line { item } => Evidence::hash_of_item(project, item.as_str()),
    }
}

/// That the place was on the default branch, which is what a pointer rests on (D3 CK2).
fn in_the_code(project: &ProjectId, code: &CodeRef, day: &Date) -> Evidence {
    let place = format!("{}:repo:{}:{}", project.as_str(), code.commit, code.path);
    Evidence {
        date: day.clone(),
        hash: Hash::of(&[place.as_bytes()]),
        source: Source::Repo,
        project: project.clone(),
        snippet: line(&code.path, limits::SNIPPET),
        question: None,
    }
}

/// The part of the words that is around the quote: what comes after a gap is, or else their beginning (D4 OUT11).
fn part(words: &Excerpt) -> String {
    let texts: Vec<&str> = words.texts().collect();
    match *texts.as_slice() {
        [] => String::new(),
        [only] => only.to_owned(),
        [.., last] => {
            let extra = last.chars().count().saturating_sub(limits::SNIPPET);
            last.chars().skip(extra / 2).collect()
        }
    }
}

/// One line of at most `most` characters that a memory may hold.
fn line(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = if check_text(&text, TextKind::Line).is_err() {
        escape_line(&text)
    } else {
        text
    };
    let cut: String = text.chars().take(most).collect();
    cut.trim_end().to_owned()
}

fn body(text: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    }
}

/// The kind of memory such a claim becomes.
pub(crate) const fn file_kind(kind: Kind) -> FileKind {
    match kind {
        Kind::Preference => FileKind::UserPreference,
        Kind::Behavior => FileKind::Behavior,
        Kind::Convention => FileKind::ProjectConvention,
        Kind::Pointer => FileKind::ProjectPointer,
        Kind::AiFailure => FileKind::AiFailure,
    }
}
