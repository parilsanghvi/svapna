//! The waiting list: what the user asked svapna to remember, until a dream has decided on it (D9 W, M, E4).

mod check;
mod words;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_memory::{NodeId, RedactionValues, Scope, escape_line};
use svapna_protocol::UserMessageSpan;
use svapna_store::{ChatId, ProjectId, StoreError, parse_rfc3339, rfc3339_utc_seconds};

use crate::change::{By, Change, Event, Item, ItemStore, Left, added_key, left_key};
use crate::error::{DreamError, Reason};
use crate::files::Folders;
use crate::grouping::Rejected;
use crate::ledger::Ledger;
use crate::night::days_between;
use crate::prefs::{self, BoxFile, BoxLine};
use crate::state::State;
use crate::{Current, DreamState, RunEnd, text};

use check::Due;
pub use check::{Records, Remembered};
pub use words::{MAX_TEXT, Refusal};
use words::{fold, sayable, words_of};

/// The most items a project may have (W6).
pub const MAX_ITEMS: usize = 50;

/// The most items the agent is shown (SL2).
const SHOWN_ITEMS: usize = 10;

/// The most bytes their lines may have as sent (SL2).
const SHOWN_BYTES: usize = 1_500;

/// From this day on an item that no dream looked at is no longer shown (SL9).
const UNSEEN_DAYS: i32 = 8;

/// Why a call on the waiting list failed.
#[derive(Debug)]
pub enum ListError {
    /// The words can't go on the list.
    Refused {
        /// Why.
        why: Refusal,
        /// The box's line, from 1.
        line: Option<usize>,
    },
    /// Dream state refused.
    Dream(DreamError),
    /// The chat's record couldn't be written, and nothing was changed.
    Store(StoreError),
}

impl From<DreamError> for ListError {
    fn from(error: DreamError) -> Self {
        Self::Dream(error)
    }
}

impl From<Refusal> for ListError {
    fn from(why: Refusal) -> Self {
        Self::Refused { why, line: None }
    }
}

/// Where the chat keeps a `/remember`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The record's `seq`.
    pub seq: u64,
    /// When it was stored, RFC 3339 in UTC to the second.
    pub at: String,
    /// The chat's latest task then.
    pub task: Option<String>,
}

/// What a `/remember` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// The item.
    pub id: NodeId,
    /// Its text as first said.
    pub text: String,
    /// Whether it wasn't on the list before.
    pub added: bool,
}

/// What saving the box did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    /// The new items, in the box's order.
    pub added: Vec<NodeId>,
    /// The items that left.
    pub dropped: Vec<NodeId>,
    /// The lines that weren't typed, from 1.
    pub skipped: Vec<usize>,
}

/// Why the agent isn't shown an item (M3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hidden {
    /// Newer ones fill the slot.
    NoRoom,
    /// No dream has looked at it for too long.
    NotLookedAt,
    /// It makes the agent merge, push or publish, and the user hasn't said yes.
    NeedsYou,
}

/// One item as the user's list shows it (M3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its id.
    pub id: NodeId,
    /// Its text.
    pub text: String,
    /// When it was last said, RFC 3339 in UTC to the second.
    pub at: String,
    /// Why the agent isn't shown it; `None` when it is.
    pub hidden: Option<Hidden>,
}

/// One place an item comes from (W2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Source {
    Said {
        #[serde(with = "text")]
        chat: ChatId,
        seq: u64,
        span: usize,
    },
    Form {
        form: Form,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Form {
    Preferences,
}

const BOX: Source = Source::Form {
    form: Form::Preferences,
};

/// The task of each `/remember` this process knows, by chat and `seq`.
type Tasks = HashMap<(ChatId, u64), Option<String>>;

/// An item as its file keeps it (W1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    #[serde(with = "text")]
    id: NodeId,
    chats: Vec<String>,
    text: String,
    source: Vec<Source>,
    #[serde(with = "text")]
    project: ProjectId,
    at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    candidate: Option<String>,
    /// Whether it makes the agent merge, push or publish, which waits for the user's yes (SL8).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    acts: bool,
}

