//! The text a model gets of a part of a chat, byte for byte, and what each id in it stands for (D4 IN, RD6).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::iter;
use std::ops::{Range, RangeInclusive};

use svapna_memory::{NodeId, escape_line};
use svapna_store::ProjectId;

use super::chat::{Chat, Outline, Said, Task, memories_in};
use super::excerpt::{byte_at, ends, mark};
use super::lines::lines;
use crate::labels::{Question, Why};

/// The first and last characters kept of a longer typed span (IN4).
const TYPED: (usize, usize) = (3_000, 3_000);
/// Those of a pasted one.
const PASTED: (usize, usize) = (600, 0);
/// Those of an agent's text.
const AGENT: (usize, usize) = (0, 1_500);
/// Those of what the user typed to start a task that a question is about (IN5).
const REQUEST: (usize, usize) = (200, 0);
/// The most characters of a failed command.
const COMMAND: usize = 200;
/// The most characters of a facts line.
const FACTS: usize = 1_000;

/// What stands in place of a task that has no id in the part (IN9).
const ELSEWHERE: &str = "not in this part";

/// Finds the values that may not be shown: where each stands in a text, and the marker for it, in order and apart (IN8).
pub type Redact<'a> = &'a dyn Fn(&str) -> Vec<(Range<usize>, String)>;

/// What is shown of a memory (IN6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// Its title.
    pub title: String,
    /// Its summary.
    pub summary: String,
    /// When to open it.
    pub hint: String,
}

/// The memories that a project's tasks could have seen, as they were when the run started (IN6, S14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memories {
    /// The project.
    pub project: ProjectId,
    /// Its own memories and the user's.
    pub known: BTreeMap<NodeId, Known>,
}

/// The memories are another project's, so nothing is rendered (IN7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherProject;

/// Which of the two texts of a part (RD6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// All of IN4.
    Whole,
    /// Only what the user typed, the facts without commands, and the questions.
    Typed,
}

/// What an id of the text stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stands {
    /// A span of a user's message, by their places in the chat.
    Span { message: usize, span: usize },
    /// An agent's text.
    Agent(usize),
    /// A task's facts, and the part of the line that may be quoted (OUT3).
    Facts { task: usize, line: String },
}

/// A piece of the text that may be cited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) stands: Stands,
    /// The parts of the original that were sent as they are.
    pub(crate) sent: Vec<Range<usize>>,
}

/// One text for a model, and the list of its ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    part: RangeInclusive<u64>,
    text: String,
    pub(crate) blocks: BTreeMap<String, Block>,
    pub(crate) questions: BTreeMap<String, Question>,
    pub(crate) memories: BTreeSet<NodeId>,
    /// The texts of the chat in which a value was hidden, by the places of the message and the span.
    pub(crate) hidden: BTreeSet<(usize, usize)>,
}

impl Input {
    /// The messages it is about.
    #[must_use]
    pub fn part(&self) -> &RangeInclusive<u64> {
        &self.part
    }

    /// The text, which follows the instructions.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether there is nothing to ask about.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// A text as it is shown: its lines and marks, and which parts of the original stand in them.
#[derive(Debug, Clone)]
struct Body {
    lines: String,
    sent: Vec<Range<usize>>,
    /// Whether a value in it was hidden.
    hides: bool,
}

/// A chat whose texts are redacted and cut, ready to be put together.
pub struct Reading<'a> {
    chat: &'a Chat,
    questions: &'a dyn Fn(u64, u64) -> Vec<Question>,
    /// One for each message, with one body for each of its spans.
    messages: Vec<Vec<Body>>,
    hidden: BTreeSet<(usize, usize)>,
    /// One for each task: its commands, and how many there are.
    commands: Vec<(Vec<String>, usize)>,
    requests: BTreeMap<&'a str, String>,
    memories: BTreeMap<&'a NodeId, String>,
}

