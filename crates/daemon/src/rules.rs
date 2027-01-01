//! `rules.list`, `rules.add` and `rules.remove` from the rules list (O9 RW).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_agent::RulesError;
use svapna_policy::{Decision, EnvVars, RuleDraft, RulePattern, ToolClass, plain_name, rule_words};
use svapna_protocol::{
    InvalidParamsReason, NewRule, RuleClass, RuleVerdict, RulesAddResult, RulesListParams,
    RulesRemoveResult,
};
use svapna_store::ProjectId;

use crate::chats::{ChatError, blocking, params_as};
use crate::conn::{Shared, shell_of};

/// A rules change refused, as the method answers it.
pub fn refused(e: RulesError) -> ChatError {
    ChatError::Reason(match e {
        RulesError::Unreadable => InvalidParamsReason::RulesUnreadable,
        RulesError::Held => InvalidParamsReason::RulesHeld,
        RulesError::Invalid => InvalidParamsReason::InvalidRule,
        RulesError::UnknownRule => InvalidParamsReason::UnknownRule,
        RulesError::HashMismatch => InvalidParamsReason::HashMismatch,
        RulesError::Store(e) => return ChatError::Store(e),
    })
}

/// Runs `f` on the blocking pool for a project that has a project file; any other id is `unknownProject`.
async fn with_project<T: Serialize + Send + 'static>(
    shared: &Arc<Shared>,
    project_id: &str,
    f: impl FnOnce(&Shared, &ProjectId) -> Result<T, RulesError> + Send + 'static,
) -> Result<Value, ChatError> {
    let unknown = || ChatError::Reason(InvalidParamsReason::UnknownProject);
    let project = ProjectId::parse(project_id).map_err(|_| unknown())?;
    let shared = Arc::clone(shared);
    let result = blocking(move || {
        shared.store.load_project(&project).map_err(|_| unknown())?;
        f(&shared, &project).map_err(refused)
    })
    .await??;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// `rules.list` (RW1).
pub async fn list(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: RulesListParams = params_as(params)?;
    with_project(shared, &p.project_id, |shared, project| {
        let mut result = shared.rules.list(project);
        let mut read = BTreeMap::new();
        for view in result
            .rules
            .iter_mut()
            .filter_map(|rule| rule.outside.as_mut())
        {
            let Some(name) = &view.tool else { continue };
            let known = read.entry(view.server_id.clone()).or_insert_with(|| {
                let list = shared
                    .tool_connections
                    .saved_tools(project, &view.server_id)?;
                let names = list.tools.iter().map(|tool| plain_name(&tool.name));
                Some(names.collect::<BTreeSet<String>>())
            });
            // A server whose tools were never read says nothing of a name.
            view.is_unknown = known.as_ref().is_some_and(|known| !known.contains(name));
        }
        Ok(result)
    })
    .await
}

/// `RulesAddParams` with the rule as sent, so a wrong one is `invalidRule` (RW2).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddParams {
    project_id: String,
    base_hash: Option<String>,
    rule: Map<String, Value>,
}

/// A sent rule's pattern (RW2); `None` for a wrong mix of fields or a command that isn't one simple command.
fn draft_of(rule: NewRule, env: &EnvVars) -> Option<RuleDraft> {
    let (class, pattern) = match (rule.class, rule.command, rule.glob) {
        (RuleClass::Read, None, Some(glob)) => (ToolClass::Read, RulePattern::Path { glob }),
        (RuleClass::Write, None, Some(glob)) => (ToolClass::Write, RulePattern::Path { glob }),
        (RuleClass::Shell, Some(command), None) => {
            let mut words = rule_words(&command, env)?.into_iter();
            let pattern = RulePattern::Shell {
                command: words.next()?,
                args: words.collect(),
                exact: false,
            };
            (ToolClass::Shell, pattern)
        }
        _ => return None,
    };
    Some(RuleDraft { class, pattern })
}

/// `rules.add` (RW2): a deny or ask rule only, logged without its pattern (RW5).
pub async fn add(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: AddParams = params_as(params)?;
    with_project(shared, &p.project_id, move |shared, project| {
        let rule: NewRule =
            serde_json::from_value(Value::Object(p.rule)).map_err(|_| RulesError::Invalid)?;
        let verdict = match rule.verdict {
            RuleVerdict::Allow => return Err(RulesError::Invalid),
            RuleVerdict::Ask => Decision::Ask,
            RuleVerdict::Deny => Decision::Deny,
        };
        let draft = draft_of(rule, &shell_of(shared).env).ok_or(RulesError::Invalid)?;
        let (rule_id, hash) = shared
            .rules
            .add(project, p.base_hash.as_deref(), verdict, draft)?;
        tracing::info!(project = %project, rule = %rule_id, verdict = %verdict, change = "add", "the rules list changed a rule");
        Ok(RulesAddResult { rule_id, hash })
    })
    .await
}

/// `rules.remove` without `chatId` and `askId` (RW3): any user rule, logged without its pattern (RW5).
pub async fn remove(
    shared: &Shared,
    project: ProjectId,
    rule_id: String,
) -> Result<Value, ChatError> {
    let rules = Arc::clone(&shared.rules);
    let hash = blocking(move || {
        let (verdict, hash) = rules.remove(&project, &rule_id)?;
        tracing::info!(project = %project, rule = %rule_id, verdict = %verdict, change = "remove", "the rules list changed a rule");
        Ok(hash)
    })
    .await?
    .map_err(refused)?;
    serde_json::to_value(RulesRemoveResult { hash: Some(hash) }).map_err(|_| ChatError::Internal)
}
