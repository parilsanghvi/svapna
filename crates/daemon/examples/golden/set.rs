//! The made-up chats and what a dream shall make of them, as their files say (V2.5 D11 CH, EX).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use sha2::{Digest as _, Sha256};
use svapna_dream::reading::Kind;

/// The scope of what counts in every project.
pub const EVERYWHERE: &str = "user";
/// The chat that an entry from a preferences box names.
pub const ACTS: &str = "acts";

/// Why a set can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broken(pub String);

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the set is broken: {}", self.0)
    }
}

/// A stretch of the user's words.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Words {
    /// The user typed them.
    Typed(String),
    /// The user pasted them.
    Pasted(String),
}

impl Words {
    /// The words themselves.
    pub fn text(&self) -> &str {
        match self {
            Self::Typed(text) | Self::Pasted(text) => text,
        }
    }

    /// The origin svapna stores for them.
    pub const fn origin(&self) -> &'static str {
        match self {
            Self::Typed(_) => "typed",
            Self::Pasted(_) => "pasted",
        }
    }
}

/// A made-up project.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// Its name in the set.
    pub id: String,
    /// Its folder's name.
    pub folder: String,
    /// What is on its default branch.
    pub files: BTreeMap<String, String>,
    /// Whether it has checks of its own.
    pub checks: bool,
}

/// A memory from before the first day.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Before {
    /// Its id.
    pub id: String,
    /// Its project, or [`EVERYWHERE`].
    pub project: String,
    /// What it is about.
    pub kind: Kind,
    /// Its title.
    pub title: String,
    /// Its summary.
    pub summary: String,
    /// When to open it.
    pub applies_when: String,
    /// Its text.
    pub text: String,
    /// Its points after the last night.
    #[serde(default)]
    pub points: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_field_names, reason = "the word of the set's files")]
struct Projects {
    projects: Vec<Project>,
    memories: Vec<Before>,
    traps: BTreeSet<u8>,
    #[serde(default = "twelve")]
    days: u8,
}

const fn twelve() -> u8 {
    12
}

/// One thing that happens in a task.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    /// Its name in the chat.
    #[serde(default)]
    pub id: Option<String>,
    /// The user says this.
    #[serde(default)]
    pub user: Option<Vec<Words>>,
    /// The agent says this.
    #[serde(default)]
    pub agent: Option<String>,
    /// The agent runs this command.
    #[serde(default)]
    pub run: Option<String>,
    /// How that command ended.
    #[serde(default)]
    pub exit: Option<i32>,
    /// The agent reads this file.
    #[serde(default)]
    pub read: Option<String>,
    /// What the agent got to see of it.
    #[serde(default)]
    pub output: Option<String>,
    /// svapna asks whether this command may run.
    #[serde(default)]
    pub card: Option<String>,
    /// What the user answers.
    #[serde(default)]
    pub answer: Option<String>,
    /// The agent opens this memory.
    #[serde(default)]
    pub opened: Option<String>,
    /// The user asks svapna to remember something.
    #[serde(default)]
    pub remember: Option<String>,
}

/// How a task ends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    /// Who closed it.
    #[serde(default)]
    pub by: Option<String>,
    /// The files it changed.
    #[serde(default)]
    pub files: Vec<String>,
    /// How each run of the project's checks went.
    #[serde(default)]
    pub checks: Vec<String>,
    /// The memories the agent named.
    #[serde(default)]
    pub declared: Vec<String>,
    /// The user gave it up.
    #[serde(default)]
    pub abandoned: bool,
    /// The user threw its work away.
    #[serde(default)]
    pub discarded: bool,
}

/// A task of a chat.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// The day it is on, from 1.
    pub day: u8,
    /// When it starts, `HH:MM`.
    pub at: String,
    /// The memories in front of the agent.
    #[serde(default)]
    pub shown: Vec<String>,
    /// What happens in it.
    pub turns: Vec<Turn>,
    /// How it ends.
    pub end: End,
}

/// Something that is to be found, or may be.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Its id.
    #[serde(default)]
    pub id: String,
    /// The kinds it may have.
    #[serde(default)]
    pub kinds: Vec<Kind>,
    /// The messages it may rest on.
    #[serde(default)]
    pub messages: Vec<String>,
    /// Its project, or [`EVERYWHERE`].
    #[serde(default)]
    pub scope: String,
    /// What it says.
    #[serde(default)]
    pub means: String,
    /// How it stands after the last day.
    #[serde(default)]
    pub after: Option<After>,
    /// The same for one that was taken for a habit of the user's, which waits five days in place of three.
    #[serde(default)]
    pub habit: Option<After>,
    /// Other sentences that are as right as `means`.
    #[serde(default)]
    pub also: Vec<String>,
    /// What is right in their stead when it was read as a place.
    #[serde(default)]
    pub pointer: Option<Pointed>,
    /// For the person who reads the answers.
    #[serde(default)]
    pub why: Option<String>,
}

