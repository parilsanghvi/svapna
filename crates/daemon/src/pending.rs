//! The waiting list and the preferences box in the daemon: `pending.*`, `project.setPreferences`, `project.preferences`, and what a start does for them (V2.5 D9).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;
use svapna_dream::{
    Added, DreamError, DreamState, Hidden, ListError, PendingList, Reason, Records, Refusal, Said,
};
use svapna_memory::{NodeId, RedactionValues};
use svapna_protocol::{
    ChatKind, InvalidParamsData, InvalidParamsReason, PendingAddResult, PendingAdded,
    PendingChangedParams, PendingDropParams, PendingDropResult, PendingHiddenWhy, PendingItem,
    PendingListParams, PendingListResult, PendingState, PreferencesSkipped,
    ProjectPreferencesParams, ProjectPreferencesResult, ProjectSetPreferencesResult,
    UserMessageSpan, method,
};
use svapna_provider::GeminiProvider;
use svapna_store::{ProjectId, Store, rfc3339_utc_seconds, user_message_from_wire};
use tokio::sync::watch;

use crate::chats::{
    self, ChatError, ChatHub, blocking, chat_id_param, notification_line, params_as,
};
use crate::conn::Shared;
use crate::memory::MemoryHub;
use crate::workspaces::provider_keys;

/// The open list; memory stays open for as long as anyone holds one.
struct Open {
    list: PendingList,
    dreams: Arc<DreamState>,
    _memory: Box<dyn Send + Sync>,
}

/// The daemon's one handle on dream state and the waiting list (D9 I).
pub struct PendingHub {
    open: Mutex<Option<Arc<Open>>>,
    /// Whether the list was compared with its sources, so that a task may open (D9 C1).
    compared: watch::Sender<bool>,
    /// Whether what the comparison found is written, or has to wait.
    ready: watch::Sender<bool>,
}

impl PendingHub {
    /// Opens dream state beside memory; it reads nothing yet.
    pub fn open(
        store: &Store,
        memory: &MemoryHub,
        chats: &Arc<ChatHub>,
        provider: &GeminiProvider,
    ) -> Self {
        let open = memory.dreams(store).map(|(dreams, held)| {
            let dreams = Arc::new(dreams);
            let keys = provider_keys(provider);
            let secrets = move || {
                let held = keys()?;
                Some(RedactionValues::new(svapna_agent::shell::redaction_values(
                    &held,
                )))
            };
            let hub = Arc::clone(chats);
            let changed = move |project: &ProjectId| broadcast_changed(&hub, project);
            Arc::new(Open {
                list: PendingList::new(Arc::clone(&dreams), secrets, changed),
                dreams,
                _memory: held,
            })
        });
        Self {
            open: Mutex::new(open),
            compared: watch::Sender::new(false),
            ready: watch::Sender::new(false),
        }
    }

    fn slot(&self) -> MutexGuard<'_, Option<Arc<Open>>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Completes once the list was compared with its sources (D9 C1).
    pub async fn compared(&self) {
        let _ = self.compared.subscribe().wait_for(|done| *done).await;
    }

    /// Dream state, which the list and the dreams share; `None` once the daemon is stopping.
    pub fn dreams(&self) -> Option<Arc<DreamState>> {
        self.slot().as_ref().map(|open| Arc::clone(&open.dreams))
    }

    /// Starts dream state fresh, for the reason the user read, and lets the boxes make their items anew (V2.5 D1 SF, D9 C1). Blocking.
    /// # Errors
    /// As [`PendingList::start_fresh`], or `Busy` once the daemon is stopping.
    pub fn start_fresh(&self, seen: &Reason) -> Result<(), DreamError> {
        let open = self.slot().clone().ok_or(DreamError::Busy)?;
        open.list.start_fresh(seen)
    }

    /// Tells every window that these projects' lists have changed.
    pub fn tell(&self, projects: &[ProjectId]) {
        if let Some(open) = self.slot().clone() {
            for project in projects {
                open.list.tell(project);
            }
        }
    }

    /// The memories that go with a deleted chat and that no task may be shown any more (V2.5 D10a CD2).
    pub fn hidden_memories(&self) -> BTreeSet<NodeId> {
        self.dreams()
            .map_or_default(|dreams| dreams.hidden_memories())
    }

    /// Completes once [`PendingHub::check`] is over.
    pub async fn ready(&self) {
        let _ = self.ready.subscribe().wait_for(|done| *done).await;
    }

    /// Takes no more work, so that memory can close.
    pub fn close(&self) {
        self.slot().take();
    }

