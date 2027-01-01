//! Whether one text can stand for what two projects say (V2.5 D5 US3).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{NodeId, RedactionValues};
use svapna_provider::{Message, Part, Role as Says};
use svapna_store::ChatId;

use crate::DreamError;
use crate::asking::{Got, ask};
use crate::budget::Phase;
use crate::caller::{Ask, Caller, Role, Stop};
use crate::debate::{
    Alone, holds_secret, is_typed, is_well_formed, lets_act_alone, names_an_action, put_texts,
};
use crate::grouping::{Texts, digest};
use crate::numbers::ANSWER_TOKENS;
use crate::reading::parse;
use crate::run::Trace;

/// The version of the text, of what it shows and of the rules on its answer.
pub const LOGIC: &str = "1";

const TEXT: &str = include_str!("../../prompts/both.md");
pub(crate) const SCHEMA: &str = include_str!("../../prompts/both-schema.json");
const THINKING: &str = "medium";

/// One of the two.
#[derive(Debug, Clone, Copy)]
pub struct Half<'a> {
    /// The memory or candidate.
    pub id: &'a NodeId,
    /// Its texts.
    pub texts: &'a Texts,
    /// What the user typed for it, as far as it is kept.
    pub typed: &'a [&'a str],
    /// Whether only the user can let it go live (AF7).
    pub held: bool,
    /// The chats its words are from.
    pub chats: &'a [ChatId],
}

/// The text that stands for both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    /// It.
    pub texts: Texts,
    /// Whether only the user can let it go live.
    pub held: bool,
}

/// How the question ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// With one text for both.
    Yes(Shared),
    /// No text stands for both, or the one that was given failed a check (T5).
    No,
    /// Without an answer that can be used.
    Failed,
    /// The budget has no room for it tonight.
    NoRoom,
    /// The night ends here.
    Stop(Stop),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Word {
    Yes,
    No,
}

#[derive(Serialize, Deserialize)]
struct Written {
    title: String,
    summary: String,
    open_when: String,
    body: String,
}

#[derive(Serialize, Deserialize)]
struct Answered {
    answer: Word,
    #[serde(deserialize_with = "Option::deserialize")]
    memory: Option<Written>,
}

/// What is sent of the two, after the instruction.
#[must_use]
pub fn text(halves: [&Texts; 2]) -> String {
    let mut out = String::new();
    for (at, texts) in halves.into_iter().enumerate() {
        out.push_str(["[m1 | memory]\n", "[m2 | memory]\n"][at]);
        put_texts(&mut out, texts);
    }
    out
}

/// Asks about the two.
/// # Errors
/// Dream state can't be read or written.
pub async fn one_for_both(
    caller: &mut Caller<'_>,
    halves: [Half<'_>; 2],
    values: &RedactionValues,
) -> Result<Said, DreamError> {
    let texts = halves.map(|half| half.texts);
    if holds_secret(texts.iter().flat_map(|texts| texts.each()), values) {
        return Ok(Said::No);
    }
    let text = text(texts);
    let [one, other] = halves.map(|half| half.id);
    let key = format!("o:{one}:{other}:{}:{LOGIC}", digest([TEXT, &*text]));
    let mut chats: Vec<ChatId> = halves.iter().flat_map(|half| half.chats).cloned().collect();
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
    let keep = |text: &str| keep(text, &halves, values);
    let kept = match ask(caller, &question, bytes, &keep).await? {
        Got::Good(kept) => kept,
        Got::Failed => return Ok(Said::Failed),
        Got::NoRoom => return Ok(Said::NoRoom),
        Got::Stop(stop) => return Ok(Said::Stop(stop)),
    };
    let texts = kept.get("texts").cloned().unwrap_or_default();
    let Ok(texts) = serde_json::from_value::<Option<Texts>>(texts) else {
        return Ok(Said::Failed);
    };
    Ok(texts.map_or(Said::No, |texts| {
        let held = halves.iter().any(|half| half.held) || is_held(&texts);
        Said::Yes(Shared { texts, held })
    }))
}

/// AF7 for the one text.
fn is_held(texts: &Texts) -> bool {
    names_an_action(texts) || lets_act_alone(texts) == Alone::Negated
}

/// AF3 for the one text; a command has to stand in what the user typed in each of the two projects (N2).
fn is_sound(texts: &Texts, halves: &[Half<'_>; 2], values: &RedactionValues) -> bool {
    is_well_formed(texts)
        && lets_act_alone(texts) != Alone::Bare
        && !holds_secret(texts.each(), values)
        && halves.iter().all(|half| is_typed(texts, half.typed))
}

/// What to keep of an answer: the text when it is good, nothing of one that failed a check; none for a bad answer.
fn keep(
    text: &str,
    halves: &[Half<'_>; 2],
    values: &RedactionValues,
) -> Option<Map<String, Value>> {
    let Answered { answer, memory } = parse(text).ok()?;
    let texts = match (answer, memory) {
        (Word::Yes, Some(memory)) => Some(Texts {
            title: memory.title,
            summary: memory.summary,
            open_when: memory.open_when,
            body: memory.body.trim_end().to_owned(),
        }),
        (Word::Yes, None) | (Word::No, Some(_)) => return None,
        (Word::No, None) => None,
    };
    let texts = texts.filter(|texts| is_sound(texts, halves, values));
    let texts = serde_json::to_value(texts).ok()?;
    Some(Map::from_iter([("texts".to_owned(), texts)]))
}