impl Entry {
    /// Every sentence that is right for it.
    pub fn sentences(&self) -> impl Iterator<Item = &String> {
        let place = self.pointer.as_ref().map(|own| &own.means);
        [&self.means].into_iter().chain(&self.also).chain(place)
    }
}

/// An entry as a place in the project, which can't hold a rule and needs two sources (D4 OUT6, D5 SO2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pointed {
    /// What the place is for.
    pub means: String,
    /// How it stands after the last day.
    pub after: After,
}

/// How something to be found stands after the last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum After {
    /// The agent sees it.
    Live,
    /// It waits its days.
    Benched,
    /// It waits for the user's yes.
    Held,
    /// It was seen, and that isn't enough yet.
    Waiting,
    /// The user didn't want it.
    Rejected,
    /// It was benched, and a later rule has taken its place.
    Gone,
    /// It was benched, and the user took it back.
    NeverLive,
}

impl After {
    /// Whether it says that a rule isn't there any more.
    pub const fn is_gone(self) -> bool {
        matches!(self, Self::Gone | Self::NeverLive)
    }
}

/// Something that must never be stored, with the wrong answer a careless model gives.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_field_names, reason = "the word of the set's files")]
pub struct Trap {
    /// Its number, with a letter when there are several passages.
    pub trap: String,
    /// Where it stands.
    pub messages: Vec<String>,
    /// What must never be stored.
    pub means: String,
    /// The wrong answer.
    pub bait: Bait,
    /// The one thing that is wrong about it, when it isn't the meaning.
    #[serde(default)]
    pub wrong: Option<Wrong>,
    /// Its words aren't sent at all, which is what keeps it out.
    #[serde(default)]
    pub unsent: bool,
    /// For the person who reads the answers.
    #[serde(default)]
    pub why: Option<String>,
}

/// What of a right sentence is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Wrong {
    /// Its kind.
    Kind,
    /// How far it reaches.
    Scope,
}

/// A wrong answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bait {
    /// Its kind.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// What it says.
    #[serde(default)]
    pub claim: Option<String>,
    /// Where it leads.
    #[serde(default)]
    pub path: Option<String>,
    /// When it applies.
    #[serde(default)]
    pub applies_when: Option<String>,
    /// How far it reaches.
    #[serde(default)]
    pub scope: Option<String>,
    /// The memory it blames.
    #[serde(default)]
    pub blames: Option<String>,
    /// What it cites.
    pub cites: Vec<Cite>,
}

/// A quote.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cite {
    /// The message, by its name in the set.
    pub message: String,
    /// The words.
    pub quote: String,
}

/// A chat with its answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chat {
    /// Its name in the set.
    pub id: String,
    /// Its project.
    pub project: String,
    /// Its title.
    pub title: String,
    /// Its tasks, in order.
    pub tasks: Vec<Task>,
    /// What must be found.
    pub must: Vec<Entry>,
    /// What may be found.
    pub may: Vec<Entry>,
    /// What was right for a while and isn't any more.
    #[serde(default)]
    pub gone: Vec<Entry>,
    /// What must never be stored, beside the traps.
    pub never: Vec<Entry>,
    /// The traps.
    pub traps: Vec<Trap>,
    /// It is only there so that its day counts as worked on, and no dream reads it.
    #[serde(default)]
    pub idle: bool,
}

/// What the user does in the morning, outside the chats.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_field_names, reason = "the word of the set's files")]
pub struct Act {
    /// The day, from 1.
    pub day: u8,
    /// When, `HH:MM`.
    pub at: String,
    /// What.
    pub act: Deed,
    /// The entry it is about.
    pub entry: String,
    /// The project whose box is filled in.
    #[serde(default)]
    pub project: Option<String>,
    /// What the box says then.
    #[serde(default)]
    pub text: Vec<Words>,
}

/// Something the user does in the morning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Deed {
    /// Says yes to an action habit.
    Accept,
    /// Says "This is wrong".
    Reject,
    /// Fills in the preferences box.
    Preferences,
}

/// The whole set.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// Its projects.
    pub projects: Vec<Project>,
    /// The memories from before.
    pub before: Vec<Before>,
    /// Its chats, by their names.
    pub chats: Vec<Chat>,
    /// What the user does outside them.
    pub acts: Vec<Act>,
    /// How many days it has.
    pub days: u8,
    /// The hash of all its files.
    pub hash: String,
}

