//! One question about words of the user that may contradict a memory, on the bench or live (V2.5 D5 BE4, CF5).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{Evidence, NodeId, RedactionValues, Source};
use svapna_provider::{Message, Part, Role as Says};
use svapna_store::ChatId;

use crate::DreamError;
use crate::asking::{Got, ask};
use crate::budget::Phase;
use crate::caller::{Ask, Caller, Role, Stop};
use crate::change::Origin;
use crate::debate::{Quotation, block, holds_secret, put_source, put_texts, stands_in};
use crate::grouping::{Proof, Texts, digest};
use crate::numbers::ANSWER_TOKENS;
use crate::reading::parse;
use crate::run::Trace;

/// The version of the text, of what it shows and of the rules on its answer.
pub const LOGIC: &str = "2";

const TEXT: &str = include_str!("../../prompts/check.md");
pub(crate) const SCHEMA: &str = include_str!("../../prompts/check-schema.json");
const THINKING: &str = "medium";

/// What the question shows.
#[derive(Debug, Clone, Copy)]
pub struct Doubt<'a> {
    /// The memory.
    pub memory: &'a NodeId,
    /// Its texts.
    pub texts: &'a Texts,
    /// Its evidence, of the one project the words are from (N18).
    pub evidence: &'a [&'a Evidence],
    /// The user's typed words against it.
    pub against: &'a [&'a Proof],
}

/// What the validator says of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    /// They don't contradict the memory.
    Keep,
    /// They do.
    Drop,
    /// Nobody can tell.
    Unclear,
}

#[derive(Serialize, Deserialize)]
struct Answered {
    answer: Answer,
    citations: Vec<Quotation>,
}

/// How a question ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// With an answer.
    Said(Answer),
    /// Without one that can be used.
    Failed,
    /// One of the texts holds a secret, so nothing was sent.
    Secret,
    /// The budget has no room for it tonight.
    NoRoom,
    /// The night ends here.
    Stop(Stop),
}

impl Doubt<'_> {
    /// What is sent, after the instruction.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::from("[m1 | memory]\n");
        put_texts(&mut out, self.texts);
        for (at, item) in self.evidence.iter().enumerate() {
            let (id, origin) = (format!("s{}", at + 1), said_by(item.source));
            let day = item.date.as_str();
            if let Some(question) = &item.question {
                let _ = writeln!(out, "[{id} | {origin} | {day}]");
                block(&mut out, "the agent had asked", question);
                block(&mut out, "the user answered", &item.snippet);
            } else {
                block(&mut out, &format!("{id} | {origin} | {day}"), &item.snippet);
            }
        }
        for (id, proof) in self.words() {
            put_source(&mut out, &id, proof, "contradicts | ");
        }
        out
    }

    fn words(&self) -> BTreeMap<String, &Proof> {
        let words = self.against.iter().filter(|proof| proof.words.is_some());
        let named = words.enumerate();
        named
            .map(|(at, proof)| (format!("x{}", at + 1), *proof))
            .collect()
    }

    fn holds_secret(&self, values: &RedactionValues) -> bool {
        let evidence = self.evidence.iter();
        let evidence = evidence.flat_map(|item| [Some(&*item.snippet), item.question.as_deref()]);
        let words = self.against.iter().filter_map(|proof| proof.words.as_ref());
        let words = words.flat_map(|words| words.snippet.texts().chain(words.question.as_deref()));
        let texts = self.texts.each().into_iter();
        holds_secret(texts.chain(evidence.flatten()).chain(words), values)
    }

    /// What to keep of an answer; none for one that can't be used: a `drop` rests on words the user typed against it.
    fn keep(&self, text: &str) -> Option<Map<String, Value>> {
        let answered: Answered = parse(text).ok()?;
        let words = self.words();
        let evidence = self.evidence.iter().enumerate();
        let evidence: BTreeMap<String, &&Evidence> = evidence
            .map(|(at, item)| (format!("s{}", at + 1), item))
            .collect();
        let mut rests = false;
        for Quotation { message, quote } in &answered.citations {
            if let Some(proof) = words.get(message) {
                let own = proof.words.as_ref()?;
                if !own.snippet.texts().any(|text| stands_in(quote, text)) {
                    return None;
                }
                rests |= proof.origin == Origin::Typed;
            } else {
                let item = evidence.get(message)?;
                let mut own = [Some(&*item.snippet), item.question.as_deref()].into_iter();
                if !own.any(|text| text.is_some_and(|text| stands_in(quote, text))) {
                    return None;
                }
            }
        }
        if answered.answer == Answer::Drop && !rests {
            return None;
        }
        // The quotes themselves aren't kept: nothing reads them again.
        let answer = serde_json::to_value(answered.answer).ok()?;
        Some(Map::from_iter([("answer".to_owned(), answer)]))
    }

    /// Asks it.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn ask(
        &self,
        caller: &mut Caller<'_>,
        values: &RedactionValues,
    ) -> Result<Checked, DreamError> {
        if self.holds_secret(values) {
            return Ok(Checked::Secret);
        }
        let text = self.text();
        let key = format!("c:{}:{}:{LOGIC}", self.memory, digest([TEXT, &*text]));
        let chats = self.against.iter().filter_map(|proof| proof.chat());
        let mut chats: Vec<ChatId> = chats.cloned().collect();
        chats.sort_by_key(ToString::to_string);
        chats.dedup();
        let bytes = TEXT.len() + SCHEMA.len() + text.len();
        let messages = [Message {
            role: Says::User,
            parts: vec![Part::Text {
                text,
                provider: None,
            }],
        }];
        let question = Ask {
            role: Role::Dream,
            phase: Phase::Debate,
            trace: Trace::Debates,
            key: &key,
            chats: &chats,
            system: TEXT,
            messages: &messages,
            thinking: Some(THINKING),
            output_limit: ANSWER_TOKENS,
            schema: Some(SCHEMA),
        };
        Ok(
            match ask(caller, &question, bytes, &|text| self.keep(text)).await? {
                Got::Good(kept) => {
                    let answer = kept.get("answer").cloned().unwrap_or_default();
                    serde_json::from_value(answer).map_or(Checked::Failed, Checked::Said)
                }
                Got::Failed => Checked::Failed,
                Got::NoRoom => Checked::NoRoom,
                Got::Stop(stop) => Checked::Stop(stop),
            },
        )
    }
}

const fn said_by(source: Source) -> &'static str {
    match source {
        Source::UserTyped => "typed by the user",
        Source::UserReply => "reply of the user",
        Source::UserPasted => "pasted by the user",
        Source::HarnessFact => "facts from svapna",
        Source::Repo | Source::ToolOutput => "from the repository",
    }
}
