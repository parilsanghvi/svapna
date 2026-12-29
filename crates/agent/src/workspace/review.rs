//! The review step before a bring-back (O6 S, U, K, A, R): which waiting tasks are held for the user, the card that covers them, its answer, and their repair.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::ControlFlow;
use std::path::Path;

use serde_json::{Map, Value, json};
use svapna_protocol::{
    AgentReview, ChatEvent, ChatMode, GateChange, ReviewAnswer, ReviewCardTask, ReviewDetail,
    ReviewLevel, ReviewReason, ReviewRow, ReviewSection, ReviewSectionKind, TaskClosedAs,
    TaskReview,
};
use svapna_store::{ChatId, Store, StoreError};

use super::bring::{
    BROUGHT_TYPE, BringError, Finished, HELD_TYPE, STARTED_TYPE, brought_back_tasks, ids_of,
    now_text, strings_of, to_map, type_of, waiting,
};
use super::commit::whole_change;
use super::{ChangedPath, risky_paths};
use crate::gate::{ConfigNow, REVIEW_FIELD, ReviewServices, WholeFloor, change_wire, whole_floor};
use crate::records::event_of_record;
use crate::task::FINISHED_TYPE;

/// `tasks.jsonl`'s record of an answered review card (D3).
pub const REVIEW_ANSWERED_TYPE: &str = "reviewAnswered";
/// The risky paths a card showed, uncut: stored-only on its event, and on its answer's record (K2, D3).
pub const RISKY_PATHS_FIELD: &str = "riskyPaths";
/// `reviewAnswered`'s answer for a pressed Bring back (D3).
const BROUGHT: &str = "broughtBack";
/// `reviewAnswered`'s answer for Keep in the private copy (D3).
const KEPT: &str = "kept";
/// The most paths one merged reason names (U2).
const MAX_REASON_PATHS: usize = 100;
/// The most paths one section lists (K2).
const MAX_SECTION_PATHS: usize = 500;
/// The id that stands for the whole change when an `inspect` card flags no section (K3).
const DIFF_ID: &str = "diff";

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A stored review card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCard {
    /// Its id.
    pub card_id: String,
    /// The tasks it covers, in order.
    pub task_ids: Vec<String>,
    /// Its whole change's base; `None` for a clone that began empty.
    pub base_commit: Option<String>,
    /// Its whole change's head.
    pub head_commit: String,
    /// The chat's mode when it was stored.
    pub mode: ChatMode,
    /// Its level.
    pub level: ReviewLevel,
    /// Its reasons.
    pub reasons: Vec<ReviewReason>,
    /// Its sections.
    pub sections: Vec<ReviewSection>,
    /// The risky paths it showed, uncut.
    pub risky_paths: Vec<String>,
}

impl StoredCard {
    fn of(record: &Map<String, Value>) -> Option<Self> {
        let ChatEvent::ReviewCard {
            card_id,
            task_ids,
            base_commit,
            head_commit,
            mode,
            level,
            reasons,
            sections,
            ..
        } = event_of_record(record)?
        else {
            return None;
        };
        Some(Self {
            card_id,
            task_ids,
            base_commit,
            head_commit,
            mode,
            level,
            reasons,
            sections,
            risky_paths: strings_of(record, RISKY_PATHS_FIELD),
        })
    }

    /// Whether `opened` has what Bring back needs: nothing below `inspect`, else each flagged section, or the whole diff when none is flagged (K3, A2).
    #[must_use]
    pub fn opened_enough(&self, opened: &[String]) -> bool {
        if self.level != ReviewLevel::Inspect {
            return true;
        }
        let has = |id: &str| opened.iter().any(|o| o == id);
        let mut flagged = self.sections.iter().filter(|s| s.flagged).peekable();
        if flagged.peek().is_none() {
            return has(DIFF_ID);
        }
        flagged.all(|s| has(&s.id))
    }
}

/// A task's last review answer (D3).
#[derive(Debug, Clone)]
struct LastAnswer {
    card_id: String,
    brought: bool,
    risky_paths: Vec<String>,
}

/// The chat's review cards and answers, from its records (R4).
#[derive(Debug, Clone, Default)]
pub struct ReviewBook {
    cards: Vec<StoredCard>,
    answered: HashSet<String>,
    last: HashMap<String, LastAnswer>,
}