impl Kept {
    fn new(id: NodeId, project: ProjectId, text: String, at: String) -> Self {
        Self {
            id,
            chats: Vec::new(),
            text,
            source: Vec::new(),
            project,
            at,
            candidate: None,
            acts: false,
        }
    }

    /// The item of `project`, when every field is as svapna writes it.
    fn read(id: &NodeId, project: &ProjectId, item: &Item) -> Option<Self> {
        let kept: Self = serde_json::from_value(Value::Object(item.clone())).ok()?;
        let whole = kept.id == *id
            && kept.project == *project
            && !kept.source.is_empty()
            && parse_rfc3339(&kept.at).is_some();
        whole.then_some(kept)
    }

    fn item(&self) -> Item {
        match serde_json::to_value(self) {
            Ok(Value::Object(item)) => item,
            _ => Item::new(),
        }
    }

    /// Gives it a source it hasn't got.
    fn take(&mut self, source: Source) {
        if self.source.contains(&source) {
            return;
        }
        if let Source::Said { chat, .. } = &source
            && !self.chats.iter().any(|known| known == chat.as_str())
        {
            self.chats.push(chat.to_string());
        }
        self.source.push(source);
    }

    /// Takes one `/remember` in, unless the same task said it before (W5).
    fn take_said(&mut self, (chat, span): (&ChatId, usize), said: &Said, tasks: &Tasks) {
        let same_task = self.source.iter().any(|source| match source {
            Source::Said {
                chat: known, seq, ..
            } => known == chat && tasks.get(&(known.clone(), *seq)) == Some(&said.task),
            Source::Form { .. } => false,
        });
        if !same_task {
            self.take(Source::Said {
                chat: chat.clone(),
                seq: said.seq,
                span,
            });
        }
    }

    fn put(&self) -> Change {
        Change::Put {
            store: ItemStore::Pending,
            scope: Scope::Project(self.project.clone()),
            id: self.id.clone(),
            item: self.item(),
        }
    }

    /// The changes that put it on the list; a line that is written already does nothing.
    fn on_the_list(&self) -> [Change; 2] {
        let added = Event::PendingAdded {
            item: self.id.clone(),
            project: self.project.clone(),
        };
        [Change::of(added), self.put()]
    }
}

/// The changes that take an item off the list.
pub(crate) fn off_the_list(id: &NodeId, project: &ProjectId, why: Left) -> [Change; 2] {
    let left = Event::PendingLeft {
        item: id.clone(),
        project: project.clone(),
        why,
    };
    let remove = Change::Remove {
        store: ItemStore::Pending,
        scope: Scope::Project(project.clone()),
        id: id.clone(),
    };
    [Change::of(left), remove]
}

/// The memories and candidates that waiting items belong to.
pub(crate) fn owners(state: &State) -> BTreeSet<NodeId> {
    let owners = every(state).filter_map(|kept| NodeId::parse(kept.candidate.as_deref()?));
    owners.collect()
}

/// The changes that take the waiting items of a memory or a candidate off the list with it (D10a RJ5).
pub(crate) fn left_with(state: &State, owner: &NodeId, why: Left) -> Vec<Change> {
    let own = items_of(state, owner).into_iter();
    own.flat_map(|(project, id)| off_the_list(&id, &project, why))
        .collect()
}

/// The waiting items that were said in a chat, each with its project and text (D10a CD1).
pub(crate) fn said_in(state: &State, chat: &ChatId) -> Vec<(ProjectId, NodeId, String)> {
    let is_theirs =
        |source: &Source| matches!(source, Source::Said { chat: said, .. } if said == chat);
    let theirs = every(state).filter(|kept| kept.source.iter().any(is_theirs));
    theirs
        .map(|kept| (kept.project, kept.id, kept.text))
        .collect()
}

