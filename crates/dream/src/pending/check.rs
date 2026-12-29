//! The list compared with where its items came from, at each start (D9 C, M1).

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::SystemTime;

use svapna_memory::{NodeId, Scope};
use svapna_protocol::UserMessageSpan;
use svapna_store::{ChatId, ProjectId, parse_rfc3339, rfc3339_utc_seconds};

use super::words::{fold, words_of};
use super::{BOX, Hold, Kept, PendingList, SecretValues, Source, Tasks, off_the_list, typed_lines};
use crate::Current;
use crate::change::{By, Change, Item, ItemStore, Left, added_key, left_key};
use crate::error::DreamError;
use crate::files::{Dir, Folders};
use crate::prefs::{self, BoxFile, BoxLine};

/// One `remembered` record of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remembered {
    /// The chat.
    pub chat: ChatId,
    /// The chat's project.
    pub project: ProjectId,
    /// The record's `seq`.
    pub seq: u64,
    /// When it was stored, RFC 3339 in UTC to the second.
    pub at: String,
    /// The chat's latest task then.
    pub task: Option<String>,
    /// The item it names.
    pub item: NodeId,
    /// The message as it was sent.
    pub spans: Vec<UserMessageSpan>,
}

/// What the start found in the chats.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Records {
    /// Every `remembered` record, each chat's in order.
    pub said: Vec<Remembered>,
    /// The chats that were read to the end.
    pub read: BTreeSet<ChatId>,
    /// Whether a chat that is there couldn't be read.
    pub unread: bool,
}

/// What the list is still to be compared with.
#[derive(Debug, Default)]
pub(super) struct Due {
    records: Records,
    /// Whether dream state was just started fresh, so that the box's items are from then (C1).
    fresh: bool,
}

impl Due {
    pub(super) fn after_fresh_start() -> Self {
        Self {
            records: Records::default(),
            fresh: true,
        }
    }
}

/// A box as the start found it.
enum Found {
    Read(BoxFile),
    Unread,
}

/// A record whose words may be an item.
struct Heard<'a> {
    record: &'a Remembered,
    text: String,
    span: usize,
}

impl Heard<'_> {
    fn source(&self) -> Source {
        Source::Said {
            chat: self.record.chat.clone(),
            seq: self.record.seq,
            span: self.span,
        }
    }
}

/// A typed line of a box and the item its file names for it.
struct Typed {
    text: String,
    item: Option<NodeId>,
}

/// The values no item may hold, listed at most once and only when needed.
struct Secrets<'a> {
    list: &'a SecretValues,
    values: OnceCell<Option<svapna_memory::RedactionValues>>,
}

impl Secrets<'_> {
    fn allow(&self, text: &str) -> bool {
        let values = self.values.get_or_init(self.list);
        values
            .as_ref()
            .is_some_and(|values| values.names_in(text).is_empty())
    }
}

/// What the comparison wants.
#[derive(Default)]
struct Outcome {
    changes: Vec<Change>,
    /// The boxes whose lines name other items now.
    boxes: Vec<BoxFile>,
    /// Items that go, and those that can't be checked yet.
    hidden: BTreeSet<NodeId>,
    /// Of these, the ones that stay hidden once the changes are made.
    unchecked: BTreeSet<NodeId>,
    texts: BTreeMap<NodeId, String>,
    /// The box lines' items, in their order.
    places: Vec<NodeId>,
    touched: BTreeSet<ProjectId>,
    notes: Vec<(NodeId, &'static str)>,
}

impl Outcome {
    fn note(&mut self, item: &NodeId, what: &'static str) {
        self.notes.push((item.clone(), what));
    }