impl ReviewBook {
    /// The book the chat's records give. Blocking.
    /// # Errors
    /// A store failure.
    pub fn read(store: &Store, chat: &ChatId) -> Result<Self, StoreError> {
        let mut book = Self::default();
        for record in store.read_tasks(chat)? {
            book.apply(&record);
        }
        store.scan_messages(chat, |record| {
            book.apply(&record);
            ControlFlow::Continue(())
        })?;
        Ok(book)
    }

    /// Applies one record of `messages.jsonl` or `tasks.jsonl`.
    pub fn apply(&mut self, record: &Map<String, Value>) {
        match type_of(record) {
            Some("reviewCard") => self.cards.extend(StoredCard::of(record)),
            Some(REVIEW_ANSWERED_TYPE) => {
                let text = |key: &str| record.get(key).and_then(Value::as_str);
                let card_id = text("cardId").unwrap_or_default().to_owned();
                self.answered.insert(card_id.clone());
                for task in ids_of(record) {
                    self.last.insert(
                        task,
                        LastAnswer {
                            card_id: card_id.clone(),
                            brought: text("answer") == Some(BROUGHT),
                            risky_paths: strings_of(record, RISKY_PATHS_FIELD),
                        },
                    );
                }
            }
            _ => {}
        }
    }

    /// The chat's pending card: its newest one, unless answered (U1, R4).
    #[must_use]
    pub fn pending(&self) -> Option<&StoredCard> {
        self.cards
            .last()
            .filter(|c| !self.answered.contains(&c.card_id))
    }

    /// The task's last answer, when it is Bring back (A5).
    fn covered(&self, task_id: &str) -> Option<&LastAnswer> {
        self.last.get(task_id).filter(|a| a.brought)
    }

    /// The newest card naming a waiting task with no Bring back answer (U2).
    fn shown(&self, waiting: &[Finished]) -> Option<&StoredCard> {
        self.cards.iter().rev().find(|card| {
            waiting
                .iter()
                .any(|f| self.covered(&f.task_id).is_none() && card.task_ids.contains(&f.task_id))
        })
    }
}

/// A card to store and send.
#[derive(Debug, Clone, PartialEq)]
pub struct NewCard {
    /// Its id.
    pub card_id: String,
    /// The tasks it covers, in order.
    pub task_ids: Vec<String>,
    /// Its event.
    pub event: ChatEvent,
    risky_paths: Vec<String>,
}

impl NewCard {
    /// What its record stores besides the event (K2).
    #[must_use]
    pub fn stored_only(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert(RISKY_PATHS_FIELD.to_owned(), json!(self.risky_paths));
        out
    }
}

/// What a waiting task's `finished` record keeps for a review (D2).
#[derive(Debug, Clone)]
struct Reviewed {
    review: TaskReview,
    agent: Option<AgentReview>,
    summary: Option<String>,
    guard_paths: Vec<String>,
    guard_paths_omitted: u32,
    changed_by_checks: Vec<GateChange>,
}

