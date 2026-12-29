//! The three answers of a debate, before any of them is believed (V2.5 D5 ANS, DB7).

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use svapna_memory::RedactionValues;

use super::case::Case;
use super::text::holds_secret;
use crate::grouping::Texts;
use crate::reading::{Kind, parse};

/// What stands where an argument held a secret (DB6).
pub(crate) const LEFT_OUT: &str = "[left out]";

/// Who answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Speaker {
    /// It writes the memory and speaks for it.
    Advocate,
    /// It speaks against it.
    Skeptic,
    /// It decides.
    Validator,
}

/// How far a text wants to reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reach {
    /// The candidate's project.
    Project,
    /// Every project.
    User,
}

impl Reach {
    /// Its word in the prompts.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::User => "user",
        }
    }
}

/// A whole memory as a model writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    /// What it is about.
    pub kind: Kind,
    /// How far it reaches.
    pub scope: Reach,
    /// The title.
    pub title: String,
    /// The summary.
    pub summary: String,
    /// When to open it.
    pub open_when: String,
    /// The body.
    pub body: String,
}

impl Written {
    /// Its four texts.
    #[must_use]
    pub fn texts(&self) -> Texts {
        Texts {
            title: self.title.clone(),
            summary: self.summary.clone(),
            open_when: self.open_when.clone(),
            body: self.body.trim_end().to_owned(),
        }
    }
}

/// The advocate's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advocated {
    /// The memory.
    pub memory: Written,
    /// Why it should be kept.
    pub argument: String,
}

/// The skeptic's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doubted {
    /// Why it shouldn't.
    pub argument: String,
}

/// What the validator decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The advocate's text.
    Accept,
    /// Its own text.
    AcceptWithRewrite,
    /// It may be true, and has to show again.
    NotYet,
    /// It isn't to be kept.
    Reject,
}

impl Verdict {
    /// Whether it keeps the memory.
    const fn accepts(self) -> bool {
        matches!(self, Self::Accept | Self::AcceptWithRewrite)
    }
}

/// Why; the words are the spec's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    /// No reason is needed.
    None,
    /// The words don't show that it lasts.
    NotShownLasting,
    /// It was meant for once.
    OneTimeByNature,
    /// It goes further than the words.
    TooBroad,
    /// It isn't for where it wants to be.
    WrongScope,
    /// A quote means something else.
    MisreadQuote,
    /// Nobody typed it.
    NotTheUsersWords,
    /// It is about the product being built.
    ProductDecision,
    /// It lets the agent do more.
    WidensPermission,
    /// The repository says so already.
    AlreadyInRepo,
    /// Nobody needs it.
    NotUseful,
    /// The evidence says otherwise.
    Contradicted,
}

impl ReasonCode {
    /// Its word.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::NotShownLasting => "not_shown_lasting",
            Self::OneTimeByNature => "one_time_by_nature",
            Self::TooBroad => "too_broad",
            Self::WrongScope => "wrong_scope",
            Self::MisreadQuote => "misread_quote",
            Self::NotTheUsersWords => "not_the_users_words",
            Self::ProductDecision => "product_decision",
            Self::WidensPermission => "widens_permission",
            Self::AlreadyInRepo => "already_in_repo",
            Self::NotUseful => "not_useful",
            Self::Contradicted => "contradicted",
        }
    }
}

/// Words that a verdict rests on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quotation {
    /// The source's id in the case.
    pub message: String,
    /// The words.
    pub quote: String,
}

/// The validator's answer.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a question of its own that the prompt asks"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Judged {
    /// What it decides.
    pub verdict: Verdict,
    /// Why.
    pub reason_code: ReasonCode,
    /// Its own text, for a rewrite.
    #[serde(deserialize_with = "or_null")]
    pub memory: Option<Written>,
    /// Whether the user's typed words state a lasting rule.
    pub standing_rule: bool,
    /// Whether a typed message says by itself what a reply agreed to.
    pub reply_supported: bool,
    /// Whether the user's typed words say it holds everywhere.
    pub everywhere: bool,
    /// Whether it makes the agent merge, push or publish.
    pub action_habit: bool,
    /// The shown memories that the user's typed words contradict.
    pub contradicts: Vec<String>,
    /// The words it rests on.
    pub citations: Vec<Quotation>,
}