impl<'a> Reading<'a> {
    /// Hides what `redact` finds before anything is cut. `questions` gives D2's for the messages from one `seq` to another, and `requests` what started each earlier task they name.
    /// # Errors
    /// The memories aren't those of the chat's project.
    pub fn new(
        chat: &'a Chat,
        memories: &'a Memories,
        questions: &'a dyn Fn(u64, u64) -> Vec<Question>,
        requests: &'a BTreeMap<String, String>,
        redact: Redact<'_>,
    ) -> Result<Self, OtherProject> {
        if memories.project != chat.project {
            return Err(OtherProject);
        }
        let messages = chat.messages.iter().map(|message| match &message.said {
            Said::User(spans) => spans
                .iter()
                .map(|span| body(&span.text, redact, if span.typed { TYPED } else { PASTED }))
                .collect(),
            Said::Agent(text) => vec![body(text, redact, AGENT)],
        });
        let messages: Vec<Vec<Body>> = messages.collect();
        let bodies = messages.iter().enumerate().flat_map(|(message, bodies)| {
            let bodies = bodies.iter().enumerate();
            bodies.map(move |(span, body)| ((message, span), body))
        });
        let hidden = bodies.filter(|(_, body)| body.hides).map(|(at, _)| at);
        let commands = chat.tasks.iter().map(|task| {
            let all = task.outline.as_ref().map(|outline| &*outline.commands);
            let all = all.unwrap_or_default();
            let shown = all.iter().map(|command| {
                let mut shown = escape_line(&redacted(command, redact).0);
                shown.truncate(byte_at(&shown, COMMAND));
                shown
            });
            (shown.collect(), all.len())
        });
        let requests = requests
            .iter()
            .map(|(task, text)| (&**task, body(text, redact, REQUEST).lines));
        let shown = memories.known.iter().map(|(id, known)| {
            let mut lines = String::new();
            for (name, text) in [
                ("title", &known.title),
                ("summary", &known.summary),
                ("hint", &known.hint),
            ] {
                put(&mut lines, &format!("{name}: {}", redacted(text, redact).0));
            }
            (id, lines)
        });
        Ok(Self {
            chat,
            questions,
            hidden: hidden.collect(),
            messages,
            commands: commands.collect(),
            requests: requests.collect(),
            memories: shown.collect(),
        })
    }

    /// The chat it reads.
    #[must_use]
    pub fn chat(&self) -> &Chat {
        self.chat
    }

    /// The text of the messages in `part`, and after it what the user typed in the message `later`, if that isn't among them (R5).
    #[must_use]
    pub fn render_with(&self, part: &RangeInclusive<u64>, later: Option<u64>) -> Input {
        let mut input = self.render(part, Form::Whole);
        let messages = &self.chat.messages;
        let later = later.filter(|seq| !part.contains(seq));
        let at = later.and_then(|seq| messages.iter().position(|message| message.seq == seq));
        if let Some(at) = at.filter(|at| matches!(messages[*at].said, Said::User(_))) {
            let items = self.items(part).into_iter();
            let before = items.filter(|item| matches!(item, Item::Message(_)));
            self.put_message(&mut input, at, before.count() + 1, Form::Typed);
        }
        input
    }

    /// The text of the messages in `part`.
    #[must_use]
    pub fn render(&self, part: &RangeInclusive<u64>, form: Form) -> Input {
        let mut input = Input {
            part: part.clone(),
            text: String::new(),
            blocks: BTreeMap::new(),
            questions: BTreeMap::new(),
            memories: BTreeSet::new(),
            hidden: self.hidden.clone(),
        };
        if form == Form::Whole {
            for id in memories_in(self.chat, part) {
                if let Some(lines) = self.memories.get(&id) {
                    let _ = writeln!(input.text, "[memory {id}]");
                    input.text.push_str(lines);
                    input.memories.insert(id);
                }
            }
        }
        let mut names = BTreeMap::new();
        let mut number = 0;
        for item in self.items(part) {
            match item {
                Item::Message(message) => {
                    number += 1;
                    self.put_message(&mut input, message, number, form);
                }
                Item::Facts(task) => {
                    let id = format!("f{}", names.len() + 1);
                    self.put_facts(&mut input, task, &id, form);
                    names.insert(&*self.chat.tasks[task].id, id);
                }
            }
        }
        self.put_questions(&mut input, &names);
        input
    }

    /// What stands in the part, in order: an agent's text only where the user answered it or a task ended with it (IN4).
    fn items(&self, part: &RangeInclusive<u64>) -> Vec<Item> {
        let messages = &self.chat.messages;
        let mut chosen = BTreeSet::new();
        for (at, message) in messages.iter().enumerate() {
            if part.contains(&message.seq) && matches!(message.said, Said::User(_)) {
                chosen.insert(at);
                chosen.extend(
                    self.chat
                        .agent_before(message.seq)
                        .map(|(before, _)| before),
                );
            }
        }
        let mut items = Vec::new();
        for (at, task) in self.chat.tasks.iter().enumerate() {
            let Some(last) = task.last.filter(|_| task.ends_in(part)) else {
                continue;
            };
            let own = task.first..=last;
            let is_closing = |message: &super::chat::Message| {
                own.contains(&message.seq) && matches!(message.said, Said::Agent(_))
            };
            // One from before the part went out with the user's message after it, if there was one.
            let was_sent = |at: &usize| {
                let after = messages[*at..].iter();
                let mut before = after.take_while(|next| next.seq < *part.start());
                before.any(|next| matches!(next.said, Said::User(_)))
            };
            let closing = messages.iter().rposition(is_closing);
            chosen.extend(closing.filter(|at| !was_sent(at)));
            items.push((last, 1, Item::Facts(at)));
        }
        items.extend(
            chosen
                .into_iter()
                .map(|at| (messages[at].seq, 0, Item::Message(at))),
        );
        items.sort_by_key(|(seq, order, _)| (*seq, *order));
        items.into_iter().map(|(_, _, item)| item).collect()
    }

