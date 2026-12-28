//! The questions about a part, a task and the form itself; nothing of an answer is stored before it is checked (D4 CA, RD6, R5).

use std::slice;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use serde_json::{Map, Value};
use svapna_memory::RedactionValues;
use svapna_provider::{Message, Part, Role as Speaker};
use svapna_store::ChatId;

use super::answer::Cause;
use super::chat::{Chat, Task};
use super::check::{Checked, Lost, Observation, Reason, check_and_tell, check_blame};
use super::prompt::{
    ANSWER_SCHEMA, ANSWER_TOKENS, BLAME, BLAME_SCHEMA, BLAME_TOKENS, INSTRUCTIONS, LOGIC, PROBE,
    THINKING,
};
use super::render::{Form, Input};
use crate::DreamError;
use crate::budget::Phase;
use crate::caller::{Ask, Asked, Caller, Reply, Role, Stop};
use crate::run::Trace;
use crate::state::Blame;
use crate::told::Noticed;

/// The most bytes of a stored answer; a trace line ends at 256 KiB and has a few fields of its own (CA3).
const LINE: usize = 250 * 1024;

/// The provider's word for an answer that ended by itself.
pub(crate) const WHOLE: &str = "STOP";

/// How the questions about a part or a task ended.
pub(super) enum Ended<T> {
    /// An answer was kept.
    Good(T),
    /// Answers came, or a block, and none can be used.
    Failed,
    /// The provider turned the request itself away.
    Refused,
    /// The chat was deleted meanwhile (R6).
    Gone,
    /// No more questions now, and no fault of the part.
    Stop(Stop),
}

/// What the checks need beside the answer.
pub(super) struct Checks<'a> {
    pub(super) chat: &'a Chat,
    pub(super) values: &'a RedactionValues,
    pub(super) exists: &'a (dyn Fn(&str) -> bool + Send + Sync),
    pub(super) is_gone: &'a (dyn Fn() -> bool + Send + Sync),
}

/// What stays the same in every question of one kind.
struct Kind {
    system: &'static str,
    schema: &'static str,
    output_limit: u32,
}

const READ: Kind = Kind {
    system: INSTRUCTIONS,
    schema: ANSWER_SCHEMA,
    output_limit: ANSWER_TOKENS,
};

const WRONG: Kind = Kind {
    system: BLAME,
    schema: BLAME_SCHEMA,
    output_limit: BLAME_TOKENS,
};

/// Asks one question, with low thinking and one message.
async fn ask(
    caller: &mut Caller<'_>,
    (form, key, chats, text): (&Kind, &str, &[ChatId], &str),
    keep: &(dyn Fn(&Reply) -> Option<Map<String, Value>> + Sync),
) -> Result<Asked, DreamError> {
    let messages = [Message {
        role: Speaker::User,
        parts: vec![Part::Text {
            text: text.to_owned(),
            provider: None,
        }],
    }];
    let question = Ask {
        role: Role::Dream,
        phase: Phase::Read,
        trace: Trace::Observations,
        key,
        chats,
        system: form.system,
        messages: &messages,
        thinking: Some(THINKING),
        output_limit: form.output_limit,
        schema: Some(form.schema),
    };
    caller.ask(&question, keep).await
}

/// Asks about a part: with its whole text, again after an answer that can't be used, and with the short text after a block or a refusal (CA2, RD6).
pub(super) async fn part(
    caller: &mut Caller<'_>,
    [whole, typed]: [&Input; 2],
    checks: &Checks<'_>,
) -> Result<Ended<Map<String, Value>>, DreamError> {
    let chat = &checks.chat.id;
    let key = format!("a:{chat}:{}:{LOGIC}", whole.part().start());
    let mut form = Form::Whole;
    let (mut unusable, mut answered) = (0, false);
    let mut turned_away = Ended::Failed;
    loop {
        let input = if form == Form::Whole { whole } else { typed };
        if input.is_empty() {
            return Ok(turned_away);
        }
        if (checks.is_gone)() {
            return Ok(Ended::Gone);
        }
        let (gone, whole_answer) = (AtomicBool::new(false), AtomicBool::new(false));
        let teller = caller.teller();
        let tell = |lost: Lost<'_>, reason: Reason| teller.tell(|| told(chat, lost, reason));
        let keep = |reply: &Reply| {
            whole_answer.store(true, Relaxed);
            if (checks.is_gone)() {
                gone.store(true, Relaxed);
                return None;
            }
            if reply.finish != WHOLE {
                return None;
            }
            let own = (checks.chat, checks.values);
            let checked = check_and_tell(&reply.text, input, own, checks.exists, LOGIC, &tell);
            let checked = checked.ok()?;
            let read = checked.observations.iter().map(Some).chain([None]);
            read.for_each(|one| teller.tell(|| kept(chat, one)));
            line(checked, *input.part().end())
        };
        let question = (&READ, &*key, slice::from_ref(chat), input.text());
        turned_away = match ask(caller, question, &keep).await? {
            Asked::Good(kept) => return Ok(Ended::Good(kept)),
            Asked::Stop(stop) => return Ok(Ended::Stop(stop)),
            Asked::Bad if gone.load(Relaxed) => return Ok(Ended::Gone),
            Asked::Bad if whole_answer.load(Relaxed) => {
                (unusable, answered) = (unusable + 1, true);
                if unusable == 2 {
                    return Ok(Ended::Failed);
                }
                continue;
            }
            Asked::Bad => Ended::Failed,
            // An answer or a block before it shows that the form itself is fine.
            Asked::Failed if answered => Ended::Failed,
            Asked::Failed => Ended::Refused,
        };
        answered |= !matches!(turned_away, Ended::Refused);
        if form == Form::Typed {
            return Ok(turned_away);
        }
        form = Form::Typed;
    }
}

