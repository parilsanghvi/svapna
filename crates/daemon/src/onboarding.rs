//! Onboarding chats in the daemon (O7 G): `onboarding.start`'s checks and creation, and one active onboarding chat per project.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use svapna_agent::CancelToken;
use svapna_protocol::{InvalidParamsReason, ProjectConfigState};
use svapna_store::{ChatId, ChatMeta, ProjectId, Unwritten};

use crate::auto::NewChatKind;
use crate::chats::{self, ChatError};
use crate::conn::Shared;
use crate::workspaces;

/// The active onboarding chat of each project (G5).
#[derive(Debug, Default)]
pub struct OnboardingHub {
    /// Held while an onboarding chat is made; taken before `active`.
    making: Mutex<()>,
    active: Mutex<HashMap<ProjectId, ChatId>>,
}

impl OnboardingHub {
    fn lock(&self) -> MutexGuard<'_, HashMap<ProjectId, ChatId>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` while no onboarding chat can be made (UI-2 UC5).
    pub fn held<R>(&self, f: impl FnOnce() -> R) -> R {
        let _making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        f()
    }

    /// Frees the slot this chat holds, if any (G4, G5).
    pub fn free(&self, chat: &ChatId) {
        self.lock().retain(|_, held| held != chat);
    }
}

/// `onboarding.start` once its folder resolved (G2, G3): the checks in order, then, under the hub's locks, the project file, the chat and its slot; the token ends its run's wait for the clone. Blocking.
pub fn create(
    shared: &Shared,
    project: &Unwritten,
    folder: &str,
) -> Result<(ChatMeta, Arc<CancelToken>), ChatError> {
    let refuse = |reason| Err(ChatError::Reason(reason));
    if svapna_agent::workspace::clone_check(&workspaces::env(shared), Path::new(folder)).is_err() {
        return refuse(InvalidParamsReason::ReadOnly);
    }
    if let Some(id) = project.project_id() {
        match shared.project_configs.view(id).state {
            ProjectConfigState::ChangedOutside => return refuse(InvalidParamsReason::ConfigHeld),
            ProjectConfigState::Unreadable => {
                return refuse(InvalidParamsReason::ConfigUnreadable);
            }
            ProjectConfigState::Ok => {}
        }
    }
    let hub = &shared.onboarding;
    let _making = hub.making.lock().unwrap_or_else(PoisonError::into_inner);
    let mut active = hub.lock();
    if project
        .project_id()
        .is_some_and(|id| active.contains_key(id))
    {
        return refuse(InvalidParamsReason::OnboardingRunning);
    }
    let project_id = shared.resolver.settle(project)?;
    if active.contains_key(&project_id) {
        return refuse(InvalidParamsReason::OnboardingRunning);
    }
    let meta = chats::create(shared, &project_id, folder, NewChatKind::Onboarding, None)?;
    let wait = shared.chats.set_launch(&meta.chat_id);
    active.insert(project_id, meta.chat_id.clone());
    Ok((meta, wait))
}
