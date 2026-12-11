//! Auto mode in the daemon (A3 M4 to M9, D1 to D3, S8, U5): the notice acknowledgements, the degraded causes, and the judge every run uses.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use svapna_agent::auto::{AutoJudge, AutoSeams};
use svapna_policy::ShellKind;
use svapna_protocol::{
    AUTO_NOTICE_VERSION, AUTO_RELEASED, AutoAvailability, AutoDegraded,
    AutoNoticeAcknowledgeParams, AutoNoticeAcknowledgeResult, AutoNoticeStatusParams,
    ChatAutoDegradedParams, ChatMode, InvalidParamsReason, PermissionScriptTextParams,
    PermissionScriptTextResult, ScriptView, WorkspaceState, method,
};
use svapna_store::{ChatId, ProjectId, Store};

use crate::chats::{ChatError, notification_line};
use crate::conn::Shared;

/// Test-only inputs for Auto (SEAM-ELEV, SEAM-NOTICE, SEAM-AVAIL, the fake judge and A3's flow seams); all empty in the product.
#[derive(Clone, Default)]
pub struct AutoSetup {
    /// SEAM-ELEV: the daemon's elevation as given; `None` reads the token once at start (D2).
    pub elevated: Option<bool>,
    /// SEAM-ELEV's counter: how many times the real token reader ran.
    pub elevation_reads: Option<Arc<AtomicU64>>,
    /// SEAM-NOTICE: the notice version in place of `AUTO_NOTICE_VERSION`.
    pub notice_version: Option<u32>,
    /// SEAM-AVAIL: the availability in place of this build's.
    pub availability: Option<AutoAvailability>,
    /// The judge in place of A2's, built from config.
    pub judge: Option<Arc<dyn AutoJudge>>,
    /// The flow's test-only seams.
    pub seams: AutoSeams,
}

impl std::fmt::Debug for AutoSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoSetup")
            .field("elevated", &self.elevated)
            .field("notice_version", &self.notice_version)
            .field("availability", &self.availability)
            .finish_non_exhaustive()
    }
}

/// The daemon's Auto state.
pub struct AutoHub {
    elevated: bool,
    notice_version: u32,
    availability: AutoAvailability,
    /// Each project's acknowledged version as read at start or written since (M4).
    acknowledged: Mutex<HashMap<ProjectId, u32>>,
    /// The causes last sent or shown per chat, so `chat.autoDegraded` goes out only on a change (D3).
    shown: Mutex<HashMap<ChatId, Vec<AutoDegraded>>>,
    /// The judge every run uses.
    pub judge: Arc<dyn AutoJudge>,
    /// The flow's test-only seams.
    pub seams: AutoSeams,
}

impl std::fmt::Debug for AutoHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoHub")
            .field("elevated", &self.elevated)
            .field("notice_version", &self.notice_version)
            .finish_non_exhaustive()
    }
}

/// D2: elevated when the token says so or the Administrators SID is enabled; a token that can't be read counts as elevated.
fn read_elevation(reads: Option<&AtomicU64>) -> bool {
    if let Some(reads) = reads {
        reads.fetch_add(1, Ordering::Relaxed);
    }
    svapna_winsys::security::process_elevated().unwrap_or_else(|e| {
        tracing::warn!(error = %e, "the daemon's token could not be read; Auto acts like Ask");
        true
    })
}

impl AutoHub {
    /// The state at daemon start: elevation read once (D2) and every acknowledgement read once (M4). Blocking.
    #[must_use]
    pub fn new(setup: AutoSetup, store: &Store, judge: Arc<dyn AutoJudge>) -> Self {
        let elevated = setup
            .elevated
            .unwrap_or_else(|| read_elevation(setup.elevation_reads.as_deref()));
        Self {
            elevated,
            notice_version: setup.notice_version.unwrap_or(AUTO_NOTICE_VERSION),
            availability: setup.availability.unwrap_or_else(|| {
                svapna_agent::auto::availability(cfg!(debug_assertions), AUTO_RELEASED)
            }),
            acknowledged: Mutex::new(store.read_auto_notices().into_iter().collect()),
            shown: Mutex::new(HashMap::new()),
            judge,
            seams: setup.seams,
        }
    }

    /// Whether this build offers Auto (M6).
    #[must_use]
    pub const fn availability(&self) -> AutoAvailability {
        self.availability
    }