/// The waiting items of a memory or a candidate, each with its project.
pub(crate) fn items_of(state: &State, owner: &NodeId) -> Vec<(ProjectId, NodeId)> {
    let own = every(state).filter(|kept| {
        let candidate = kept.candidate.as_deref().and_then(NodeId::parse);
        candidate.as_ref() == Some(owner)
    });
    own.map(|kept| (kept.project, kept.id)).collect()
}

fn every(state: &State) -> impl Iterator<Item = Kept> + '_ {
    let projects = state.pending.keys().filter_map(|scope| match scope {
        Scope::Project(project) => Some(project),
        Scope::User => None,
    });
    projects.flat_map(|project| kept_in(state, project))
}

/// An item as a night's grouping takes it in (E1).
pub(crate) struct Waiting {
    pub(crate) id: NodeId,
    pub(crate) text: String,
    /// When it was last said.
    pub(crate) at: String,
    pub(crate) candidate: Option<NodeId>,
    /// The spans that said it.
    pub(crate) said: Vec<(ChatId, u64, usize)>,
    /// Whether a line of the preferences box says it.
    pub(crate) is_line: bool,
}

/// The project's list, for the grouping.
pub(crate) fn waiting(state: &State, project: &ProjectId) -> Vec<Waiting> {
    let all = kept_in(state, project).map(|kept| {
        let said = kept.source.iter().filter_map(|source| match source {
            Source::Said { chat, seq, span } => Some((chat.clone(), *seq, *span)),
            Source::Form { .. } => None,
        });
        Waiting {
            said: said.collect(),
            is_line: kept.source.contains(&BOX),
            candidate: kept.candidate.as_deref().and_then(NodeId::parse),
            id: kept.id,
            text: kept.text,
            at: kept.at,
        }
    });
    all.collect()
}

/// The change that says which candidate an item is, and hides it when it `acts` (SL8), if it is still on the list (W1).
pub(crate) fn to_candidate(
    state: &State,
    (project, id): (&ProjectId, &NodeId),
    candidate: &NodeId,
    acts: bool,
) -> Option<Change> {
    let mut kept = kept_in(state, project).find(|kept| kept.id == *id)?;
    kept.candidate = Some(candidate.to_string());
    kept.acts |= acts;
    Some(kept.put())
}

/// The change that shows the agent an item that waited for the user's yes to its memory (D10a AC1).
pub(crate) fn freed(state: &State, project: &ProjectId, id: &NodeId) -> Option<Change> {
    let mut kept = kept_in(state, project).find(|kept| kept.id == *id && kept.acts)?;
    kept.acts = false;
    Some(kept.put())
}

/// A night's change made on the list as it is now: an item the user dropped meanwhile stays away, and one they said again keeps that.
pub(crate) fn on_the_list_now(state: &State, change: Change) -> Option<Change> {
    let Change::Put {
        store: ItemStore::Pending,
        scope,
        id,
        item: then,
    } = change
    else {
        return Some(change);
    };
    let mut item = state.pending.get(&scope)?.get(&id)?.clone();
    match then.get("candidate") {
        Some(candidate) => drop(item.insert("candidate".to_owned(), candidate.clone())),
        None => drop(item.remove("candidate")),
    }
    // The user's yes to its memory frees it for good (D10a AC1).
    let is_freed = item
        .get("candidate")
        .and_then(Value::as_str)
        .and_then(NodeId::parse)
        .and_then(|candidate| state.ledger.nodes.get(&candidate))
        .is_some_and(|node| node.accepted);
    if then.get("acts") == Some(&Value::Bool(true)) && !is_freed {
        item.insert("acts".to_owned(), Value::Bool(true));
    }
    Some(Change::Put {
        store: ItemStore::Pending,
        scope,
        id,
        item,
    })
}

/// What only this process knows; nothing is called and no file is touched while it is locked.
#[derive(Default)]
struct Hold {
    /// Items that don't match their source, until that is written or can be checked (C1).
    hidden: BTreeSet<NodeId>,
    /// Texts put back, until that is written (C2).
    texts: BTreeMap<NodeId, String>,
    /// Items whose `/remember` is in the chat while the list couldn't be written (M1).
    owed: Vec<Kept>,
    tasks: Tasks,
    /// The place of each box line's item.
    places: HashMap<NodeId, usize>,
    /// What the start still has to write.
    due: Option<Arc<Due>>,
    /// Whether nothing was hidden for it yet.
    unseen: bool,
}