impl Reviewed {
    /// A task closed before reviews existed has no floor (D5); a review that can't be read holds the task.
    fn of(tasks: &[Map<String, Value>], task_id: &str) -> Self {
        let record = tasks.iter().find(|r| {
            type_of(r) == Some(FINISHED_TYPE)
                && r.get("taskId").and_then(Value::as_str) == Some(task_id)
        });
        let gate = record.and_then(|r| r.get("gate"));
        let review = gate.and_then(|g| g.get(REVIEW_FIELD));
        let part = |value: Option<&Value>, key: &str| value.and_then(|v| v.get(key)).cloned();
        let no_reasons = |level| TaskReview {
            level,
            reasons: Vec::new(),
        };
        Self {
            review: review.map_or(no_reasons(ReviewLevel::Auto), |r| {
                serde_json::from_value(r.clone()).unwrap_or(no_reasons(ReviewLevel::Inspect))
            }),
            agent: part(review, "agent").and_then(|v| serde_json::from_value(v).ok()),
            summary: record
                .and_then(|r| r.get("summary"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            guard_paths: part(review, "guardPaths")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
            guard_paths_omitted: part(review, "guardPathsOmitted")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
            changed_by_checks: part(gate, "changedByChecks")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
        }
    }
}

/// One merged reason while its sources are added (U2).
#[derive(Debug)]
struct Merged {
    level: ReviewLevel,
    paths: Option<Vec<String>>,
    total: u32,
}

/// U2's reasons: in the table's order, equal rows and details merged, paths united in change order and cut again, one `agent` reason at its highest level.
fn merged_reasons(
    sources: impl IntoIterator<Item = ReviewReason>,
    changes: &[ChangedPath],
) -> Vec<ReviewReason> {
    let mut rows: BTreeMap<(ReviewRow, Option<ReviewDetail>), Merged> = BTreeMap::new();
    for reason in sources {
        let named = reason.paths.as_ref().map_or(0, Vec::len);
        let total = count(named).saturating_add(reason.omitted.unwrap_or(0));
        let row = rows
            .entry((reason.row, reason.detail))
            .or_insert_with(|| Merged {
                level: reason.level,
                paths: None,
                total: 0,
            });
        row.level = row.level.max(reason.level);
        row.total = row.total.max(total);
        if let Some(paths) = reason.paths {
            row.paths.get_or_insert_default().extend(paths);
        }
    }
    if rows.contains_key(&(ReviewRow::Agent, Some(ReviewDetail::Inspect))) {
        rows.remove(&(ReviewRow::Agent, Some(ReviewDetail::Approve)));
    }
    let order: HashMap<&str, usize> = changes.iter().map(|c| c.path.as_str()).zip(0..).collect();
    rows.into_iter()
        .map(|((row, detail), merged)| {
            let mut omitted = None;
            let paths = merged.paths.map(|mut paths| {
                let mut seen = HashSet::new();
                paths.retain(|p| seen.insert(p.clone()));
                paths.sort_by_key(|p| order.get(p.as_str()).copied().unwrap_or(usize::MAX));
                let total = merged.total.max(count(paths.len()));
                paths.truncate(MAX_REASON_PATHS);
                omitted = Some(total - count(paths.len()));
                paths
            });
            ReviewReason {
                row,
                level: merged.level,
                paths,
                omitted,
                detail,
            }
        })
        .collect()
}

/// The paths in `in_change` that any source names, and the most any one source counts, never a sum (K2).
fn united<'a>(
    in_change: &HashSet<&String>,
    sources: impl IntoIterator<Item = (Vec<&'a String>, u32)>,
) -> (HashSet<&'a String>, u32) {
    let mut paths = HashSet::new();
    let mut total = 0;
    for (named, omitted) in sources {
        let within: HashSet<&String> = named
            .into_iter()
            .filter(|p| in_change.contains(p))
            .collect();
        total = total.max(count(within.len()).saturating_add(omitted));
        paths.extend(within);
    }
    (paths, total)
}

/// K2's sections of the whole change, the empty ones left out; `carried` is the shown card's.
fn sections(
    level: ReviewLevel,
    changes: &[ChangedPath],
    whole: &WholeFloor,
    tasks: &[Reviewed],
    carried: &[ReviewSection],
) -> Vec<ReviewSection> {
    use ReviewSectionKind as Kind;
    let in_change: HashSet<&String> = changes.iter().map(|c| &c.path).collect();
    let stored_critical = tasks
        .iter()
        .flat_map(|t| &t.review.reasons)
        .filter(|r| r.row == ReviewRow::CriticalPath)
        .map(|r| (r.paths.iter().flatten().collect(), r.omitted.unwrap_or(0)));
    let carried_critical = carried
        .iter()
        .filter(|s| s.kind == Kind::CriticalPaths)
        .map(|s| (s.paths.iter().map(|c| &c.path).collect(), s.omitted));
    let (critical, critical_total) = united(
        &in_change,
        [(whole.critical.iter().collect(), 0)]
            .into_iter()
            .chain(stored_critical)
            .chain(carried_critical),
    );
    let (weakened, weakened_total) = united(
        &in_change,
        tasks
            .iter()
            .map(|t| (t.guard_paths.iter().collect(), t.guard_paths_omitted)),
    );
    let surface: HashSet<&String> = whole.surface.iter().collect();
    let risky: HashSet<&String> = whole.risky.iter().collect();
    let by_checks: HashSet<&String> = tasks
        .iter()
        .flat_map(|t| &t.changed_by_checks)
        .map(|c| &c.path)
        .collect();
    let rest: HashSet<&String> = changes
        .iter()
        .map(|c| &c.path)
        .filter(|p| {
            [&critical, &weakened, &surface, &risky]
                .iter()
                .all(|s| !s.contains(p))
        })
        .collect();
    let inspect = level == ReviewLevel::Inspect;
    [
        (
            "criticalPaths",
            Kind::CriticalPaths,
            inspect,
            critical,
            critical_total,
        ),
        (
            "weakenedTests",
            Kind::WeakenedTests,
            inspect,
            weakened,
            weakened_total,
        ),
        (
            "testsAndCheckConfig",
            Kind::TestsAndCheckConfig,
            false,
            surface,
            0,
        ),
        ("riskyPaths", Kind::RiskyPaths, false, risky, 0),
        (
            "changedByChecks",
            Kind::ChangedByChecks,
            false,
            by_checks,
            0,
        ),
        ("rest", Kind::Rest, false, rest, 0),
    ]
    .into_iter()
    .filter_map(|(id, kind, flagged, named, total)| {
        let within: Vec<&ChangedPath> =
            changes.iter().filter(|c| named.contains(&c.path)).collect();
        let total = total.max(count(within.len()));
        let paths: Vec<GateChange> = within
            .into_iter()
            .take(MAX_SECTION_PATHS)
            .map(change_wire)
            .collect();
        (!paths.is_empty()).then(|| ReviewSection {
            id: id.to_owned(),
            kind,
            flagged,
            omitted: total - count(paths.len()),
            paths,
        })
    })
    .collect()
}

/// The review of a run of waiting tasks together (U2, K1).
#[derive(Debug)]
struct Union {
    base: Option<String>,
    head: String,
    level: ReviewLevel,
    reasons: Vec<ReviewReason>,
    tasks: Vec<ReviewCardTask>,
    sections: Vec<ReviewSection>,
    risky: Vec<String>,
}

impl Union {
    fn task_ids(&self) -> Vec<String> {
        self.tasks.iter().map(|t| t.task_id.clone()).collect()
    }

    /// U5: whether `card` still says what a card stored now would.
    fn is(&self, card: &StoredCard) -> bool {
        card.task_ids == self.task_ids()
            && card.level == self.level
            && card.reasons == self.reasons
            && card.sections == self.sections
            && card.risky_paths == self.risky
    }

    fn into_card(self, mode: ChatMode) -> Box<NewCard> {
        let card_id = uuid::Uuid::now_v7().to_string();
        let task_ids = self.task_ids();
        Box::new(NewCard {
            card_id: card_id.clone(),
            task_ids: task_ids.clone(),
            event: ChatEvent::ReviewCard {
                card_id,
                task_ids,
                base_commit: self.base,
                head_commit: self.head,
                mode,
                level: self.level,
                reasons: self.reasons,
                tasks: self.tasks,
                sections: self.sections,
            },
            risky_paths: self.risky,
        })
    }
}

/// What the review step reads of a chat.
struct Waiting<'a> {
    services: &'a ReviewServices,
    store: &'a Store,
    chat: &'a ChatId,
    root: String,
    checkout: Option<String>,
    tasks: Vec<Map<String, Value>>,
    base: Option<String>,
    list: Vec<Finished>,
}

impl<'a> Waiting<'a> {
    fn read(
        services: &'a ReviewServices,
        store: &'a Store,
        chat: &'a ChatId,
    ) -> Result<Self, BringError> {
        let record = store.read_workspace(chat)?;
        let ready = crate::task::ready_clone(record.as_ref()).ok_or(BringError::ReadOnly)?;
        let tasks = store.read_tasks(chat)?;
        let (base, list) = waiting(&tasks, ready.start_base());
        Ok(Self {
            services,
            store,
            chat,
            root: ready.path.clone().unwrap_or_default(),
            checkout: ready.checkout.clone(),
            tasks,
            base,
            list,
        })
    }