    /// The version the project acknowledged; a stored version newer than the current one is none (M4, M8).
    #[must_use]
    pub fn acknowledged(&self, project: &ProjectId) -> Option<u32> {
        self.acknowledged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(project)
            .copied()
            .filter(|v| *v <= self.notice_version)
    }

    /// Whether the project acknowledged the current version (M7, D1).
    #[must_use]
    pub fn is_current(&self, project: &ProjectId) -> bool {
        self.acknowledged(project) == Some(self.notice_version)
    }

    /// D1's causes in order, whatever the mode; `noticeChanged` only for a chat in Auto.
    #[must_use]
    pub fn causes(
        &self,
        mode: ChatMode,
        powershell: bool,
        workspace: Option<WorkspaceState>,
        project: &ProjectId,
    ) -> Vec<AutoDegraded> {
        let mut out = Vec::new();
        if self.elevated {
            out.push(AutoDegraded::Elevated);
        }
        if powershell {
            out.push(AutoDegraded::PowershellOnly);
        }
        if matches!(
            workspace,
            Some(WorkspaceState::ReadOnly | WorkspaceState::Failed | WorkspaceState::Damaged)
        ) {
            out.push(AutoDegraded::NoClone);
        }
        if mode == ChatMode::Auto && !self.is_current(project) {
            out.push(AutoDegraded::NoticeChanged);
        }
        out
    }
}

/// Whether the shell found is PowerShell (P2.3 B2); a shell not found yet isn't.
fn powershell_only(shared: &Shared) -> bool {
    shared
        .shell
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_some_and(|s| s.kind == ShellKind::Powershell)
}

/// The chat's causes now (D1, D3). Blocking.
#[must_use]
pub fn causes_of(shared: &Shared, chat: &ChatId, project: &ProjectId) -> Vec<AutoDegraded> {
    let workspace = crate::workspaces::state_of(&shared.workspaces, &shared.store, chat);
    shared.auto.causes(
        shared.chats.mode(chat),
        powershell_only(shared),
        workspace,
        project,
    )
}

/// The chat's causes, remembered as shown so a later change is sent (D3). Blocking.
#[must_use]
pub fn shown_causes(shared: &Shared, chat: &ChatId, project: &ProjectId) -> Vec<AutoDegraded> {
    let causes = causes_of(shared, chat, project);
    shared
        .auto
        .shown
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(chat.clone(), causes.clone());
    causes
}

fn degraded_key(chat: &ChatId) -> String {
    format!("{}:{}", method::CHAT_AUTO_DEGRADED, chat.as_str())
}

/// Sends `chat.autoDegraded` to every connection when the chat's causes changed (D3). Blocking.
pub fn refresh(shared: &Shared, chat: &ChatId) {
    let Ok(meta) = shared.store.chat_meta(chat) else {
        return;
    };
    let causes = causes_of(shared, chat, &meta.project_id);
    let changed = {
        let mut shown = shared
            .auto
            .shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match shown.insert(chat.clone(), causes.clone()) {
            Some(old) => old != causes,
            None => !causes.is_empty(),
        }
    };
    if !changed {
        return;
    }
    let params = ChatAutoDegradedParams {
        chat_id: chat.as_str().to_owned(),
        causes,
    };
    let line = notification_line(
        method::CHAT_AUTO_DEGRADED,
        serde_json::to_value(params).ok(),
    );
    shared
        .chats
        .broadcast(&degraded_key(chat), method::CHAT_AUTO_DEGRADED, &line);
}

/// [`refresh`] for every chat a client was shown, as when the shell is found and `powershellOnly` may change (D3). Blocking.
pub fn refresh_shown(shared: &Shared) {
    let chats: Vec<ChatId> = shared
        .auto
        .shown
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .keys()
        .cloned()
        .collect();
    for chat in &chats {
        refresh(shared, chat);
    }
}

/// [`refresh`] on the blocking pool when a runtime is there, else here.
pub fn refresh_soon(shared: &Arc<Shared>, chat: &ChatId) {
    let shared = Arc::clone(shared);
    let chat = chat.clone();
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            handle.spawn_blocking(move || refresh(&shared, &chat));
        }
        Err(_) => refresh(&shared, &chat),
    }
}