    /// Compares the list with `records`, settles what a cut left of dream state, and writes what the comparison found (D9 C1, C2). Blocking.
    pub fn check(&self, store: &Store, records: Records) {
        let _opened = OpensAll(self);
        let Some(open) = self.slot().clone() else {
            return;
        };
        // Before any task may open, so that it isn't shown what goes with a deleted chat.
        if let Err(error) = open.dreams.know_deleted(store) {
            tracing::warn!(%error, "the deleted chats can't be read, so no dream starts");
        }
        if let Err(error) = open.list.compare(records) {
            tracing::warn!(%error, "the waiting list couldn't be compared with its sources");
        }
        self.compared.send_replace(true);
        let recovered = open.dreams.recover();
        if let Err(error) = recovered.and_then(|_| open.list.finish()) {
            tracing::warn!(%error, "the waiting list isn't settled yet");
        }
    }
}

/// Lets everyone go on when dropped, a panic included.
struct OpensAll<'a>(&'a PendingHub);

impl Drop for OpensAll<'_> {
    fn drop(&mut self) {
        self.0.compared.send_replace(true);
        self.0.ready.send_replace(true);
    }
}

/// `pending.changed` to every connection, latest-only per project.
fn broadcast_changed(hub: &ChatHub, project: &ProjectId) {
    let params = PendingChangedParams {
        project_id: project.to_string(),
    };
    let line = notification_line(method::PENDING_CHANGED, serde_json::to_value(&params).ok());
    let key = format!("{}:{project}", method::PENDING_CHANGED);
    hub.broadcast(&key, method::PENDING_CHANGED, &line);
}

fn reason_of(why: &Refusal) -> InvalidParamsReason {
    match why {
        Refusal::Pasted => InvalidParamsReason::Pasted,
        Refusal::Empty => InvalidParamsReason::Empty,
        Refusal::TooLong => InvalidParamsReason::TooLong,
        Refusal::BadText { .. } => InvalidParamsReason::BadText,
        Refusal::Secret { .. } => InvalidParamsReason::Secret,
        Refusal::SecretsUnavailable => InvalidParamsReason::SecretsUnavailable,
        Refusal::ListFull => InvalidParamsReason::ListFull,
    }
}

/// A refused call, as the method answers it (D9 M5).
fn refused(error: ListError) -> ChatError {
    match error {
        ListError::Refused { why, line } => {
            let mut data = InvalidParamsData::of(reason_of(&why));
            data.line = line.map(number);
            match why {
                Refusal::BadText { code_point } => data.code_point = Some(code_point),
                Refusal::Secret { name } => data.name = Some(name),
                _ => {}
            }
            ChatError::Data(Box::new(data))
        }
        ListError::Dream(error) => dream_refused(&error),
        ListError::Store(error) => error.into(),
    }
}

fn dream_refused(error: &DreamError) -> ChatError {
    tracing::warn!(%error, "the waiting list can't be used now");
    ChatError::Reason(match error {
        DreamError::Unavailable { .. } => InvalidParamsReason::DreamStateUnavailable,
        _ => InvalidParamsReason::DreamStateBusy,
    })
}

fn number(line: usize) -> u32 {
    u32::try_from(line).unwrap_or(u32::MAX)
}

/// `dreamsOff` of an answer: there only while dreams aren't switched on (D9 M6).
fn dreams_off(shared: &Shared) -> Option<bool> {
    (!shared.dreams.agreed()).then_some(true)
}

/// The method `name` names, if it is one of these.
pub fn method_of(name: &str) -> Option<&'static str> {
    [
        method::PENDING_ADD,
        method::PENDING_LIST,
        method::PENDING_DROP,
        method::PROJECT_SET_PREFERENCES,
        method::PROJECT_PREFERENCES,
    ]
    .into_iter()
    .find(|known| *known == name)
}

/// Runs one of these methods, once the start is done with the list.
pub async fn run(
    shared: Arc<Shared>,
    name: &'static str,
    params: Option<Value>,
) -> Result<Value, ChatError> {
    shared.pending.ready().await;
    let closed = ChatError::Reason(InvalidParamsReason::ShuttingDown);
    let open = shared.pending.slot().clone().ok_or(closed)?;
    blocking(move || {
        let (shared, list, params) = (&*shared, &open.list, params.as_ref());
        match name {
            method::PENDING_ADD => answer(add(shared, list, params)?),
            method::PENDING_LIST => answer(items(shared, list, params)?),
            method::PENDING_DROP => answer(drop_item(list, params)?),
            method::PROJECT_SET_PREFERENCES => answer(save(shared, list, params)?),
            _ => answer(preferences(shared, list, params)?),
        }
    })
    .await?
}