/// A field that may be null, but not be missing.
fn or_null<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Written>, D::Error> {
    Option::deserialize(from)
}

/// An answer as the trace keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kept<T> {
    /// It passed.
    Answer(T),
    /// Its memory held a secret, so nothing of it was kept.
    Secret,
}

impl<T: Serialize + for<'de> Deserialize<'de>> Kept<T> {
    fn put(&self) -> Option<Map<String, Value>> {
        match json!({ "kept": self }) {
            Value::Object(fields) => Some(fields),
            _ => None,
        }
    }

    /// What was kept, when it is still in this form.
    pub(super) fn read(fields: &Map<String, Value>) -> Option<Self> {
        serde_json::from_value(fields.get("kept")?.clone()).ok()
    }
}

fn is_said(argument: &str) -> bool {
    !argument.trim().is_empty()
}

/// An argument without its secrets.
fn hidden(argument: String, values: &RedactionValues) -> String {
    if holds_secret([&*argument], values) {
        LEFT_OUT.to_owned()
    } else {
        argument
    }
}

/// What to keep of `text`; `None` for a bad answer. `advocated` is the text that a validator was given.
pub(super) fn keep(
    speaker: Speaker,
    text: &str,
    advocated: Option<&Written>,
    case: &Case<'_>,
    values: &RedactionValues,
) -> Option<Map<String, Value>> {
    match speaker {
        Speaker::Advocate => {
            let mut answer: Advocated = parse(text).ok()?;
            if !is_said(&answer.argument) {
                return None;
            }
            if holds_secret(answer.memory.texts().each(), values) {
                return Kept::<Advocated>::Secret.put();
            }
            answer.argument = hidden(answer.argument, values);
            Kept::Answer(answer).put()
        }
        Speaker::Skeptic => {
            let mut answer: Doubted = parse(text).ok()?;
            if !is_said(&answer.argument) {
                return None;
            }
            answer.argument = hidden(answer.argument, values);
            Kept::Answer(answer).put()
        }
        Speaker::Validator => {
            let mut answer: Judged = parse(text).ok()?;
            let is_echo = |own: &Written| advocated.is_some_and(|given| is_same(own, given));
            if answer.verdict.accepts() && answer.memory.as_ref().is_some_and(is_echo) {
                answer.verdict = Verdict::Accept;
                answer.memory = None;
            }
            if !is_sound(&answer, case) {
                return None;
            }
            let own = answer.memory.as_ref().map(Written::texts);
            let own = own.iter().flat_map(Texts::each);
            let quotes = answer.citations.iter().map(|one| &*one.quote);
            if holds_secret(own.chain(quotes), values) {
                return Kept::<Judged>::Secret.put();
            }
            Kept::Answer(answer).put()
        }
    }
}

/// Whether a validator only gave the advocate's text back, which may have lost its backticks on the way (DB7).
fn is_same(own: &Written, given: &Written) -> bool {
    let (texts, before) = (own.texts(), given.texts());
    let mut pairs = texts.each().into_iter().zip(before.each());
    (own.kind, own.scope) == (given.kind, given.scope)
        && pairs.all(|(text, before)| text == before || text == before.replace('`', ""))
}

/// Whether a verdict has its text, and names only what stands in the case (DB7).
fn is_sound(answer: &Judged, case: &Case<'_>) -> bool {
    let rewrites = answer.verdict == Verdict::AcceptWithRewrite;
    let mut cited = answer.citations.iter();
    answer.memory.is_some() == rewrites
        && answer
            .contradicts
            .iter()
            .all(|id| case.memory(id).is_some())
        && cited.all(|one| case.cite(&one.message, &one.quote).is_some())
}