/// M7: Auto only where this build offers it and the chat's project acknowledged the current notice. Blocking.
/// # Errors
/// `autoUnavailable` or `noticeNotAcknowledged`, or the chat's meta can't be read.
pub fn check_auto(shared: &Shared, chat: &ChatId) -> Result<(), ChatError> {
    if shared.auto.availability() == AutoAvailability::Off {
        return Err(ChatError::Reason(InvalidParamsReason::AutoUnavailable));
    }
    let meta = shared.store.chat_meta(chat)?;
    if !shared.auto.is_current(&meta.project_id) {
        return Err(ChatError::Reason(
            InvalidParamsReason::NoticeNotAcknowledged,
        ));
    }
    Ok(())
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ChatError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| ChatError::Internal)
}

fn params_as<T: serde::de::DeserializeOwned>(params: Option<&Value>) -> Result<T, ChatError> {
    params
        .filter(|p| p.is_object())
        .cloned()
        .and_then(|p| serde_json::from_value(p).ok())
        .ok_or(ChatError::InvalidParams)
}

/// `autoNotice.acknowledge` (M5): writes the project's acknowledgement, tells every connection, and clears `noticeChanged` without a mode change (Z6).
/// # Errors
/// `unknownProject` or `staleNotice`, with no file touched; a store failure.
pub async fn acknowledge(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: AutoNoticeAcknowledgeParams = params_as(params)?;
    let unknown = || ChatError::Reason(InvalidParamsReason::UnknownProject);
    let project = ProjectId::parse(&p.project_id).map_err(|_| unknown())?;
    if p.version != shared.auto.notice_version {
        return Err(ChatError::Reason(InvalidParamsReason::StaleNotice));
    }
    let task_shared = Arc::clone(shared);
    let version = p.version;
    let chats = blocking(move || -> Result<Vec<ChatId>, ChatError> {
        let store = &task_shared.store;
        if store.load_project(&project).is_err() {
            return Err(ChatError::Reason(InvalidParamsReason::UnknownProject));
        }
        store.write_auto_notice(&project, version)?;
        task_shared
            .auto
            .acknowledged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(project.clone(), version);
        let chats = store
            .list_chats()?
            .into_iter()
            .filter(|c| store.chat_meta(c).is_ok_and(|m| m.project_id == project))
            .collect();
        Ok(chats)
    })
    .await??;
    let status = AutoNoticeStatusParams {
        project_id: p.project_id.clone(),
        acknowledged_version: version,
    };
    let line = notification_line(
        method::AUTO_NOTICE_STATUS,
        serde_json::to_value(status).ok(),
    );
    shared.chats.broadcast(
        &format!("{}:{}", method::AUTO_NOTICE_STATUS, p.project_id),
        method::AUTO_NOTICE_STATUS,
        &line,
    );
    let task_shared = Arc::clone(shared);
    blocking(move || {
        for chat in &chats {
            refresh(&task_shared, chat);
        }
    })
    .await?;
    serde_json::to_value(AutoNoticeAcknowledgeResult {}).map_err(|_| ChatError::Internal)
}

/// `permission.scriptText` (S8): the whole kept copy of a script a prompt showed, answered or not.
/// # Errors
/// `unknownScript` for an unknown ask, a path it didn't show, or no kept copy; `unknownChat`.
pub async fn script_text(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: PermissionScriptTextParams = params_as(params)?;
    let chat = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    let store = Arc::clone(&shared.store);
    let content = blocking(move || -> Result<Option<String>, ChatError> {
        let mut view = None;
        store.scan_messages(&chat, |record| {
            let asked = record.get("type").and_then(Value::as_str) == Some("permissionAsked")
                && record.get("askId").and_then(Value::as_str) == Some(p.ask_id.as_str());
            if !asked {
                return ControlFlow::Continue(());
            }
            view = record
                .get("scripts")
                .cloned()
                .and_then(|s| serde_json::from_value::<Vec<ScriptView>>(s).ok())
                .into_iter()
                .flatten()
                .find(|v| v.path == p.path);
            ControlFlow::Break(())
        })?;
        let Some(view) = view.filter(|v| v.binary != Some(true)) else {
            return Ok(None);
        };
        let Some(blob) = view.hash else {
            return Ok(None);
        };
        Ok(store
            .read_script_copy(&chat, &blob)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    })
    .await??;
    let content = content.ok_or(ChatError::Reason(InvalidParamsReason::UnknownScript))?;
    serde_json::to_value(PermissionScriptTextResult { content }).map_err(|_| ChatError::Internal)
}