    fn starts_with(&self, task_ids: &[String]) -> bool {
        self.list
            .iter()
            .map(|f| &f.task_id)
            .take(task_ids.len())
            .eq(task_ids)
    }

    /// U2 and K2 over the first `count` waiting tasks, the whole change being what Bring back would write of them.
    fn union(&self, book: &ReviewBook, count: usize) -> Result<Union, BringError> {
        let covered = &self.list[..count];
        let head = covered
            .last()
            .and_then(|f| f.commit.clone())
            .ok_or(BringError::ReadOnly)?;
        let project = self.store.chat_meta(self.chat)?.project_id;
        let now = ConfigNow::read(self.services, &project);
        let (changes, files) = whole_change(
            &self.services.env,
            self.store,
            self.chat,
            self.base.as_deref(),
            &head,
        )?;
        let whole = whole_floor(
            self.services,
            Path::new(&self.root),
            self.checkout.as_deref(),
            &changes,
            &files,
            &now,
        );
        let reviewed: Vec<Reviewed> = covered
            .iter()
            .map(|f| Reviewed::of(&self.tasks, &f.task_id))
            .collect();
        let shown = book.shown(covered);
        let sources = reviewed
            .iter()
            .flat_map(|t| &t.review.reasons)
            .chain(&whole.reasons)
            .chain(shown.iter().flat_map(|c| &c.reasons))
            .cloned();
        let reasons = merged_reasons(sources, &changes);
        let level = reasons
            .iter()
            .map(|r| r.level)
            .chain(reviewed.iter().map(|t| t.review.level))
            .chain(shown.map(|c| c.level))
            .max()
            .unwrap_or_default();
        let carried = shown.map_or(&[][..], |c| &c.sections);
        let sections = sections(level, &changes, &whole, &reviewed, carried);
        let tasks = covered
            .iter()
            .zip(reviewed)
            .map(|(f, t)| ReviewCardTask {
                task_id: f.task_id.clone(),
                level: t.review.level,
                summary: t.summary,
                agent_review: t.agent,
            })
            .collect();
        Ok(Union {
            base: self.base.clone(),
            head,
            level,
            reasons,
            tasks,
            sections,
            risky: whole.risky,
        })
    }
}

/// What a task's close leads to (S).
#[derive(Debug, Clone, PartialEq)]
pub enum Closed {
    /// The task is not one to bring back, or the pending card already covers it.
    Nothing,
    /// P2.8 brings it back, or holds it, as it does for any close.
    Bring,
    /// The waiting tasks are held on this card.
    Card(Box<NewCard>),
}

/// S1 to S4, right after `task_id` closed: whether P2.8 goes on, or a card holds every waiting task. Blocking.
/// # Errors
/// As for `bring_back`; nothing may be written then.
pub fn closed(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    mode: ChatMode,
) -> Result<Closed, BringError> {
    let waiting = Waiting::read(services, store, chat)?;
    let done = waiting
        .list
        .iter()
        .any(|f| f.task_id == task_id && f.closed_as == TaskClosedAs::Done);
    if !done {
        return Ok(Closed::Nothing);
    }
    if waiting.list.len() == 1
        && Reviewed::of(&waiting.tasks, task_id).review.level == ReviewLevel::Auto
    {
        return Ok(Closed::Bring);
    }
    let book = ReviewBook::read(store, chat)?;
    let union = waiting.union(&book, waiting.list.len())?;
    Ok(if union.level == ReviewLevel::Auto {
        Closed::Bring
    } else if book.pending().is_some_and(|card| union.is(card)) {
        Closed::Nothing
    } else {
        Closed::Card(union.into_card(mode))
    })
}

/// What "Bring back now" leads to (U5).
#[derive(Debug, Clone, PartialEq)]
pub enum Clicked {
    /// No task waits.
    Nothing,
    /// Every waiting task goes, the click being G7's consent.
    Bring,
    /// Every waiting task already has its answer, which covers what is risky now (A5).
    Answered {
        /// The tasks, in order.
        task_ids: Vec<String>,
        /// The risky paths their cards showed.
        consented_risky_paths: Vec<String>,
    },
    /// The pending card still says it all.
    Pending {
        /// Its tasks, in order.
        task_ids: Vec<String>,
        /// The card.
        card_id: String,
    },
    /// This card must be answered first.
    Card(Box<NewCard>),
}

/// U5, before anything is written. Blocking.
/// # Errors
/// As for `bring_back`.
pub fn clicked(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    mode: ChatMode,
) -> Result<Clicked, BringError> {
    let waiting = Waiting::read(services, store, chat)?;
    if waiting.list.is_empty() {
        return Ok(Clicked::Nothing);
    }
    let book = ReviewBook::read(store, chat)?;
    let union = waiting.union(&book, waiting.list.len())?;
    if union.level == ReviewLevel::Auto {
        return Ok(Clicked::Bring);
    }
    let answers: Option<Vec<&LastAnswer>> = waiting
        .list
        .iter()
        .map(|f| book.covered(&f.task_id))
        .collect();
    if let Some(answers) = answers {
        let consented: Vec<String> = answers
            .into_iter()
            .flat_map(|a| a.risky_paths.iter().cloned())
            .collect();
        if union.risky.iter().all(|p| consented.contains(p)) {
            return Ok(Clicked::Answered {
                task_ids: union.task_ids(),
                consented_risky_paths: consented,
            });
        }
    }
    if let Some(card) = book.pending().filter(|card| union.is(card)) {
        return Ok(Clicked::Pending {
            task_ids: card.task_ids.clone(),
            card_id: card.card_id.clone(),
        });
    }
    Ok(Clicked::Card(union.into_card(mode)))
}

/// B6 and M3 of the catch-up: what held work leads to without a press. A task closed with Close task keeps everything waiting unless its card was answered, and risky paths go only when a card showed them. Blocking.
/// # Errors
/// As for `bring_back`; nothing may be written then.
pub fn held_again(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    mode: ChatMode,
) -> Result<Clicked, BringError> {
    let waiting = Waiting::read(services, store, chat)?;
    let book = ReviewBook::read(store, chat)?;
    let needs_press = waiting
        .list
        .iter()
        .any(|f| f.closed_as != TaskClosedAs::Done && book.covered(&f.task_id).is_none());
    if needs_press {
        return Ok(Clicked::Nothing);
    }
    Ok(match clicked(services, store, chat, mode)? {
        Clicked::Bring => Clicked::Answered {
            task_ids: waiting.list.iter().map(|f| f.task_id.clone()).collect(),
            consented_risky_paths: Vec::new(),
        },
        other => other,
    })
}

/// A3a, before a Bring back on `card` is stored: `None` when it showed every path that is risky now, else the card that replaces it. Blocking.
/// # Errors
/// As for `bring_back`; nothing may be stored then.
pub fn checked_answer(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    card: &StoredCard,
    mode: ChatMode,
) -> Result<Option<Box<NewCard>>, BringError> {
    let waiting = Waiting::read(services, store, chat)?;
    let (changes, _) = whole_change(
        &services.env,
        store,
        chat,
        card.base_commit.as_deref(),
        &card.head_commit,
    )?;
    let risky = risky_paths(&services.env, waiting.checkout.as_deref(), &changes);
    if risky.iter().all(|p| card.risky_paths.contains(p)) || !waiting.starts_with(&card.task_ids) {
        return Ok(None);
    }
    let book = ReviewBook::read(store, chat)?;
    let union = waiting.union(&book, card.task_ids.len())?;
    Ok(Some(union.into_card(mode)))
}

/// The `reviewAnswered` record of the user's answer (D3).
#[must_use]
pub fn answered(store: &Store, card: &StoredCard, answer: ReviewAnswer) -> Map<String, Value> {
    let answer = match answer {
        ReviewAnswer::BringBack => BROUGHT,
        ReviewAnswer::Keep => KEPT,
    };
    to_map(json!({
        "type": REVIEW_ANSWERED_TYPE,
        "cardId": card.card_id,
        "taskIds": card.task_ids,
        "answer": answer,
        "level": card.level,
        RISKY_PATHS_FIELD: card.risky_paths,
        "at": now_text(store),
    }))
}

/// Whether the record is a Bring back answer (D3).
pub(super) fn answers_bring_back(record: &Map<String, Value>) -> bool {
    type_of(record) == Some(REVIEW_ANSWERED_TYPE)
        && record.get("answer").and_then(Value::as_str) == Some(BROUGHT)
}

/// The event of a `reviewAnswered` record (D4, R2).
#[must_use]
pub fn answered_event(record: &Map<String, Value>) -> Option<ChatEvent> {
    if type_of(record) != Some(REVIEW_ANSWERED_TYPE) {
        return None;
    }
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    Some(ChatEvent::ReviewCardAnswered {
        card_id: text("cardId")?.to_owned(),
        answer: match text("answer")? {
            BROUGHT => ReviewAnswer::BringBack,
            KEPT => ReviewAnswer::Keep,
            _ => return None,
        },
    })
}

/// R2: the events of stored answers that have none, in `tasks.jsonl` order. Blocking.
/// # Errors
/// A store failure.
pub fn missing_answers(store: &Store, chat: &ChatId) -> Result<Vec<ChatEvent>, StoreError> {
    let tasks = store.read_tasks(chat)?;
    let mut missing: Vec<ChatEvent> = tasks.iter().filter_map(answered_event).collect();
    if missing.is_empty() {
        return Ok(missing);
    }
    let mut stored: HashSet<String> = HashSet::new();
    store.scan_messages(chat, |record| {
        if type_of(&record) == Some("reviewCardAnswered") {
            let card = record.get("cardId").and_then(Value::as_str);
            stored.extend(card.map(str::to_owned));
        }
        ControlFlow::Continue(())
    })?;
    missing.retain(|event| {
        matches!(event, ChatEvent::ReviewCardAnswered { card_id, .. } if !stored.contains(card_id))
    });
    Ok(missing)
}

/// A Bring back answer whose bring-back never began (R1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfinishedAnswer {
    card_id: String,
    /// Its tasks, in order.
    pub task_ids: Vec<String>,
    /// The risky paths its card showed.
    pub risky_paths: Vec<String>,
}