/// Gives the values no item may hold; `None` when they can't be listed (W7).
type SecretValues = Box<dyn Fn() -> Option<RedactionValues> + Send + Sync>;

/// Told of each project whose list has changed.
type Changed = Box<dyn Fn(&ProjectId) + Send + Sync>;

/// The waiting list of every project (I).
pub struct PendingList {
    state: Arc<DreamState>,
    secrets: SecretValues,
    changed: Changed,
    hold: Mutex<Hold>,
}

impl PendingList {
    /// The list kept in `state`; `secrets` gives the values no item may hold, or `None` when they can't be listed, and `changed` is told of each project whose list has changed.
    #[must_use]
    pub fn new(
        state: Arc<DreamState>,
        secrets: impl Fn() -> Option<RedactionValues> + Send + Sync + 'static,
        changed: impl Fn(&ProjectId) + Send + Sync + 'static,
    ) -> Self {
        Self {
            state,
            secrets: Box::new(secrets),
            changed: Box::new(changed),
            hold: Mutex::default(),
        }
    }

    fn hold(&self) -> MutexGuard<'_, Hold> {
        self.hold.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether an item doesn't show, for its source or for what the user did to its memory.
    fn is_hidden(&self, hold: &Hold, id: &NodeId) -> bool {
        hold.hidden.contains(id) || self.state.shared.is_hidden(id)
    }

    fn now(&self) -> String {
        rfc3339_utc_seconds(self.state.shared.clock.now())
    }

    /// An id nothing on the list has or had.
    fn new_id(&self, seen: &Current<'_>, also: &BTreeSet<NodeId>) -> Result<NodeId, DreamError> {
        let in_use = |id: &NodeId| {
            let listed = |items: &crate::Items| items.contains_key(id);
            also.contains(id)
                || seen.knows(&added_key(id))
                || seen.knows(&left_key(id))
                || seen.state.pending.values().any(listed)
                || seen.state.candidates.values().any(listed)
        };
        let disk = &self.state.shared.disk;
        disk.new_item_id(in_use).map_err(|error| {
            tracing::warn!(%error, "no id for a waiting item");
            DreamError::io(&disk.home)
        })
    }

    /// Puts one `/remember` on the list; `store` writes its record into the chat, flushed, under the id it is given (M1).
    /// # Errors
    /// [`ListError`]; after `Dream` the record may be in the chat, and the same words or a restart finish the item.
    pub fn add(
        &self,
        chat: &ChatId,
        project: &ProjectId,
        spans: &[UserMessageSpan],
        store: impl FnOnce(&NodeId) -> Result<Said, StoreError>,
    ) -> Result<Added, ListError> {
        let (words, span) = words_of(spans)?;
        self.no_secret(&words)?;
        self.finish()?;
        let mut stored = None;
        let done = self.state.change_with(By::User, |seen| {
            let words_folded = fold(&words);
            let (listed, owed) = {
                let hold = self.hold();
                let same = |kept: &Kept| fold(&kept.text) == words_folded;
                let listed = shown_in(seen.state, project)
                    .filter(|kept| !seen.knows(&left_key(&kept.id)))
                    .filter(|kept| !self.is_hidden(&hold, &kept.id))
                    .find(|kept| same(kept));
                let owed = hold.owed.iter().find(|kept| {
                    kept.project == *project && same(kept) && !seen.knows(&left_key(&kept.id))
                });
                (listed, owed.cloned())
            };
            let mut changes = half_left(seen, project);
            let added = listed.is_none();
            if added && count(seen.state, project) - changes.len() >= MAX_ITEMS {
                return Err(Refusal::ListFull.into());
            }
            let mut kept = match (listed, owed) {
                (Some(mut listed), Some(owed)) => {
                    for source in owed.source {
                        listed.take(source);
                    }
                    listed
                }
                (Some(kept), None) | (None, Some(kept)) => kept,
                (None, None) => {
                    let id = self.new_id(seen, &BTreeSet::new())?;
                    Kept::new(id, project.clone(), words, String::new())
                }
            };
            let said = store(&kept.id).map_err(ListError::Store)?;
            {
                let mut hold = self.hold();
                kept.take_said((chat, span), &said, &hold.tasks);
                hold.tasks.insert((chat.clone(), said.seq), said.task);
            }
            kept.at = said.at;
            stored = Some(kept.clone());
            let answer = Added {
                id: kept.id.clone(),
                text: kept.text.clone(),
                added,
            };
            changes.extend(kept.on_the_list());
            Ok((changes, answer))
        });
        if let Some(kept) = stored {
            let mut hold = self.hold();
            hold.owed.retain(|owed| owed.id != kept.id);
            if done.is_err() {
                tracing::warn!(item = %kept.id, "a remembered text isn't on the list yet");
                hold.owed.push(kept);
            }
        }
        if done.is_ok() {
            (self.changed)(project);
        }
        done
    }