    fn put_message(&self, input: &mut Input, message: usize, number: usize, form: Form) {
        let bodies = &self.messages[message];
        let mut block = |id: String, origin: &str, stands: Stands, body: &Body| {
            let _ = writeln!(input.text, "[{id} | {origin}]");
            input.text.push_str(&body.lines);
            let sent = body.sent.clone();
            input.blocks.insert(id, Block { stands, sent });
        };
        match &self.chat.messages[message].said {
            Said::Agent(_) if form == Form::Typed => {}
            Said::Agent(_) => {
                let id = format!("m{number}");
                block(id, "the agent", Stands::Agent(message), &bodies[0]);
            }
            Said::User(spans) => {
                for (span, (own, body)) in spans.iter().zip(bodies).enumerate() {
                    if form == Form::Typed && !own.typed {
                        continue;
                    }
                    let origin = if own.typed {
                        "typed by the user"
                    } else {
                        "pasted by the user"
                    };
                    let letters = if spans.len() == 1 {
                        String::new()
                    } else {
                        letters(span)
                    };
                    let id = format!("m{number}{letters}");
                    block(id, origin, Stands::Span { message, span }, body);
                }
            }
        }
    }

    fn put_facts(&self, input: &mut Input, at: usize, id: &str, form: Form) {
        let task = &self.chat.tasks[at];
        let Some(outline) = &task.outline else {
            return;
        };
        let (commands, count) = &self.commands[at];
        let mut line = facts_line(task, outline, *count);
        line.truncate(byte_at(&line, FACTS));
        let mut shown = line.clone();
        if form == Form::Whole {
            let mut left = FACTS.saturating_sub(line.chars().count());
            for (at, command) in commands.iter().enumerate() {
                let more = format!("{}`{command}`", if at == 0 { ": " } else { ", " });
                let Some(rest) = left.checked_sub(more.chars().count()) else {
                    break;
                };
                left = rest;
                shown.push_str(&more);
            }
        }
        let _ = writeln!(input.text, "[{id} | facts from svapna]");
        put(&mut input.text, &shown);
        let block = Block {
            sent: iter::once(0..line.len()).collect(),
            stands: Stands::Facts { task: at, line },
        };
        input.blocks.insert(id.to_owned(), block);
    }

    fn put_questions(&self, input: &mut Input, names: &BTreeMap<&str, String>) {
        let name = |task: &str| names.get(task).map_or(ELSEWHERE, |name| &**name);
        let asked = (self.questions)(*input.part.start(), *input.part.end());
        for (at, question) in asked.into_iter().enumerate() {
            let id = format!("q{}", at + 1);
            let earlier = name(&question.earlier);
            let mut line = match question.why {
                Why::Overlap => {
                    let later = question.later.as_deref().map_or(ELSEWHERE, name);
                    format!(
                        "overlap: task {later} removed lines that an earlier task had put there. Earlier task: {earlier}."
                    )
                }
                Why::Kept => format!("kept: the user chose Keep for task {earlier}."),
            };
            let request = self.requests.get(&*question.earlier);
            if request.is_some() {
                line.push_str(" It began with:");
            }
            let _ = writeln!(input.text, "[{id} | facts from svapna]");
            put(&mut input.text, &line);
            input.text.extend(request.map(String::as_str));
            input.questions.insert(id, question);
        }
    }
}

enum Item {
    Message(usize),
    Facts(usize),
}

/// What a facts line names, in order.
const NAMES: [&str; 12] = [
    "label",
    "gate runs",
    "gate runs that failed",
    "loop guard stops",
    "discarded",
    "kept back",
    "undone",
    "files changed",
    "memories shown",
    "opened",
    "declared",
    "commands that failed twice or more",
];

/// Named only when there was one, before the commands (V2.6 MCP3 O3).
const OUTSIDE: &str = "outside calls that failed: ";