/// R1: each Bring back answer that no bring-back record follows, no later answer replaces, and whose tasks all still wait. Blocking.
/// # Errors
/// A store failure.
pub fn unfinished_answers(
    store: &Store,
    chat: &ChatId,
) -> Result<Vec<UnfinishedAnswer>, StoreError> {
    let tasks = store.read_tasks(chat)?;
    let mut book = ReviewBook::default();
    let mut open: Vec<UnfinishedAnswer> = Vec::new();
    for record in &tasks {
        let task_ids = ids_of(record);
        match type_of(record) {
            Some(REVIEW_ANSWERED_TYPE) => {
                book.apply(record);
                let card = record.get("cardId").and_then(Value::as_str);
                open.push(UnfinishedAnswer {
                    card_id: card.unwrap_or_default().to_owned(),
                    task_ids,
                    risky_paths: strings_of(record, RISKY_PATHS_FIELD),
                });
            }
            Some(STARTED_TYPE | BROUGHT_TYPE | HELD_TYPE) => {
                open.retain(|a| !a.task_ids.iter().any(|id| task_ids.contains(id)));
            }
            _ => {}
        }
    }
    let brought = brought_back_tasks(&tasks);
    open.retain(|a| {
        a.task_ids.iter().all(|id| {
            !brought.contains(id)
                && book
                    .covered(id)
                    .is_some_and(|last| last.card_id == a.card_id)
        })
    });
    Ok(open)
}

