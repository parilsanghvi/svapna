//! Rules for tools of outside servers (V2.6 MCP4): what "Allow and remember" saves, and whether it covers a call.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use svapna_mcp::Tool;
use svapna_policy::{Decision, Rule, RuleDraft, RulePattern, ToolClass};
use svapna_protocol::{OutsideRests, OutsideRuleView, OutsideServerState, RulesState};
use svapna_store::{ProjectId, layout, read_whole_file, remove_whole_file, write_file_whole};

use super::{Content, Project, RulesBook, RulesError, lock, with_rule, without_rule};

/// What a rule was made for, kept beside the rules file (M5); an allow rule counts only with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Approved {
    server: String,
    entry: String,
    /// As the card showed it.
    tool: Tool,
}

/// One tool of a server as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct OutsideTool {
    /// The server's id.
    pub server: String,
    /// The fingerprint of its entry.
    pub entry: String,
    /// The tool.
    pub tool: Tool,
}

/// Why a rule for a tool doesn't cover it now (A2).
#[derive(Debug, Clone, PartialEq)]
pub struct Rests {
    /// The server's entry is another.
    pub server: bool,
    /// The tool is another.
    pub tool: bool,
    /// svapna has no record that the user approved this on a card.
    pub record: bool,
    /// The tool as it was approved, when there is a record.
    pub before: Option<Tool>,
}

/// Whether the user remembered a tool.
#[derive(Debug, Clone, PartialEq)]
pub enum Remembered {
    /// No rule names it.
    No,
    /// The rule with this id covers it as it is now.
    Covered(String),
    /// A rule names it, but something changed since.
    Rests(Rests),
}

/// What the project's rules say of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct OutsideRules {
    /// The project's rules state.
    pub state: RulesState,
    /// The rule that blocks the tool.
    pub blocked_by: Option<String>,
    /// Whether a rule always asks.
    pub always_asks: bool,
    /// Whether the user remembered the tool.
    pub remembered: Remembered,
}

/// The rules that block outside tools.
#[derive(Debug, Clone)]
pub struct OutsideBlocks(Vec<Rule>);

impl OutsideBlocks {
    /// The id of the first that covers a tool, or with `None` the whole server.
    #[must_use]
    pub fn on(&self, server: &str, tool: Option<&str>) -> Option<&str> {
        let mut rules = self.0.iter();
        let own = rules.find(|rule| names(rule, server, tool));
        own.map(|rule| rule.id.as_str())
    }
}

/// Whether a rule names this tool of this server, or the whole server.
fn names(rule: &Rule, id: &str, name: Option<&str>) -> bool {
    match &rule.pattern {
        RulePattern::Outside { server, tool, .. } => {
            server == id && (tool.is_none() || tool.as_deref() == name)
        }
        _ => false,
    }
}

impl RulesBook {
    /// The project's blocks as they are now; no other answer stands above one (M3). Blocking.
    #[must_use]
    pub fn outside_blocks(&self, project: &ProjectId) -> OutsideBlocks {
        let view = self.current(project);
        let rules = view.rules.rules().iter();
        let is_block =
            |rule: &&Rule| rule.verdict == Decision::Deny && rule.class == ToolClass::Outside;
        OutsideBlocks(rules.filter(is_block).cloned().collect())
    }

    /// What the rules say of a tool (V1 to V3). Blocking.
    #[must_use]
    pub fn outside(&self, project: &ProjectId, now: &OutsideTool) -> OutsideRules {
        let view = self.current(project);
        let name = Some(now.tool.name.as_str());
        let own = || {
            let rules = view.rules.rules().iter();
            rules.filter(|rule| names(rule, &now.server, name))
        };
        let mut remembered = Remembered::No;
        for rule in own().filter(|rule| rule.verdict == Decision::Allow) {
            let RulePattern::Outside { entry, version, .. } = &rule.pattern else {
                continue;
            };
            let before = self.approved(project, rule);
            let rests = Rests {
                server: entry.as_ref() != Some(&now.entry),
                tool: version.as_ref() != Some(&now.tool.version),
                record: before.is_none(),
                before: before.map(|approved| approved.tool),
            };
            if !(rests.server || rests.tool || rests.record) {
                remembered = Remembered::Covered(rule.id.clone());
                break;
            }
            remembered = Remembered::Rests(rests);
        }
        OutsideRules {
            state: view.state,
            blocked_by: own()
                .find(|rule| rule.verdict == Decision::Deny)
                .map(|rule| rule.id.clone()),
            always_asks: own().any(|rule| rule.verdict == Decision::Ask),
            remembered,
        }
    }

    /// The record of a rule's approval, when it says the same as the rule.
    fn approved(&self, project: &ProjectId, rule: &Rule) -> Option<Approved> {
        let RulePattern::Outside {
            server,
            tool,
            entry,
            version,
        } = &rule.pattern
        else {
            return None;
        };
        let bytes = read_whole_file(&self.approved_path(project, &rule.id))
            .ok()
            .flatten()?;
        let approved: Approved = serde_json::from_slice(&bytes).ok()?;
        let is_same = approved.server == *server
            && Some(&approved.entry) == entry.as_ref()
            && Some(&approved.tool.name) == tool.as_ref()
            && Some(&approved.tool.version) == version.as_ref();
        is_same.then_some(approved)
    }

    /// Only for the id of a valid outside allow rule, which is a plain UUID (M2).
    fn approved_path(&self, project: &ProjectId, rule_id: &str) -> PathBuf {
        layout::approved_tools_dir(&self.home, project).join(format!("{rule_id}.json"))
    }