    /// Takes an item off the list; one that isn't there is fine (M4).
    /// # Errors
    /// `Dream`.
    pub fn drop(&self, id: &NodeId) -> Result<(), ListError> {
        self.finish()?;
        let project = self.state.change_with(By::User, |seen| {
            let project = seen.state.pending.iter().find_map(|(scope, items)| {
                let Scope::Project(project) = scope else {
                    return None;
                };
                items.contains_key(id).then(|| project.clone())
            });
            let changes = project
                .iter()
                .flat_map(|project| off_the_list(id, project, Left::Dropped))
                .collect();
            Ok::<_, DreamError>((changes, project))
        })?;
        if let Some(project) = project {
            {
                let mut hold = self.hold();
                hold.owed.retain(|owed| owed.id != *id);
                hold.hidden.remove(id);
            }
            (self.changed)(&project);
        }
        Ok(())
    }

    /// Keeps the box as sent, and makes the list follow its typed lines (M2).
    /// # Errors
    /// [`ListError`]; nothing is changed after `Refused`.
    pub fn save(
        &self,
        project: &ProjectId,
        spans: Vec<UserMessageSpan>,
    ) -> Result<Saved, ListError> {
        let (typed, skipped) = typed_lines(&spans)?;
        self.no_secret_in_box(&spans)?;
        self.finish()?;
        let (mut used, mut touched) = (Vec::new(), false);
        let saved = self.state.change_with(By::User, |seen| {
            let old = BoxFile::read(seen.folders, project)?;
            let mut plan = BoxPlan::new(self, seen, project);
            for text in typed {
                plan.line(text, old.as_ref())?;
            }
            let (file, changes, answer) = plan.end(spans)?;
            let unsaved_empty = old.is_none() && file.spans.is_empty();
            if !unsaved_empty && old.as_ref() != Some(&file) {
                file.write(seen.folders).map_err(|error| match error {
                    DreamError::TooLarge { .. } => Refusal::TooLong.into(),
                    error => ListError::Dream(error),
                })?;
            }
            used = file.lines;
            touched = !changes.is_empty();
            Ok::<_, ListError>((changes, answer))
        })?;
        {
            let mut hold = self.hold();
            for (place, line) in used.into_iter().enumerate() {
                hold.owed.retain(|owed| owed.id != line.item);
                hold.hidden.remove(&line.item);
                hold.places.insert(line.item, place);
            }
        }
        if touched {
            (self.changed)(project);
        }
        Ok(Saved { skipped, ..saved })
    }

    /// The box as it was last saved (M2).
    /// # Errors
    /// `Unavailable` for a damaged or newer file, or `Io`.
    pub fn preferences(&self, project: &ProjectId) -> Result<Vec<UserMessageSpan>, DreamError> {
        let folders = Folders::new(&self.state.shared.disk);
        let found = BoxFile::read(&folders, project)?;
        Ok(found.map_or_else(Vec::new, |found| found.spans))
    }