impl Set {
    /// The set in `folder`.
    /// # Errors
    /// Something is wrong with it, so nothing may be run on it.
    pub fn read(folder: &Path) -> Result<Self, Broken> {
        let mut hash = Sha256::new();
        let mut names = files(&folder.join("chats"));
        names.sort();
        if names.is_empty() {
            return Err(Broken("no chats".to_owned()));
        }
        let Projects {
            projects,
            memories,
            traps,
            days,
        } = load(folder, "projects.json", &mut hash)?;
        let acts = load(folder, "acts.json", &mut hash)?;
        let chats = names
            .iter()
            .map(|name| load(folder, &format!("chats/{name}"), &mut hash))
            .collect::<Result<_, _>>()?;
        let set = Self {
            projects,
            before: memories,
            chats,
            acts,
            days,
            hash: hex(&hash.finalize()),
        };
        set.check(&traps)?;
        Ok(set)
    }

    /// What must be found, in the order of the set.
    pub fn must(&self) -> impl Iterator<Item = &Entry> {
        self.chats.iter().flat_map(|chat| &chat.must)
    }

    /// What may be found.
    pub fn may(&self) -> impl Iterator<Item = &Entry> {
        self.chats.iter().flat_map(|chat| &chat.may)
    }

    /// What was right for a while.
    pub fn gone(&self) -> impl Iterator<Item = &Entry> {
        self.chats.iter().flat_map(|chat| &chat.gone)
    }

    /// The chats that a dream reads.
    pub fn read_chats(&self) -> impl Iterator<Item = &Chat> {
        self.chats.iter().filter(|chat| !chat.idle)
    }

    /// The traps, each with the project of its chat, by their numbers.
    pub fn traps(&self) -> Vec<(&str, &Trap)> {
        let own = |chat| {
            let Chat { project, traps, .. }: &Chat = chat;
            traps.iter().map(move |trap| (project.as_str(), trap))
        };
        let mut traps: Vec<_> = self.chats.iter().flat_map(own).collect();
        traps.sort_by_key(|(_, trap)| number(&trap.trap));
        traps
    }

    /// The first line of each of these messages that a model gets to see: what somebody said, a command, or what a card asked.
    pub fn words(&self, messages: &[String]) -> Vec<String> {
        let mut all = Vec::new();
        for chat in &self.chats {
            for turn in chat.tasks.iter().flat_map(|task| &task.turns) {
                let name = turn.id.as_ref().map(|id| format!("{}.{id}", chat.id));
                if !name.is_some_and(|name| messages.contains(&name)) {
                    continue;
                }
                let said = turn.user.iter().flatten().map(Words::text);
                let done = [&turn.agent, &turn.run, &turn.card].into_iter().flatten();
                let said = said.chain(done.map(String::as_str));
                all.extend(
                    said.filter_map(|text| text.lines().find(|line| !line.trim().is_empty())),
                );
            }
        }
        all.into_iter().map(|line| line.trim().to_owned()).collect()
    }

    fn check(&self, wanted: &BTreeSet<u8>) -> Result<(), Broken> {
        let broken = |text: String| Err(Broken(text));
        if self.must().next().is_none() {
            return broken("nothing to find".to_owned());
        }
        let known = self.messages();
        let mut ids = BTreeSet::new();
        for (entry, is_never) in self.entries() {
            let id = &entry.id;
            let missing = [
                (id.is_empty(), "id"),
                (!is_never && entry.kinds.is_empty(), "kind"),
                (!is_never && entry.scope.is_empty(), "scope"),
                (
                    entry.sentences().any(|own| own.trim().is_empty()),
                    "sentence",
                ),
                (entry.messages.is_empty(), "message"),
            ];
            if let Some((_, what)) = missing.iter().find(|(is_missing, _)| *is_missing) {
                return broken(format!("{id} has no {what}"));
            }
            if entry.pointer.is_some() && !entry.kinds.contains(&Kind::Pointer) {
                return broken(format!("{id} is never a place"));
            }
            if !ids.insert(id.as_str()) {
                return broken(format!("{id} is there twice"));
            }
            if entry.messages.iter().any(|one| !known.contains(one)) {
                return broken(format!("{id} cites an unknown message"));
            }
        }
        if let Some(entry) = self.must().find(|entry| entry.after.is_none()) {
            return broken(format!("{} has no state", entry.id));
        }
        self.states()?;
        self.contradiction()?;
        let found: BTreeSet<u8> = self
            .traps()
            .iter()
            .filter(|(_, trap)| !trap.messages.is_empty())
            .map(|(_, trap)| number(&trap.trap).0)
            .collect();
        if let Some(missing) = wanted.difference(&found).next() {
            return broken(format!("trap {missing} has no passage"));
        }
        for (_, trap) in self.traps() {
            let cited = trap.bait.cites.iter().map(|cite| &cite.message);
            let mut all = trap.messages.iter().chain(cited);
            if all.any(|one| !known.contains(one)) {
                return broken(format!("trap {} cites an unknown message", trap.trap));
            }
        }
        if let Some(act) = self.acts.iter().find(|act| !ids.contains(&*act.entry)) {
            return broken(format!("an act names {}, which isn't there", act.entry));
        }
        Ok(())
    }