    /// Hides an item until a later start can check it.
    fn wait(&mut self, item: &NodeId, why: &'static str) {
        self.hidden.insert(item.clone());
        self.unchecked.insert(item.clone());
        self.note(item, why);
    }
}

impl PendingList {
    /// Compares the list with the chats and the boxes, and hides at once what doesn't match (C1). It changes nothing on disk and doesn't wait for a run in doubt; [`PendingList::finish`] does the rest.
    /// # Errors
    /// `Unavailable` or `Io`; the next `list` or `finish` then compares it.
    pub fn compare(&self, records: Records) -> Result<(), DreamError> {
        let folders = Folders::new(&self.state.shared.disk);
        let is_empty = |names: Result<usize, DreamError>| matches!(names, Ok(0));
        let pending = Dir::Items(ItemStore::Pending);
        let nothing = records.said.is_empty()
            && is_empty(prefs::boxes(&folders).map(|found| found.len()))
            && is_empty(folders.list(&pending).map(|found| found.len()));
        if nothing {
            return Ok(());
        }
        let due = Due {
            records,
            fresh: false,
        };
        {
            let mut hold = self.hold();
            hold.tasks.extend(tasks_of(&due.records));
            hold.due = Some(Arc::new(due));
            hold.unseen = true;
        }
        self.see()
    }

    /// Hides what doesn't match, unless that is done already.
    pub(super) fn see(&self) -> Result<(), DreamError> {
        let due = {
            let hold = self.hold();
            hold.due.clone().filter(|_| hold.unseen)
        };
        let Some(due) = due else {
            return Ok(());
        };
        let found = self.state.look(|seen| self.outcome(seen, &due))??;
        let mut hold = self.hold();
        if hold.unseen {
            hold.unseen = false;
            hold.hidden = found.hidden;
            hold.texts = found.texts;
            place(&mut hold, found.places);
        }
        Ok(())
    }

    /// Carries out what the last comparison is still owed, worked out anew on the state as it is now (C2).
    /// # Errors
    /// Any that [`crate::DreamState::change`] gives; the next call tries again.
    pub fn finish(&self) -> Result<(), DreamError> {
        let Some(due) = self.hold().due.clone() else {
            return Ok(());
        };
        let found = self.state.change_with(By::Svapna, |seen| {
            let mut found = self.outcome(seen, &due)?;
            for file in &found.boxes {
                file.write(seen.folders)?;
            }
            Ok::<_, DreamError>((std::mem::take(&mut found.changes), found))
        })?;
        for (item, what) in &found.notes {
            tracing::warn!(%item, reason = what, "a waiting item doesn't match its source");
        }
        {
            let mut hold = self.hold();
            hold.hidden = found.unchecked;
            hold.texts.clear();
            if hold
                .due
                .as_ref()
                .is_some_and(|owed| Arc::ptr_eq(owed, &due))
            {
                (hold.due, hold.unseen) = (None, false);
            }
            place(&mut hold, found.places);
        }
        for project in &found.touched {
            (self.changed)(project);
        }
        Ok(())
    }