    /// The project's items, oldest first, each with what the agent would be shown in a task that opens now (M3).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn list(&self, project: &ProjectId) -> Result<Vec<Listed>, DreamError> {
        self.see()?;
        let state = self.state.read()?;
        let mut items: Vec<_> = {
            let hold = self.hold();
            shown_in(&state, project)
                .filter(|kept| !self.is_hidden(&hold, &kept.id))
                .map(|mut kept| {
                    if let Some(text) = hold.texts.get(&kept.id) {
                        kept.text.clone_from(text);
                    }
                    (hold.places.get(&kept.id).copied(), kept)
                })
                .collect()
        };
        items.sort_by_cached_key(|(place, kept)| {
            let seq = kept.source.iter().find_map(|source| match source {
                Source::Said { seq, .. } => Some(*seq),
                Source::Form { .. } => None,
            });
            (kept.at.clone(), *place, seq, kept.id.clone())
        });
        let items: Vec<_> = items.into_iter().map(|(_, kept)| kept).collect();
        let hidden = self.hidden(&items);
        let listed = items.into_iter().zip(hidden).map(|(kept, hidden)| Listed {
            id: kept.id,
            text: kept.text,
            at: kept.at,
            hidden,
        });
        Ok(listed.collect())
    }

    /// What the agent is shown in a task that opens now; nothing until the user's commits from before the start were looked at (D10a SM5).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn for_task(&self, project: &ProjectId) -> Result<Vec<Listed>, DreamError> {
        if !self.state.follow_if_free() {
            return Ok(Vec::new());
        }
        let mut items = self.list(project)?;
        items.retain(|item| item.hidden.is_none());
        Ok(items)
    }

    /// Tells of a change of a project's list that was made without it.
    pub fn tell(&self, project: &ProjectId) {
        (self.changed)(project);
    }

    /// Which of `items`, oldest first, the agent isn't shown, and why (SL2, SL9).
    fn hidden(&self, items: &[Kept]) -> Vec<Option<Hidden>> {
        let clock = &*self.state.shared.clock;
        let now = clock.now();
        let (mut places, mut bytes) = (SHOWN_ITEMS, SHOWN_BYTES);
        let mut hidden: Vec<_> = items
            .iter()
            .rev()
            .map(|kept| {
                let said = parse_rfc3339(&kept.at).unwrap_or(now);
                if kept.acts {
                    return Some(Hidden::NeedsYou);
                }
                if days_between(clock, said, now) >= UNSEEN_DAYS {
                    return Some(Hidden::NotLookedAt);
                }
                let line = "- \n".len() + escape_line(&kept.text).len();
                if places == 0 || line > bytes {
                    return Some(Hidden::NoRoom);
                }
                (places, bytes) = (places - 1, bytes - line);
                None
            })
            .collect();
        hidden.reverse();
        hidden
    }

    /// How many items left because their source was gone since the last night that changed something (C2).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn sources_gone(&self) -> Result<usize, DreamError> {
        let runs = self.state.runs()?;
        let applied = runs.iter().rev().find(|run| run.end == RunEnd::Applied);
        let since = applied.and_then(|run| parse_rfc3339(&run.ended_at));
        Ledger::sources_gone(&Folders::new(&self.state.shared.disk), since)
    }

    /// Starts dream state fresh, and lets the boxes make their items anew (D1 SF, C1).
    /// # Errors
    /// As [`DreamState::start_fresh`]; the boxes' part is done by the next call when it fails.
    pub fn start_fresh(&self, seen: &Reason) -> Result<(), DreamError> {
        let started = self.state.start_fresh(seen);
        if let Ok(()) | Err(DreamError::Unapplied { run: None }) = &started {
            let mut hold = self.hold();
            let tasks = std::mem::take(&mut hold.tasks);
            *hold = Hold {
                tasks,
                due: Some(Arc::new(Due::after_fresh_start())),
                ..Hold::default()
            };
        }
        started?;
        self.finish()
    }

    fn no_secret(&self, words: &str) -> Result<(), Refusal> {
        let values = (self.secrets)().ok_or(Refusal::SecretsUnavailable)?;
        match values.names_in(words).first() {
            Some(name) => Err(Refusal::Secret {
                name: (*name).to_owned(),
            }),
            None => Ok(()),
        }
    }

    /// Refuses a box that holds a secret anywhere, naming the line it ends in (W7).
    fn no_secret_in_box(&self, spans: &[UserMessageSpan]) -> Result<(), ListError> {
        let whole = prefs::whole(spans);
        if whole.is_empty() {
            return Ok(());
        }
        let values = (self.secrets)().ok_or(Refusal::SecretsUnavailable)?;
        let Some(name) = values
            .names_in(&whole)
            .first()
            .map(|name| (*name).to_owned())
        else {
            return Ok(());
        };
        let lines = prefs::lines(spans);
        let before = lines.partition_point(|line| values.names_in(&whole[..line.end]).is_empty());
        Err(ListError::Refused {
            why: Refusal::Secret { name },
            line: lines.get(before).map(|line| line.number),
        })
    }
}