    /// "Allow and remember" (A3, A4): saves the tool as shown and the rule, in place of every older one for it. Blocking.
    /// # Errors
    /// [`RulesError::Unreadable`], [`RulesError::Held`], [`RulesError::Invalid`] when a rule blocks the tool or always asks, or a store failure; the older rule then still stands.
    pub fn remember_outside(
        &self,
        project: &ProjectId,
        shown: &OutsideTool,
    ) -> Result<String, RulesError> {
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        let mut bytes = self.reread_ok(project, &mut p)?;
        let name = Some(shown.tool.name.as_str());
        let (servers, settled) = self.server_names();
        let is_there = |id: &str| servers.iter().any(|(server, _)| server == id);
        let mut gone = Vec::new();
        for rule in rules_of(&p) {
            let RulePattern::Outside { server, .. } = &rule.pattern else {
                continue;
            };
            let is_own = names(rule, &shown.server, name);
            if rule.verdict != Decision::Allow {
                if is_own {
                    return Err(RulesError::Invalid);
                }
            } else if is_own || (settled && !is_there(server)) {
                gone.push(rule.id.clone());
            }
        }
        for id in &gone {
            let without = bytes
                .as_deref()
                .and_then(|bytes| without_rule(bytes, id, |v| v == Decision::Allow));
            bytes = Some(without.ok_or(RulesError::UnknownRule)?.0);
        }
        let draft = RuleDraft {
            class: ToolClass::Outside,
            pattern: RulePattern::Outside {
                server: shown.server.clone(),
                tool: Some(shown.tool.name.clone()),
                entry: Some(shown.entry.clone()),
                version: Some(shown.tool.version.clone()),
            },
        };
        let rule = draft.into_rule(uuid::Uuid::now_v7().to_string());
        let out = with_rule(bytes.as_deref(), &rule)?;
        let approved = Approved {
            server: shown.server.clone(),
            entry: shown.entry.clone(),
            tool: shown.tool.clone(),
        };
        let path = self.approved_path(project, &rule.id);
        let text = serde_json::to_vec(&approved).unwrap_or_default();
        write_file_whole(&path, &text).map_err(RulesError::Store)?;
        if let Err(e) = self.commit(project, &mut p, &out, true) {
            let _ = remove_whole_file(&path);
            return Err(e);
        }
        for id in &gone {
            let _ = remove_whole_file(&self.approved_path(project, id));
        }
        self.sweep(project, &p);
        Ok(rule.id)
    }

    /// Whether an allow rule for an outside tool has no record of an approval on a card.
    pub(super) fn has_no_record(&self, project: &ProjectId, rule: &Rule) -> bool {
        rule.class == ToolClass::Outside
            && rule.verdict == Decision::Allow
            && self.approved(project, rule).is_none()
    }

    /// Deletes the records that no allow rule names, while nothing that waits for the user could still name them (A4); one that stays is tried again next time.
    pub(super) fn sweep(&self, project: &ProjectId, p: &Project) {
        if super::state_of(p) != RulesState::Ok || !self.server_names().1 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(layout::approved_tools_dir(&self.home, project)) else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let id = path.file_stem().unwrap_or_default().to_string_lossy();
            let is_named = rules_of(p).iter().any(|rule| {
                rule.class == ToolClass::Outside && rule.verdict == Decision::Allow && rule.id == id
            });
            if !is_named {
                let _ = remove_whole_file(&path);
            }
        }
    }

    /// Every server's id and name, and whether that list is as the user left it.
    fn server_names(&self) -> (Vec<(String, String)>, bool) {
        let servers = lock(&self.servers).clone();
        servers.map_or((Vec::new(), false), |servers| servers.names())
    }

    /// A rule's text with the server's name in place of its id (U2).
    pub(super) fn with_names(&self, texts: Vec<&mut String>) {
        let mut texts = texts
            .into_iter()
            .filter(|text| text.contains(" outside "))
            .peekable();
        if texts.peek().is_none() {
            return;
        }
        let (servers, _) = self.server_names();
        for text in texts {
            let own = servers.iter().find(|(id, _)| text.contains(id.as_str()));
            if let Some((id, name)) = own {
                *text = text.replacen(id.as_str(), name, 1);
            }
        }
    }

    /// What an outside rule is for, as the rules list shows it (U2).
    pub(super) fn outside_view(&self, project: &ProjectId, rule: &Rule) -> Option<OutsideRuleView> {
        let RulePattern::Outside {
            server,
            tool,
            entry,
            ..
        } = &rule.pattern
        else {
            return None;
        };
        let servers = lock(&self.servers).clone();
        // While the list can't be read, nothing is known of the server.
        let own = servers.as_ref().and_then(|book| book.of_project(project));
        let is_known = own.is_some();
        let own = own.and_then(|own| own.into_iter().find(|(id, ..)| id == server));
        let fingerprint = servers.and_then(|servers| servers.fingerprint(project, server));
        let is_changed = fingerprint.is_some_and(|(now, _)| Some(&now) != entry.as_ref());
        let rests = match rule.verdict {
            Decision::Allow if self.approved(project, rule).is_none() => {
                Some(OutsideRests::NoRecord)
            }
            Decision::Allow if is_changed => Some(OutsideRests::Changed),
            _ => None,
        };
        let server_state = match &own {
            Some((.., true)) => None,
            Some(_) => Some(OutsideServerState::Off),
            None => is_known.then_some(OutsideServerState::Gone),
        };
        Some(OutsideRuleView {
            server_id: server.clone(),
            server: own.map(|(_, name, _)| name),
            tool: tool.as_deref().map(svapna_policy::plain_name),
            rests,
            server_state,
            is_unknown: false,
        })
    }
}

fn rules_of(p: &Project) -> &[Rule] {
    match p.snapshot.as_ref().map(|s| &s.content) {
        Some(Content::Rules { rules, .. }) => rules,
        _ => &[],
    }
}