/// The stored fields; observations that don't fit in a line are left out from the end and counted (CA3).
fn line(mut checked: Checked, to: u64) -> Option<Map<String, Value>> {
    while serde_json::to_vec(&checked).ok()?.len() > LINE && checked.observations.pop().is_some() {
        *checked.trimmed.entry(Reason::TooLong).or_default() += 1;
    }
    let Value::Object(mut fields) = serde_json::to_value(checked).ok()? else {
        return None;
    };
    fields.insert("to".to_owned(), to.into());
    Some(fields)
}

/// Asks once whether the provider takes the form at all; `Good` when it answered in any way (RD6).
pub(super) async fn probe(caller: &mut Caller<'_>) -> Result<Ended<()>, DreamError> {
    let key = format!("p:{LOGIC}");
    let asked = ask(caller, (&READ, &key, &[], PROBE), &|_| Some(Map::new()));
    Ok(match asked.await? {
        Asked::Good(_) => Ended::Good(()),
        // A blocked answer is one too, so a run that goes on doesn't pay for a second probe.
        Asked::Bad => {
            let run = caller.run();
            run.append(Trace::Observations, &key, &[], Map::new())?;
            Ended::Good(())
        }
        Asked::Failed => Ended::Refused,
        Asked::Stop(stop) => Ended::Stop(stop),
    })
}

/// The cause when an answer came and names none that can be used: it blames nobody (R5).
pub(super) const UNCLEAR: Blame = Blame {
    cause: Cause::Unclear,
    node: None,
};

/// Asks once what made `task` go wrong; `later` is the message that `input` ends with (R5).
pub(super) async fn blame(
    caller: &mut Caller<'_>,
    input: &Input,
    (task, later): (&Task, Option<u64>),
    checks: &Checks<'_>,
) -> Result<Ended<Blame>, DreamError> {
    if (checks.is_gone)() {
        return Ok(Ended::Gone);
    }
    let gone = AtomicBool::new(false);
    let keep = |reply: &Reply| {
        if (checks.is_gone)() {
            gone.store(true, Relaxed);
            return None;
        }
        let is_whole = reply.finish == WHOLE;
        let found = is_whole.then(|| check_blame(&reply.text, input, checks.chat, task, later));
        fields(&found.flatten().unwrap_or(UNCLEAR))
    };
    let chat = slice::from_ref(&checks.chat.id);
    let key = blame_key(&task.id);
    Ok(
        match ask(caller, (&WRONG, &key, chat, input.text()), &keep).await? {
            Asked::Good(kept) => {
                let blame = serde_json::from_value(Value::Object(kept));
                Ended::Good(blame.unwrap_or(UNCLEAR))
            }
            Asked::Bad if gone.load(Relaxed) => Ended::Gone,
            Asked::Bad => Ended::Failed,
            Asked::Failed => Ended::Refused,
            Asked::Stop(stop) => Ended::Stop(stop),
        },
    )
}

/// Notes that the question about `task` has had its turn, so that nobody pays for it again.
pub(super) fn no_blame(
    caller: &Caller<'_>,
    chat: &ChatId,
    task: &str,
) -> Result<Blame, DreamError> {
    let fields = fields(&UNCLEAR).unwrap_or_default();
    let run = caller.run();
    run.append(
        Trace::Observations,
        &blame_key(task),
        slice::from_ref(chat),
        fields,
    )?;
    Ok(UNCLEAR)
}

fn blame_key(task: &str) -> String {
    format!("b:{task}:{LOGIC}")
}

fn fields(blame: &Blame) -> Option<Map<String, Value>> {
    match serde_json::to_value(blame).ok()? {
        Value::Object(fields) => Some(fields),
        _ => None,
    }
}

fn told(chat: &ChatId, lost: Lost<'_>, reason: Reason) -> Noticed {
    let (chat, rule) = (chat.clone(), reason.rule());
    match lost {
        Lost::Said(text) => Noticed::NotKept {
            chat,
            text: text.to_owned(),
            rule,
        },
        Lost::Blamed(memory) => Noticed::NotBlamed {
            chat,
            memory: memory.to_owned(),
            rule,
        },
    }
}

fn kept(chat: &ChatId, observation: Option<&Observation>) -> Noticed {
    Noticed::Kept {
        chat: chat.clone(),
        observation: observation.cloned().map(Box::new),
    }
}
