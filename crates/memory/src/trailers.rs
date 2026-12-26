//! What svapna's commit messages say, written and read (M1 C).

use std::fmt::Write as _;

use svapna_store::{ChatId, ProjectId, RunId};

use crate::ids::{CommitId, NodeId};
use crate::layout::Scope;

words! {
    /// Who made a commit (C2).
    Actor {
        /// The user, in the app.
        User = "user",
        /// A dream.
        Dream = "dream",
        /// svapna itself.
        Svapna = "svapna",
    }
}

words! {
    /// What a commit did (C2).
    Action {
        /// Made the repo.
        Init = "init",
        /// Added a node.
        Create = "create",
        /// Changed a node.
        Edit = "edit",
        /// Deleted a node.
        Delete = "delete",
        /// Brought a node back.
        Restore = "restore",
        /// Pinned or unpinned a node.
        Pin = "pin",
        /// Moved links between nodes.
        Relink = "relink",
        /// Accepted a change made outside svapna.
        Acknowledge = "acknowledge",
        /// What one dream run changed (V2.5 D1 MA1).
        Dream = "dream",
        /// Undid what one dream run changed (V2.5 D10a UD4).
        Undo = "undo",
    }
}

/// A commit message's trailers (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trailers {
    /// Who.
    pub actor: Actor,
    /// What.
    pub action: Action,
    /// The run whose commit this is; a `dream` has one and nothing else does.
    pub dream_run: Option<RunId>,
    /// The run it undid; an `undo` has one and nothing else does (V2.5 D10a UD4).
    pub undo_run: Option<RunId>,
    /// The deleted chat whose memories this took away (V2.5 D10a CD2).
    pub chat_deleted: Option<ChatId>,
    /// Each scope the change touches.
    pub scopes: Vec<Scope>,
    /// Each node put or removed.
    pub nodes: Vec<NodeId>,
    /// Each node a restore brought back.
    pub restored: Vec<NodeId>,
    /// The outside commit an acknowledge accepted.
    pub acknowledged: Option<CommitId>,
    /// The trusted commit that outside change started from.
    pub outside_from: Option<CommitId>,
}

impl Trailers {
    /// The trailers of a commit that touches nothing yet.
    pub(crate) fn new(actor: Actor, action: Action) -> Self {
        Self {
            actor,
            action,
            dream_run: None,
            undo_run: None,
            chat_deleted: None,
            scopes: Vec::new(),
            nodes: Vec::new(),
            restored: Vec::new(),
            acknowledged: None,
            outside_from: None,
        }
    }

    /// The trailers of a dream run's commit (V2.5 D1 MA1).
    pub(crate) fn of_run(run: &RunId) -> Self {
        Self {
            dream_run: Some(run.clone()),
            ..Self::new(Actor::Dream, Action::Dream)
        }
    }

    /// The trailers of the user's undo of a run (V2.5 D10a UD4).
    pub(crate) fn of_undo(run: &RunId) -> Self {
        Self {
            undo_run: Some(run.clone()),
            ..Self::new(Actor::User, Action::Undo)
        }
    }

    /// The whole commit message (C1).
    #[must_use]
    pub fn message(&self) -> String {
        let action = self.action.as_str();
        let mut out = format!(
            "svapna memory: {action}\n\nSvapna-Actor: {}\nSvapna-Action: {action}\n",
            self.actor.as_str()
        );
        let mut line = |key: &str, value: &dyn std::fmt::Display| {
            let _ = writeln!(out, "Svapna-{key}: {value}");
        };
        if let Some(run) = &self.dream_run {
            line("Dream-Run", run);
        }
        if let Some(run) = &self.undo_run {
            line("Undo-Run", run);
        }
        if let Some(chat) = &self.chat_deleted {
            line("Chat-Deleted", chat);
        }
        for scope in &self.scopes {
            line("Project", &scope_word(scope));
        }
        for id in &self.nodes {
            line("Node", id);
        }
        for id in &self.restored {
            line("Restore", id);
        }
        if let Some(id) = &self.acknowledged {
            line("Acknowledged", id);
        }
        if let Some(id) = &self.outside_from {
            line("Outside-From", id);
        }
        out
    }

    /// The trailers of a message in C1's form; `None` for any other.
    #[must_use]
    pub fn parse(message: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(message).ok()?;
        let (subject, lines) = text.strip_suffix('\n')?.split_once("\n\n")?;
        let action = Action::parse(subject.strip_prefix("svapna memory: ")?)?;
        let mut lines = lines.split('\n');
        let actor = Actor::parse(lines.next()?.strip_prefix("Svapna-Actor: ")?)?;
        if lines.next()?.strip_prefix("Svapna-Action: ")? != action.as_str() {
            return None;
        }
        let mut run = |key: &str| RunId::parse(lines.next()?.strip_prefix(key)?).ok();
        let mut found = match action {
            Action::Dream => Self::of_run(&run("Svapna-Dream-Run: ")?),
            Action::Undo => Self::of_undo(&run("Svapna-Undo-Run: ")?),
            _ => Self::new(actor, action),
        };
        if found.actor != actor {
            return None;
        }
        for line in lines {
            let (key, value) = line.split_once(": ")?;
            match key {
                "Svapna-Chat-Deleted" if found.may_clean() => {
                    found.chat_deleted = Some(ChatId::parse(value).ok()?);
                }
                "Svapna-Project" => found.scopes.push(match value {
                    "user" => Scope::User,
                    id => Scope::Project(ProjectId::parse(id).ok()?),
                }),
                "Svapna-Node" => found.nodes.push(NodeId::parse(value)?),
                "Svapna-Restore" => found.restored.push(NodeId::parse(value)?),
                "Svapna-Acknowledged" if found.acknowledged.is_none() => {
                    found.acknowledged = Some(CommitId::parse(value)?);
                }
                "Svapna-Outside-From" if found.outside_from.is_none() => {
                    found.outside_from = Some(CommitId::parse(value)?);
                }
                _ => return None,
            }
        }
        Some(found)
    }

    /// Whether a deleted chat can be what it was made for, and none is named yet.
    fn may_clean(&self) -> bool {
        let fits = matches!(self.action, Action::Delete | Action::Edit);
        fits && self.actor == Actor::User && self.chat_deleted.is_none()
    }
}

/// Each scope once, in the order its trailers have (C2).
pub(crate) fn in_order<'a>(scopes: impl Iterator<Item = &'a Scope>) -> Vec<Scope> {
    let mut scopes: Vec<_> = scopes.collect();
    scopes.sort_by_key(|scope| scope_word(scope));
    scopes.dedup();
    scopes.into_iter().cloned().collect()
}

/// How a scope is named in a trailer, which is also how scopes are ordered (C2).
fn scope_word(scope: &Scope) -> &str {
    match scope {
        Scope::User => "user",
        Scope::Project(id) => id.as_str(),
    }
}