    fn outcome(&self, seen: &Current<'_>, due: &Due) -> Result<Outcome, DreamError> {
        let secrets = Secrets {
            list: &self.secrets,
            values: OnceCell::new(),
        };
        let fresh = seen.state.ledger.fresh.as_ref();
        let fresh = fresh.and_then(|fresh| parse_rfc3339(&fresh.at));
        let mut boxes = BTreeMap::new();
        for project in prefs::boxes(seen.folders)? {
            let found = match BoxFile::read(seen.folders, &project) {
                Ok(Some(file)) => Found::Read(file),
                Ok(None) => continue,
                Err(error) => {
                    tracing::warn!(%project, %error, "a preferences box can't be read, so its items stay");
                    Found::Unread
                }
            };
            boxes.insert(project, found);
        }
        let listed = seen.state.pending.keys().filter_map(|scope| match scope {
            Scope::Project(project) => Some(project),
            Scope::User => None,
        });
        let projects: BTreeSet<_> = listed
            .chain(due.records.said.iter().map(|record| &record.project))
            .chain(boxes.keys())
            .cloned()
            .collect();
        let tasks = tasks_of(&due.records);
        let owners = owners(&due.records, &boxes);
        let mut out = Outcome::default();
        for project in projects {
            let mut one = OneProject {
                list: self,
                seen,
                secrets: &secrets,
                due,
                now: match fresh {
                    Some(at) if due.fresh => rfc3339_utc_seconds(at),
                    _ => self.now(),
                },
                heard: heard_in(&project, seen, due, fresh),
                tasks: &tasks,
                owners: &owners,
                found: boxes.remove(&project),
                typed: Vec::new(),
                items: BTreeMap::new(),
                drawn: BTreeSet::new(),
                project,
                out: &mut out,
            };
            one.read_box();
            one.check_items();
            one.bring_back();
            one.check_lines()?;
        }
        Ok(out)
    }
}

fn place(hold: &mut Hold, places: Vec<NodeId>) {
    let places = places.into_iter().enumerate();
    hold.places.extend(places.map(|(place, id)| (id, place)));
}

fn tasks_of(records: &Records) -> Tasks {
    let said = records.said.iter();
    said.map(|record| ((record.chat.clone(), record.seq), record.task.clone()))
        .collect()
}

/// The project whose chat or box names each item.
fn owners(records: &Records, boxes: &BTreeMap<ProjectId, Found>) -> BTreeMap<NodeId, ProjectId> {
    let mut owners = BTreeMap::new();
    for record in &records.said {
        let project = || record.project.clone();
        owners.entry(record.item.clone()).or_insert_with(project);
    }
    for (project, found) in boxes {
        let Found::Read(file) = found else {
            continue;
        };
        for line in &file.lines {
            let project = || project.clone();
            owners.entry(line.item.clone()).or_insert_with(project);
        }
    }
    owners
}

/// The records of `project` whose words may be an item, without those from before a fresh start; one the new ledger names is from after it, whatever the clock said (C1).
fn heard_in<'a>(
    project: &ProjectId,
    seen: &Current<'_>,
    due: &'a Due,
    fresh: Option<SystemTime>,
) -> Vec<Heard<'a>> {
    let is_after = |record: &Remembered| {
        parse_rfc3339(&record.at) > fresh || seen.knows(&added_key(&record.item))
    };
    let said = due.records.said.iter();
    said.filter(|record| record.project == *project && is_after(record))
        .filter_map(|record| {
            let Ok((text, span)) = words_of(&record.spans) else {
                tracing::warn!(item = %record.item, "a remembered record has no words that may be an item");
                return None;
            };
            Some(Heard { record, text, span })
        })
        .collect()
}

/// The comparison of one project's items.
struct OneProject<'a> {
    list: &'a PendingList,
    seen: &'a Current<'a>,
    secrets: &'a Secrets<'a>,
    due: &'a Due,
    now: String,
    heard: Vec<Heard<'a>>,
    tasks: &'a Tasks,
    owners: &'a BTreeMap<NodeId, ProjectId>,
    found: Option<Found>,
    typed: Vec<Typed>,
    /// The items that stay or come back.
    items: BTreeMap<NodeId, Kept>,
    drawn: BTreeSet<NodeId>,
    project: ProjectId,
    out: &'a mut Outcome,
}