/// Whether `text` is a facts line as svapna makes one, without a command and maybe cut at its longest.
pub(crate) fn is_facts_line(text: &str) -> bool {
    let is_cut = text.chars().count() == FACTS;
    let mut parts: Vec<&str> = text.split("; ").collect();
    let before_commands = NAMES.len() - 1;
    if parts
        .get(before_commands)
        .is_some_and(|part| part.starts_with(OUTSIDE))
    {
        parts.remove(before_commands);
    }
    let is_plain = |value: &str| {
        let is_sign = |c: char| c.is_ascii_alphanumeric() || matches!(c, ',' | ' ');
        !value.is_empty() && value.chars().all(is_sign)
    };
    let mut named = parts.iter().zip(NAMES).enumerate();
    let is_last = |at: usize| is_cut && at + 1 == parts.len();
    (parts.len() == NAMES.len() || (is_cut && parts.len() < NAMES.len()))
        && named.all(|(at, (part, name))| {
            let value = part.strip_prefix(name);
            let value = value.and_then(|rest| rest.strip_prefix(": "));
            value.is_some_and(is_plain) || is_last(at)
        })
}

/// The words and numbers of a facts line, up to its commands (IN9).
fn facts_line(task: &Task, outline: &Outline, commands: usize) -> String {
    let yes = |is: bool| if is { "yes" } else { "no" };
    let list = |ids: &[NodeId]| {
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        if ids.is_empty() {
            "none".to_owned()
        } else {
            ids.join(", ")
        }
    };
    let outside = match outline.outside_failed {
        0 => String::new(),
        failed => format!("{OUTSIDE}{failed}; "),
    };
    format!(
        "label: {}; gate runs: {}; gate runs that failed: {}; loop guard stops: {}; discarded: {}; kept back: {}; undone: {}; files changed: {}; memories shown: {}; opened: {}; declared: {}; {outside}commands that failed twice or more: {commands}",
        outline.label.as_str(),
        outline.gate_runs,
        outline.failed_runs,
        outline.loop_stops,
        yes(outline.discarded),
        yes(outline.kept),
        yes(outline.undone),
        outline.files,
        list(&task.shown),
        list(&task.opened),
        list(&task.declared),
    )
}

/// `a` to `z`, then `aa` (IN9).
fn letters(at: usize) -> String {
    let mut left = at + 1;
    let mut letters = Vec::new();
    while left > 0 {
        left -= 1;
        letters.push(b'a' + u8::try_from(left % 26).unwrap_or(0));
        left /= 26;
    }
    letters
        .iter()
        .rev()
        .map(|&letter| char::from(letter))
        .collect()
}

/// Adds `text`, each of its lines behind `| ` (IN2).
pub(crate) fn put(out: &mut String, text: &str) {
    for line in lines(text) {
        out.push_str("| ");
        out.push_str(&text[line]);
        out.push('\n');
    }
}

/// A stretch of a redacted text, and where it stands in the original; none for a marker.
type Stretch = (Range<usize>, Option<Range<usize>>);

/// The text with a marker for each value, and where the rest of it comes from (IN8).
pub(crate) fn redacted(text: &str, redact: Redact<'_>) -> (String, Vec<Stretch>) {
    let mut shown = String::with_capacity(text.len());
    let mut map = Vec::new();
    let mut at = 0;
    for (range, marker) in redact(text) {
        let start = shown.len();
        shown.push_str(&text[at..range.start]);
        map.push((start..shown.len(), Some(at..range.start)));
        let start = shown.len();
        shown.push_str(&marker);
        map.push((start..shown.len(), None));
        at = range.end;
    }
    let start = shown.len();
    shown.push_str(&text[at..]);
    map.push((start..shown.len(), Some(at..text.len())));
    (shown, map)
}

/// The text hidden first and then cut to its first and last characters, with a mark for the rest (IN4, IN8).
fn body(text: &str, redact: Redact<'_>, (head, tail): (usize, usize)) -> Body {
    let (shown, map) = redacted(text, redact);
    let chars = shown.chars().count();
    let mut lines = String::new();
    let mut sent = Vec::new();
    let mut at = 0;
    let leave = |lines: &mut String, left: usize| {
        if left > 0 {
            let _ = writeln!(lines, "{}", mark(u64::try_from(left).unwrap_or(u64::MAX)));
        }
    };
    for keep in ends(chars, head, tail) {
        leave(&mut lines, keep.start - at);
        at = keep.end;
        let kept = byte_at(&shown, keep.start)..byte_at(&shown, keep.end);
        put(&mut lines, &shown[kept.clone()]);
        for (here, original) in &map {
            let Some(original) = original else {
                continue;
            };
            let from = here.start.max(kept.start);
            let to = here.end.min(kept.end);
            if from < to {
                let start = original.start + (from - here.start);
                sent.push(start..start + (to - from));
            }
        }
    }
    leave(&mut lines, chars - at);
    let hides = map.iter().any(|(_, original)| original.is_none());
    Body { lines, sent, hides }
}