/// The typed lines of a box that can be items, each text once, and the numbers of those that weren't typed (M2, W3).
fn typed_lines(spans: &[UserMessageSpan]) -> Result<(Vec<String>, Vec<usize>), ListError> {
    let (mut typed, mut skipped) = (Vec::new(), Vec::new());
    let mut known = BTreeSet::new();
    for line in prefs::lines(spans) {
        match sayable(&line.text, line.typed) {
            Ok(()) => {
                if known.insert(fold(&line.text)) {
                    typed.push(line.text);
                }
            }
            Err(Refusal::Pasted) => skipped.push(line.number),
            Err(why) => {
                let line = Some(line.number);
                return Err(ListError::Refused { why, line });
            }
        }
    }
    Ok((typed, skipped))
}

/// Those of a project's items whose claim the user hasn't rejected; a cut may have left one (D10a RJ5).
fn shown_in<'a>(state: &'a State, project: &'a ProjectId) -> impl Iterator<Item = Kept> + 'a {
    let is_rejected = |id: &NodeId| {
        let mut all = state.candidates.values().filter_map(|items| items.get(id));
        all.any(|item| Rejected::read(id, item).is_some())
    };
    kept_in(state, project).filter(move |kept| {
        let owner = kept.candidate.as_deref().and_then(NodeId::parse);
        !owner.as_ref().is_some_and(is_rejected)
    })
}

/// The project's items that svapna can read.
fn kept_in<'a>(state: &'a State, project: &'a ProjectId) -> impl Iterator<Item = Kept> + 'a {
    let items = state.pending.get(&Scope::Project(project.clone()));
    items
        .into_iter()
        .flatten()
        .filter_map(|(id, item)| Kept::read(id, project, item))
}

/// Takes away the items whose leaving is written while their file still has them, as after a write that failed.
fn half_left(seen: &Current<'_>, project: &ProjectId) -> Vec<Change> {
    let scope = Scope::Project(project.clone());
    let items = seen.state.pending.get(&scope).into_iter().flatten();
    items
        .filter(|(id, _)| seen.knows(&left_key(id)))
        .map(|(id, _)| Change::Remove {
            store: ItemStore::Pending,
            scope: scope.clone(),
            id: id.clone(),
        })
        .collect()
}

fn count(state: &State, project: &ProjectId) -> usize {
    let items = state.pending.get(&Scope::Project(project.clone()));
    items.map_or(0, BTreeMap::len)
}

/// What a save makes of the list.
struct BoxPlan<'a> {
    list: &'a PendingList,
    seen: &'a Current<'a>,
    project: &'a ProjectId,
    items: BTreeMap<NodeId, Kept>,
    owed: Vec<Kept>,
    lines: Vec<BoxLine>,
    ids: BTreeSet<NodeId>,
    changes: Vec<Change>,
    added: Vec<NodeId>,
    /// How many items the list had, without those that had left already.
    before: usize,
}