fn answer(result: impl Serialize) -> Result<Value, ChatError> {
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// The spans in `params`, which `chat.send` would take too.
fn spans_in(params: Option<&Value>) -> Result<Vec<UserMessageSpan>, ChatError> {
    let spans = params.and_then(|params| params.get("spans"));
    user_message_from_wire(spans.unwrap_or(&Value::Null))
        .map_err(|_| ChatError::Reason(InvalidParamsReason::InvalidMessage))
}

fn known_project(shared: &Shared, id: &str) -> Result<ProjectId, ChatError> {
    let unknown = || ChatError::Reason(InvalidParamsReason::UnknownProject);
    let project = ProjectId::parse(id).map_err(|_| unknown())?;
    shared.store.load_project(&project).map_err(|_| unknown())?;
    Ok(project)
}

/// `pending.add` (D9 M1).
fn add(
    shared: &Shared,
    list: &PendingList,
    params: Option<&Value>,
) -> Result<PendingAddResult, ChatError> {
    let chat = chat_id_param(params)?;
    shared.chats.check_created(&chat)?;
    let meta = shared.store.chat_meta(&chat)?;
    if meta.kind == ChatKind::Onboarding {
        return Err(ChatError::Reason(InvalidParamsReason::OnboardingChat));
    }
    let spans = spans_in(params)?;
    let store = |item: &NodeId| {
        let (stored, task) =
            chats::store_remembered(&shared.store, &shared.chats, &chat, item, &spans)?;
        let now = || rfc3339_utc_seconds(shared.store.clock().now());
        Ok(Said {
            seq: stored.seq,
            at: stored.stored_at.unwrap_or_else(now),
            task,
        })
    };
    let Added { id, text, added } = list
        .add(&chat, &meta.project_id, &spans, store)
        .map_err(refused)?;
    Ok(PendingAddResult {
        item: PendingAdded {
            id: id.to_string(),
            text,
        },
        added,
        dreams_off: dreams_off(shared),
    })
}

/// `pending.list` (D9 M3).
fn items(
    shared: &Shared,
    list: &PendingList,
    params: Option<&Value>,
) -> Result<PendingListResult, ChatError> {
    let params: PendingListParams = params_as(params)?;
    let project = known_project(shared, &params.project_id)?;
    let listed = list.list(&project).map_err(|e| dream_refused(&e))?;
    let items = listed.into_iter().map(|item| PendingItem {
        id: item.id.to_string(),
        text: item.text,
        at: item.at,
        state: PendingState::Waiting,
        shown: item.hidden.is_none(),
        hidden_why: item.hidden.map(|why| match why {
            Hidden::NoRoom => PendingHiddenWhy::NoRoom,
            Hidden::NotLookedAt => PendingHiddenWhy::NotLookedAt,
            Hidden::NeedsYou => PendingHiddenWhy::NeedsYou,
        }),
    });
    Ok(PendingListResult {
        items: items.collect(),
    })
}

/// `pending.drop` (D9 M4); a text that is no id names an item that isn't there.
fn drop_item(list: &PendingList, params: Option<&Value>) -> Result<PendingDropResult, ChatError> {
    let params: PendingDropParams = params_as(params)?;
    if let Some(id) = NodeId::parse(&params.item_id) {
        list.drop(&id).map_err(refused)?;
    }
    Ok(PendingDropResult {})
}

/// `project.setPreferences` (D9 M2).
fn save(
    shared: &Shared,
    list: &PendingList,
    params: Option<&Value>,
) -> Result<ProjectSetPreferencesResult, ChatError> {
    let project: ProjectPreferencesParams = params_as(params)?;
    let project = known_project(shared, &project.project_id)?;
    let sent = params.and_then(|params| params.get("spans"));
    let spans = match sent.and_then(Value::as_array) {
        Some(none) if none.is_empty() => Vec::new(),
        _ => spans_in(params)?,
    };
    let saved = list.save(&project, spans).map_err(refused)?;
    let skipped = saved.skipped.into_iter().map(|line| PreferencesSkipped {
        line: number(line),
        why: InvalidParamsReason::Pasted,
    });
    let names = |ids: Vec<NodeId>| ids.iter().map(NodeId::to_string).collect();
    Ok(ProjectSetPreferencesResult {
        added: names(saved.added),
        dropped: names(saved.dropped),
        skipped: skipped.collect(),
        dreams_off: dreams_off(shared),
    })
}

/// `project.preferences` (D9 M2).
fn preferences(
    shared: &Shared,
    list: &PendingList,
    params: Option<&Value>,
) -> Result<ProjectPreferencesResult, ChatError> {
    let params: ProjectPreferencesParams = params_as(params)?;
    let project = known_project(shared, &params.project_id)?;
    let spans = list.preferences(&project).map_err(|e| dream_refused(&e))?;
    Ok(ProjectPreferencesResult { spans })
}
