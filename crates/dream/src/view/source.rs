//! What a learning rests on, with who said it, as it is stored (V2.5 D10a SM2).

use std::borrow::Cow;

use svapna_memory::{Evidence, Hash, NodeFile, NodeId, Source as Said};
use svapna_protocol::{DreamSource, MemorySource};
use svapna_store::ChatId;

use super::View;
use crate::change::Origin;
use crate::debate::LEFT_OUT;
use crate::grouping::Proof;
use crate::reading::{Citation, Excerpt, Piece, mark};
use crate::state::Source;

/// How many places of a message are tried to find the chat of a memory's evidence, whose file has only a hash of it.
const SPANS: usize = 100;

impl View<'_> {
    /// The words of a source, or a mark when they hold a secret now.
    fn quoted(&self, text: &str) -> String {
        self.text(text).unwrap_or_else(|| LEFT_OUT.to_owned())
    }

    /// The sources of a candidate; one whose words went with the years isn't shown.
    pub(super) fn of_proofs(&self, proofs: &[Proof]) -> Vec<DreamSource> {
        let sources = proofs.iter().filter_map(|proof| {
            let words = proof.words.as_ref()?;
            let question = words.question.as_deref();
            Some(DreamSource {
                origin: origin_word(proof.origin),
                day: proof.day.as_str().to_owned(),
                chat: proof.chat().map(ToString::to_string),
                text: self.quoted(&joined(&words.snippet)),
                question: question.map(|question| self.quoted(question)),
            })
        });
        sources.collect()
    }

    /// The sources of what nobody has grouped yet.
    pub(super) fn of_citations(&self, citations: &[Citation], day: &str) -> Vec<DreamSource> {
        let sources = citations.iter().map(|cited| {
            let question = cited.question.as_deref();
            DreamSource {
                origin: origin_word(cited.origin),
                day: self.sent_on(cited).unwrap_or_else(|| day.to_owned()),
                chat: Some(cited.chat.to_string()),
                text: self.quoted(&joined(&cited.snippet)),
                question: question.map(|question| self.quoted(question)),
            }
        });
        sources.collect()
    }

    /// The evidence in a memory's file.
    pub(super) fn of_file(&self, node: &NodeFile) -> Vec<DreamSource> {
        let sources = node.evidence.iter().map(|item| {
            let question = item.question.as_deref();
            DreamSource {
                origin: source_word(item.source),
                day: item.date.as_str().to_owned(),
                chat: self.chat_of(&node.id, item).map(ToString::to_string),
                text: self.quoted(&item.snippet),
                question: question.map(|question| self.quoted(question)),
            }
        });
        sources.collect()
    }

    /// The chat a piece of evidence is from, when dream state still knows it.
    fn chat_of(&self, id: &NodeId, item: &Evidence) -> Option<&ChatId> {
        let sources = &self.known(id)?.sources;
        let found = sources.iter().find(|one| is_from(one, item.hash, SPANS));
        found.map(|one| &one.chat)
    }
}

pub(crate) fn is_from(source: &Source, hash: Hash, spans: usize) -> bool {
    let mut spans = 0..spans;
    let task = source.task.as_deref();
    task.is_some_and(|task| Evidence::hash_of_fact(&source.chat, task) == hash)
        || spans.any(|span| Evidence::hash_of_words(&source.chat, source.message, span) == hash)
}

/// How many bytes of text the sources have.
pub(super) fn size(sources: &[DreamSource]) -> usize {
    let sizes = sources
        .iter()
        .map(|one| one.text.len() + one.question.as_ref().map_or(0, String::len));
    sizes.sum()
}

/// What is kept of a text, with a mark for what isn't.
fn joined(excerpt: &Excerpt) -> String {
    let pieces = excerpt.0.iter().map(|piece| match piece {
        Piece::Text(text) => Cow::Borrowed(&**text),
        Piece::LeftOut(left) => Cow::Owned(mark(*left)),
    });
    pieces.collect::<Vec<_>>().join(" ")
}

const fn origin_word(origin: Origin) -> MemorySource {
    match origin {
        Origin::Typed => MemorySource::UserTyped,
        Origin::Reply => MemorySource::UserReply,
        Origin::Pasted => MemorySource::UserPasted,
        Origin::Agent => MemorySource::ToolOutput,
        Origin::Fact => MemorySource::HarnessFact,
    }
}

const fn source_word(source: Said) -> MemorySource {
    match source {
        Said::UserTyped => MemorySource::UserTyped,
        Said::UserPasted => MemorySource::UserPasted,
        Said::Repo => MemorySource::Repo,
        Said::ToolOutput => MemorySource::ToolOutput,
        Said::UserReply => MemorySource::UserReply,
        Said::HarnessFact => MemorySource::HarnessFact,
    }
}