impl OneProject<'_> {
    /// Works the typed lines out from the spans; the file's own lines give only the ids (C1).
    fn read_box(&mut self) {
        let Some(Found::Read(file)) = &self.found else {
            return;
        };
        let Ok((typed, _)) = typed_lines(&file.spans) else {
            tracing::warn!(project = %self.project, "a preferences box has a line that may not be there, so its items stay");
            self.found = Some(Found::Unread);
            return;
        };
        let item_of = |text: &str| {
            let folded = fold(text);
            let line = file.lines.iter().find(|line| fold(&line.text) == folded);
            line.map(|line| line.item.clone())
        };
        self.typed = typed
            .into_iter()
            .map(|text| Typed {
                item: item_of(&text),
                text,
            })
            .collect();
    }

    fn line_of(&self, id: &NodeId) -> Option<&Typed> {
        self.typed
            .iter()
            .find(|line| line.item.as_ref() == Some(id))
    }

    fn check_items(&mut self) {
        let seen = self.seen;
        let scope = Scope::Project(self.project.clone());
        for (id, item) in seen.state.pending.get(&scope).into_iter().flatten() {
            if seen.knows(&left_key(id)) {
                self.leave(id, "it had left");
            } else {
                self.check_item(id, item);
            }
        }
    }

    fn is_listed(&self, id: &NodeId) -> bool {
        let own = Scope::Project(self.project.clone());
        let items = self.seen.state.pending.get(&own);
        items.is_some_and(|items| items.contains_key(id))
    }

    /// Whether another project has an item with this id.
    fn is_elsewhere(&self, id: &NodeId) -> bool {
        let own = Scope::Project(self.project.clone());
        let mut lists = self.seen.state.pending.iter();
        lists.any(|(scope, items)| *scope != own && items.contains_key(id))
    }

    /// Whether this id is another project's: named there, or listed there and named nowhere.
    fn is_anothers(&self, id: &NodeId) -> bool {
        match self.owners.get(id) {
            Some(owner) => *owner != self.project,
            None => self.is_elsewhere(id),
        }
    }

    fn leave(&mut self, id: &NodeId, why: &'static str) {
        let [left, remove] = off_the_list(id, &self.project, Left::SourceGone);
        // Another project's file under this name mustn't end that project's items.
        if !self.is_elsewhere(id) && !self.is_anothers(id) {
            self.out.changes.push(left);
        }
        self.out.changes.push(remove);
        self.out.hidden.insert(id.clone());
        self.out.touched.insert(self.project.clone());
        self.out.note(id, why);
    }

    /// The first of an item's own sources that has its words, and all that may stay.
    fn sources(&self, id: &NodeId, kept: &Kept) -> (Option<String>, Vec<Source>) {
        let (mut words, mut stay) = (None, Vec::new());
        for source in &kept.source {
            let found = match source {
                Source::Said { chat, seq, span } => {
                    if self.due.records.read.contains(chat) {
                        let heard = self.heard.iter().find(|heard| {
                            let record = heard.record;
                            record.item == *id
                                && record.chat == *chat
                                && (record.seq, heard.span) == (*seq, *span)
                        });
                        let Some(heard) = heard else {
                            continue;
                        };
                        Some(heard.text.clone())
                    } else {
                        None
                    }
                }
                Source::Form { .. } => match (&self.found, self.line_of(id)) {
                    (Some(Found::Unread), _) => None,
                    (_, Some(line)) => Some(line.text.clone()),
                    (_, None) => continue,
                },
            };
            words = words.or(found);
            stay.push(source.clone());
        }
        (words, stay)
    }

    fn check_item(&mut self, id: &NodeId, item: &Item) {
        let kept = Kept::read(id, &self.project, item);
        let unread = self.due.records.unread || matches!(self.found, Some(Found::Unread));
        if kept.is_none() && unread {
            self.out
                .wait(id, "it can't be read, and neither can every source");
            return;
        }
        let (mut words, stay) = match &kept {
            Some(kept) => self.sources(id, kept),
            None => (None, Vec::new()),
        };
        let text = kept.as_ref().map(|kept| kept.text.clone());
        let at = kept
            .as_ref()
            .map_or_else(String::new, |kept| kept.at.clone());
        let mut new = Kept::new(id.clone(), self.project.clone(), String::new(), at);
        new.candidate = kept.as_ref().and_then(|kept| kept.candidate.clone());
        new.acts = kept.as_ref().is_some_and(|kept| kept.acts);
        for source in stay {
            new.take(source);
        }
        self.gather(&mut new, &mut words);
        if new.source.is_empty() {
            self.leave(id, "its source is gone");
            return;
        }
        let was = text.filter(|text| words.as_ref().is_none_or(|words| fold(words) == fold(text)));
        let put_back = was.is_none();
        new.text = was.or(words).unwrap_or_default();
        if put_back {
            if !self.secrets.allow(&new.text) {
                self.out.wait(id, "its text can't be put back yet");
                return;
            }
            self.out.texts.insert(id.clone(), new.text.clone());
            self.out.note(id, "its text is put back");
        }
        if new.item() != *item {
            self.out.changes.push(new.put());
            self.out.touched.insert(self.project.clone());
        }
        self.items.insert(id.clone(), new);
    }

    /// Gives an item what the chats and the box have for its id: missing sources, words when it has none, and when it was last said (M1).
    fn gather(&self, item: &mut Kept, words: &mut Option<String>) {
        let id = item.id.clone();
        for heard in self.heard.iter().filter(|heard| heard.record.item == id) {
            let record = heard.record;
            let said = super::Said {
                seq: record.seq,
                at: record.at.clone(),
                task: record.task.clone(),
            };
            if !item.source.contains(&heard.source()) {
                item.take_said((&record.chat, heard.span), &said, self.tasks);
            }
            words.get_or_insert_with(|| heard.text.clone());
            if parse_rfc3339(&record.at) > parse_rfc3339(&item.at) {
                item.at.clone_from(&record.at);
            }
        }
        if let Some(line) = self.line_of(&item.id) {
            item.take(BOX);
            words.get_or_insert_with(|| line.text.clone());
        }
        if item.at.is_empty() {
            item.at.clone_from(&self.now);
        }
    }

    /// Puts an item back whose `/remember` is in a chat while the list hasn't got it (M1).
    fn bring_back(&mut self) {
        let named: BTreeSet<_> = self
            .heard
            .iter()
            .map(|heard| heard.record.item.clone())
            .collect();
        for id in named {
            if self.seen.knows(&left_key(&id)) || self.is_listed(&id) || self.is_anothers(&id) {
                continue;
            }
            let mut words = None;
            let mut item = Kept::new(id, self.project.clone(), String::new(), String::new());
            self.gather(&mut item, &mut words);
            item.text = words.unwrap_or_default();
            self.put_on(item);
        }
    }

    /// Puts an item on the list, unless its words can't be checked or hold a secret.
    fn put_on(&mut self, item: Kept) -> bool {
        if !self.secrets.allow(&item.text) {
            self.out.note(&item.id, "its text can't go on the list yet");
            return false;
        }
        self.out.changes.extend(item.on_the_list());
        self.out.touched.insert(self.project.clone());
        self.items.insert(item.id.clone(), item);
        true
    }

    /// Makes the items of box lines that have none and never had one, and names them in the box's file (M2, C1).
    fn check_lines(&mut self) -> Result<(), DreamError> {
        let mut renamed = BTreeMap::new();
        for line in std::mem::take(&mut self.typed) {
            if let Some(id) = &line.item
                && (self.items.contains_key(id)
                    || (self.out.hidden.contains(id) && self.is_listed(id))
                    || self.seen.knows(&left_key(id)))
            {
                self.out.places.push(id.clone());
                continue;
            }
            let lost = line
                .item
                .filter(|id| self.seen.knows(&added_key(id)) && !self.is_anothers(id));
            let folded = fold(&line.text);
            let same = self
                .items
                .values_mut()
                .find(|item| fold(&item.text) == folded);
            let id = if let Some(item) = same {
                item.take(BOX);
                self.out.changes.push(item.put());
                self.out.touched.insert(self.project.clone());
                item.id.clone()
            } else {
                let id = match lost {
                    Some(id) => id,
                    None => self.list.new_id(self.seen, &self.drawn)?,
                };
                self.drawn.insert(id.clone());
                let (project, now) = (self.project.clone(), self.now.clone());
                let mut item = Kept::new(id.clone(), project, line.text, now);
                item.take(BOX);
                if !self.put_on(item) {
                    continue;
                }
                id
            };
            renamed.insert(folded, id.clone());
            self.out.places.push(id);
        }
        if let Some(Found::Read(file)) = &mut self.found
            && !renamed.is_empty()
        {
            let mut file = file.clone();
            for line in &mut file.lines {
                if let Some(id) = renamed.remove(&fold(&line.text)) {
                    line.item = id;
                }
            }
            let (typed, _) = typed_lines(&file.spans).unwrap_or_default();
            for text in typed {
                if let Some(item) = renamed.remove(&fold(&text)) {
                    file.lines.push(BoxLine { text, item });
                }
            }
            self.out.boxes.push(file);
        }
        Ok(())
    }
}
