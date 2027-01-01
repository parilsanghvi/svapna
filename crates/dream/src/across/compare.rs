//! Which preferences and habits of two projects say the same (V2.5 D5 US2).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use svapna_memory::{NodeId, RedactionValues};
use svapna_provider::{Message, Part, Role as Says};
use svapna_store::{ChatId, ProjectId};

use crate::DreamError;
use crate::asking::{Got, ask};
use crate::budget::Phase;
use crate::caller::{Ask, Caller, Role, Stop};
use crate::debate::holds_secret;
use crate::grouping::{digest, word};
use crate::numbers::{ANSWER_TOKENS, LINES};
use crate::reading::{Kind, parse};
use crate::run::Trace;

/// The version of the text, of what it shows and of the rules on its answer.
pub const LOGIC: &str = "1";

const TEXT: &str = include_str!("../../prompts/compare.md");
pub(crate) const SCHEMA: &str = include_str!("../../prompts/compare-schema.json");
const THINKING: &str = "low";

/// Something one project knows of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trait {
    /// The memory or candidate.
    pub id: NodeId,
    /// Its project.
    pub project: ProjectId,
    /// A preference or a behaviour.
    pub kind: Kind,
    /// Its title and summary, or its claim.
    pub text: String,
    /// When it was made, RFC 3339 in UTC.
    pub made: String,
    /// The chats it rests on.
    pub chats: Vec<ChatId>,
    /// What stands for it as it is now; another one means that it is new.
    pub mark: String,
}

/// How the comparison ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compared {
    /// With these pairs, the smaller id first; and the marks of all that was shown.
    Pairs(BTreeSet<[NodeId; 2]>, BTreeSet<String>),
    /// Without an answer that can be used.
    Failed,
    /// There is nothing to compare, or the budget has no room for it tonight.
    Nothing,
    /// The night ends here.
    Stop(Stop),
}

/// The lines of the call: the newest, and only kinds that two projects have (N8).
#[must_use]
pub fn shown(mut all: Vec<Trait>, values: &RedactionValues) -> Vec<Trait> {
    all.retain(|one| {
        matches!(one.kind, Kind::Preference | Kind::Behavior) && !holds_secret([&*one.text], values)
    });
    all.sort_by(|a, b| (Reverse(&a.made), &a.id).cmp(&(Reverse(&b.made), &b.id)));
    all.truncate(LINES);
    let mut projects: BTreeMap<&str, BTreeSet<ProjectId>> = BTreeMap::new();
    for one in &all {
        let of_kind = projects.entry(word(one.kind)).or_default();
        of_kind.insert(one.project.clone());
    }
    let shared: BTreeSet<&str> = projects
        .into_iter()
        .filter(|(_, projects)| projects.len() > 1)
        .map(|(kind, _)| kind)
        .collect();
    all.retain(|one| shared.contains(word(one.kind)));
    all
}

/// What is sent of them, after the instruction.
#[must_use]
pub fn text(shown: &[Trait]) -> String {
    let mut names: Vec<&ProjectId> = Vec::new();
    let mut out = String::new();
    for (at, one) in shown.iter().enumerate() {
        let known = names.iter().position(|project| **project == one.project);
        let project = known.unwrap_or_else(|| {
            names.push(&one.project);
            names.len() - 1
        });
        let text = one.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (id, project, kind) = (at + 1, project + 1, word(one.kind));
        let _ = writeln!(out, "u{id} | p{project} | {kind} | {text}");
    }
    out
}

/// Compares what [`shown`] left; `before` are the marks of the last comparison, and it is only made when something is new since.
/// # Errors
/// Dream state can't be read or written.
pub async fn compare(
    caller: &mut Caller<'_>,
    shown: &[Trait],
    before: &BTreeSet<String>,
) -> Result<Compared, DreamError> {
    let marks: BTreeSet<String> = shown.iter().map(|one| one.mark.clone()).collect();
    if marks.is_subset(before) {
        return Ok(Compared::Nothing);
    }
    let text = text(shown);
    let ids = shown.iter().map(|one| one.id.as_str());
    let key = format!(
        "x:{}:{LOGIC}",
        digest([TEXT, &*text].into_iter().chain(ids))
    );
    let mut chats: Vec<ChatId> = shown.iter().flat_map(|one| &one.chats).cloned().collect();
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
        phase: Phase::Read,
        trace: Trace::Debates,
        key: &key,
        chats: &chats,
        system: TEXT,
        messages: &messages,
        thinking: Some(THINKING),
        output_limit: ANSWER_TOKENS,
        schema: Some(SCHEMA),
    };
    let kept = match ask(caller, &question, bytes, &|text| keep(text, shown)).await? {
        Got::Good(kept) => kept,
        Got::Failed => return Ok(Compared::Failed),
        Got::NoRoom | Got::Stop(Stop::Share) => return Ok(Compared::Nothing),
        Got::Stop(stop) => return Ok(Compared::Stop(stop)),
    };
    let pairs = kept.get("pairs").cloned().unwrap_or_default();
    let Ok(pairs) = serde_json::from_value::<Vec<[String; 2]>>(pairs) else {
        return Ok(Compared::Failed);
    };
    let pairs = pairs.iter().map(|[one, other]| {
        let mut pair = [NodeId::parse(one)?, NodeId::parse(other)?];
        pair.sort();
        Some(pair)
    });
    Ok(match pairs.collect::<Option<_>>() {
        Some(pairs) => Compared::Pairs(pairs, marks),
        None => Compared::Failed,
    })
}

#[derive(Deserialize)]
struct Answered {
    pairs: Vec<[String; 2]>,
}

/// The pairs with their real ids; none when one of them can't be right.
fn keep(text: &str, shown: &[Trait]) -> Option<Map<String, Value>> {
    let Answered { pairs } = parse(text).ok()?;
    let find = |id: &str| {
        let at: usize = id.strip_prefix('u')?.parse().ok()?;
        let one = shown.get(at.checked_sub(1)?)?;
        (id == format!("u{at}")).then_some(one)
    };
    let pairs = pairs.iter().map(|[one, other]| {
        let (one, other) = (find(one)?, find(other)?);
        let is_pair = one.project != other.project && one.kind == other.kind;
        is_pair.then(|| [one.id.to_string(), other.id.to_string()])
    });
    let pairs = pairs.collect::<Option<Vec<_>>>()?;
    Some(Map::from_iter([("pairs".to_owned(), json!(pairs))]))
}