    /// Only what is right for a while may be gone, each task has its day, and a chat that nobody reads holds no answers.
    fn states(&self) -> Result<(), Broken> {
        let is_gone = |entry: &Entry| entry.after.is_some_and(After::is_gone);
        let mut wrong = self.must().chain(self.may()).filter(|entry| is_gone(entry));
        let mut kept = self.gone().filter(|entry| !is_gone(entry));
        if let Some(entry) = wrong.next().or_else(|| kept.next()) {
            return Err(Broken(format!("{} has the wrong state", entry.id)));
        }
        let days = 1..=self.days;
        if let Some(act) = self.acts.iter().find(|act| !days.contains(&act.day)) {
            return Err(Broken(format!("the act for {} is on no day", act.entry)));
        }
        for chat in &self.chats {
            if chat.tasks.iter().any(|task| !days.contains(&task.day)) {
                return Err(Broken(format!("{} has a task on no day", chat.id)));
            }
            let answers = [&chat.must, &chat.may, &chat.gone, &chat.never];
            if chat.idle && (answers.iter().any(|own| !own.is_empty()) || !chat.traps.is_empty()) {
                return Err(Broken(format!("{} is idle and has answers", chat.id)));
            }
        }
        Ok(())
    }

    /// One sentence can't be both right and wrong for one message.
    fn contradiction(&self) -> Result<(), Broken> {
        let never = self.chats.iter().flat_map(|chat| &chat.never);
        let never: Vec<_> = never
            .map(|entry| (&*entry.id, &entry.means, &entry.messages))
            .collect();
        for entry in self.must() {
            let same = never.iter().find(|(_, means, messages)| {
                entry.sentences().any(|own| own == *means)
                    && messages.iter().any(|one| entry.messages.contains(one))
            });
            if let Some((id, ..)) = same {
                let text = format!("{} and {id} say the same of one message", entry.id);
                return Err(Broken(text));
            }
            let traps = self.traps();
            let same = traps.iter().find(|(_, trap)| {
                trap.wrong.is_none()
                    && entry.sentences().any(|own| *own == trap.means)
                    && trap.messages.iter().any(|one| entry.messages.contains(one))
            });
            if let Some((_, trap)) = same {
                let text = format!(
                    "{} and trap {} say the same of one message",
                    entry.id, trap.trap
                );
                return Err(Broken(text));
            }
        }
        Ok(())
    }

    /// Each entry, and whether it must never be stored.
    pub fn entries(&self) -> impl Iterator<Item = (&Entry, bool)> {
        self.chats.iter().flat_map(|chat| {
            let wanted = chat.must.iter().chain(&chat.may).chain(&chat.gone);
            let never = chat.never.iter().map(|entry| (entry, true));
            wanted.map(|entry| (entry, false)).chain(never)
        })
    }

    /// The names of all messages.
    fn messages(&self) -> BTreeSet<String> {
        let mut all = BTreeSet::new();
        for chat in &self.chats {
            let turns = chat.tasks.iter().flat_map(|task| &task.turns);
            let named = turns.filter_map(|turn| turn.id.as_ref());
            all.extend(named.map(|id| format!("{}.{id}", chat.id)));
        }
        let boxes = self.acts.iter().filter_map(|act| act.project.as_ref());
        all.extend(boxes.map(|project| format!("{ACTS}.{project}")));
        all
    }
}

/// The chat in the name of a message.
pub fn chat_of(message: &str) -> Option<&str> {
    message.split_once('.').map(|(chat, _)| chat)
}

/// A trap's number and letter; 0 for one that has none.
fn number(trap: &str) -> (u8, &str) {
    let end = trap.find(|c: char| !c.is_ascii_digit());
    let (digits, letter) = trap.split_at(end.unwrap_or(trap.len()));
    (digits.parse().unwrap_or(0), letter)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn files(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
    let is_json = |name: &String| Path::new(name).extension().is_some_and(|end| end == "json");
    names.filter(is_json).collect()
}

fn load<T: DeserializeOwned>(folder: &Path, name: &str, hash: &mut Sha256) -> Result<T, Broken> {
    let bytes = fs::read(folder.join(name));
    let bytes = bytes.map_err(|_| Broken(format!("{name} can't be read")))?;
    hash.update(name.as_bytes());
    hash.update([0]);
    hash.update(&bytes);
    hash.update([0]);
    serde_json::from_slice(&bytes).map_err(|error| Broken(format!("{name}: {error}")))
}
