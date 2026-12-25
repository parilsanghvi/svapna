//! What the grouping asks of the chats' own records (V2.5 D5 SO1, SO8, GR9).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use svapna_memory::NodeId;
use svapna_store::{ChatId, Clock, Store};

use crate::change::{Change, CorrectedBy, Event, Label};
use crate::labels::{Evidence, Facts};
use crate::reading::Chat;
use crate::state::LedgerState;

/// Which memories were in front of the tasks; each chat is read once.
pub struct Seen<'a> {
    /// The chats' records.
    pub store: &'a Store,
    /// The calendar.
    pub clock: &'a (dyn Clock + 'a),
    /// The ledger.
    pub state: &'a LedgerState,
    /// The tasks and messages.
    pub facts: &'a Facts,
    /// What git shows.
    pub evidence: &'a Evidence,
    /// Every memory each task had, by chat.
    pub known: Mutex<BTreeMap<ChatId, BTreeMap<String, BTreeSet<NodeId>>>>,
}

impl Seen<'_> {
    /// Whether `task` had the memory in its first slot or opened it; not when its chat can't be read.
    #[must_use]
    pub fn had(&self, chat: &ChatId, task: &str, memory: &NodeId) -> bool {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let tasks = known
            .entry(chat.clone())
            .or_insert_with(|| self.tasks(chat));
        tasks.get(task).is_some_and(|had| had.contains(memory))
    }

    fn tasks(&self, chat: &ChatId) -> BTreeMap<String, BTreeSet<NodeId>> {
        let known = self.facts.chats.iter().find(|known| known.chat == *chat);
        let records = (self.state, self.facts, self.evidence);
        let read = known.and_then(|known| {
            let read = Chat::read(self.store, known, records, self.clock);
            read.unwrap_or_default()
        });
        let tasks = read.into_iter().flat_map(|chat| chat.tasks);
        tasks
            .map(|task| {
                // What the agent only named wasn't in front of it.
                let had = task.shown.into_iter().chain(task.opened);
                (task.id, had.collect())
            })
            .collect()
    }
}

/// What the user corrected, tonight's labels included.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Corrections {
    /// The tasks with a correction.
    pub tasks: BTreeSet<String>,
    /// The messages that tonight's labels take as corrections.
    pub messages: BTreeSet<(ChatId, u64)>,
}

impl Corrections {
    /// From the ledger and the events that D2 has for tonight.
    #[must_use]
    pub fn of(state: &LedgerState, tonight: &[Change]) -> Self {
        let open = state.tasks.iter();
        let open = open.filter(|(_, seen)| !seen.corrections.is_empty());
        let ended = state.labels.iter();
        let ended = ended.filter(|(_, known)| known.label == Label::Corrected);
        let tasks = open
            .map(|(task, _)| task)
            .chain(ended.map(|(task, _)| task));
        let mut all = Self {
            tasks: tasks.cloned().collect(),
            messages: BTreeSet::new(),
        };
        for change in tonight {
            let Change::Event { event, .. } = change else {
                continue;
            };
            match event {
                Event::Correction {
                    chat,
                    task,
                    by,
                    message,
                    ..
                } => {
                    all.tasks.insert(task.clone());
                    if let (CorrectedBy::Words, Some(message)) = (by, message) {
                        all.messages.insert((chat.clone(), *message));
                    }
                }
                Event::Label {
                    task,
                    label: Label::Corrected,
                    ..
                } => {
                    all.tasks.insert(task.clone());
                }
                _ => {}
            }
        }
        all
    }
}