/// R3: the card a crash kept from being stored after the chat's last done task closed; `services` is asked for only when one may be missing. Blocking.
/// # Errors
/// As for `bring_back`.
pub fn missing_card(
    services: impl FnOnce() -> ReviewServices,
    store: &Store,
    chat: &ChatId,
    mode: ChatMode,
) -> Result<Option<Box<NewCard>>, BringError> {
    let record = store.read_workspace(chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Ok(None);
    };
    let tasks = store.read_tasks(chat)?;
    let (_, finished) = waiting(&tasks, ready.start_base());
    let Some(last) = finished.iter().rfind(|f| f.closed_as == TaskClosedAs::Done) else {
        return Ok(None);
    };
    let named = tasks.iter().any(|r| {
        matches!(
            type_of(r),
            Some(REVIEW_ANSWERED_TYPE | STARTED_TYPE | BROUGHT_TYPE | HELD_TYPE)
        ) && ids_of(r).contains(&last.task_id)
    });
    if named {
        return Ok(None);
    }
    let book = ReviewBook::read(store, chat)?;
    if book
        .cards
        .iter()
        .any(|c| c.task_ids.contains(&last.task_id))
    {
        return Ok(None);
    }
    let services = services();
    let waiting = Waiting::read(&services, store, chat)?;
    let union = waiting.union(&book, waiting.list.len())?;
    Ok((union.level != ReviewLevel::Auto).then(|| union.into_card(mode)))
}