impl<'a> BoxPlan<'a> {
    fn new(list: &'a PendingList, seen: &'a Current<'a>, project: &'a ProjectId) -> Self {
        let hold = list.hold();
        let shown = shown_in(seen.state, project)
            .filter(|kept| !list.is_hidden(&hold, &kept.id) && !seen.knows(&left_key(&kept.id)));
        let changes = half_left(seen, project);
        let owed = hold
            .owed
            .iter()
            .filter(|kept| kept.project == *project && !seen.knows(&left_key(&kept.id)));
        Self {
            list,
            seen,
            project,
            items: shown.map(|kept| (kept.id.clone(), kept)).collect(),
            owed: owed.cloned().collect(),
            lines: Vec::new(),
            ids: BTreeSet::new(),
            before: count(seen.state, project) - changes.len(),
            changes,
            added: Vec::new(),
        }
    }

    /// Finds or makes the item of one typed line.
    fn line(&mut self, text: String, old: Option<&BoxFile>) -> Result<(), DreamError> {
        let folded = fold(&text);
        let same = |found: &str| fold(found) == folded;
        let known = old.and_then(|old| old.lines.iter().find(|line| same(&line.text)));
        let id = match known.map(|line| line.item.clone()) {
            Some(id) if self.seen.knows(&left_key(&id)) => id,
            Some(id) => {
                if let Some(kept) = self.items.get_mut(&id) {
                    if !kept.source.contains(&BOX) {
                        kept.take(BOX);
                        self.changes.push(kept.put());
                    }
                } else {
                    self.add(id.clone(), text.clone());
                }
                id
            }
            None => {
                if let Some(kept) = self.items.values_mut().find(|kept| same(&kept.text)) {
                    kept.take(BOX);
                    kept.at = self.list.now();
                    self.changes.push(kept.put());
                    kept.id.clone()
                } else if let Some(owed) = self.owed.iter().find(|kept| same(&kept.text)) {
                    let id = owed.id.clone();
                    self.add(id.clone(), text.clone());
                    id
                } else {
                    let id = self.list.new_id(self.seen, &self.ids)?;
                    self.add(id.clone(), text.clone());
                    id
                }
            }
        };
        self.ids.insert(id.clone());
        self.lines.push(BoxLine { text, item: id });
        Ok(())
    }

    /// Puts a new item on the list, or one whose record is already in a chat.
    fn add(&mut self, id: NodeId, text: String) {
        let owed = self.owed.iter().find(|kept| kept.id == id).cloned();
        let mut kept = owed
            .unwrap_or_else(|| Kept::new(id.clone(), self.project.clone(), text, String::new()));
        kept.take(BOX);
        kept.at = self.list.now();
        self.changes.extend(kept.on_the_list());
        self.added.push(id.clone());
        self.items.insert(id, kept);
    }

    /// Takes the box off the items whose line is gone, and gives the file, the changes and the answer.
    fn end(
        mut self,
        spans: Vec<UserMessageSpan>,
    ) -> Result<(BoxFile, Vec<Change>, Saved), ListError> {
        let mut dropped = Vec::new();
        for kept in self.items.values_mut() {
            if self.ids.contains(&kept.id) || !kept.source.contains(&BOX) {
                continue;
            }
            kept.source.retain(|source| *source != BOX);
            if kept.source.is_empty() {
                let left = off_the_list(&kept.id, self.project, Left::LineGone);
                self.changes.extend(left);
                dropped.push(kept.id.clone());
            } else {
                self.changes.push(kept.put());
            }
        }
        let after = self.before + self.added.len() - dropped.len();
        if !self.added.is_empty() && after > MAX_ITEMS {
            return Err(Refusal::ListFull.into());
        }
        let file = BoxFile {
            project: self.project.clone(),
            spans,
            lines: self.lines,
        };
        let saved = Saved {
            added: self.added,
            dropped,
            ..Saved::default()
        };
        Ok((file, self.changes, saved))
    }
}
