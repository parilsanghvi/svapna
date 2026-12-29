//! What a project knows already when a night's observations are grouped (V2.5 D5 GR4).

use std::collections::BTreeSet;

use svapna_memory::{NodeId, Scope};
use svapna_store::ProjectId;

use super::candidate::{Candidate, RejectedBefore, Standing};
use super::lines::{Bucket, Line};
use crate::reading::Kind;

/// The longest path that a pointer's title shows whole.
const POINTER_TITLE: usize = 65;

/// A memory as grouping needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Learned {
    /// Its scope.
    pub scope: Scope,
    /// Its id.
    pub id: NodeId,
    /// Whether it is still on the bench.
    pub benched: bool,
    /// What it is about.
    pub kind: Kind,
    /// Its title.
    pub title: String,
    /// Its summary.
    pub summary: String,
    /// When to open it.
    pub hint: String,
    /// The places it names, for a pointer.
    pub paths: Vec<String>,
    /// When it was made, RFC 3339 in UTC.
    pub created: String,
}

/// What the user rejected or undid, as its tombstone tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    /// Its scope.
    pub scope: Scope,
    /// Its id.
    pub id: NodeId,
    /// What it was about.
    pub kind: Kind,
    /// Its title.
    pub title: String,
    /// Its summary.
    pub summary: String,
    /// When, RFC 3339 in UTC.
    pub at: String,
}

/// Memory as it is when the step runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// The live and the benched memories, no indexes.
    pub learned: Vec<Learned>,
    /// What the user rejected.
    pub rejected: Vec<Rejection>,
}

impl Library {
    /// The memories that a grouping call about something of this kind showed.
    pub(crate) fn shown_for(&self, project: &ProjectId, kind: Kind) -> BTreeSet<NodeId> {
        let learned = self.learned.iter().filter(|one| {
            let is_near = match &one.scope {
                Scope::User => true,
                Scope::Project(of) => of == project,
            };
            is_near && Bucket::of(one.kind) == Bucket::of(kind)
        });
        learned.map(|one| one.id.clone()).collect()
    }
}

/// One known thing that a new observation may match.
#[derive(Debug, Clone, Copy)]
pub(super) enum Known<'a> {
    Candidate(&'a Candidate),
    Learned(&'a Learned),
    Rejected(&'a Rejection),
}

impl<'a> Known<'a> {
    pub(super) const fn kind(self) -> Kind {
        match self {
            Self::Candidate(one) => one.kind,
            Self::Learned(one) => one.kind,
            Self::Rejected(one) => one.kind,
        }
    }

    const fn is_users(self) -> bool {
        match self {
            Self::Candidate(_) => false,
            Self::Learned(one) => matches!(one.scope, Scope::User),
            Self::Rejected(one) => matches!(one.scope, Scope::User),
        }
    }

    pub(super) fn since(self) -> (&'a str, &'a NodeId) {
        match self {
            Self::Candidate(one) => (&one.made, &one.id),
            Self::Learned(one) => (&one.created, &one.id),
            Self::Rejected(one) => (&one.at, &one.id),
        }
    }

    /// The order of GR4: the project's candidates, memories and rejections, then the user's.
    fn order(self) -> (bool, u8, &'a str, &'a NodeId) {
        let users = self.is_users();
        let class = match self {
            Self::Candidate(one) => match one.state {
                Standing::Open | Standing::Benched => 0,
                Standing::Refused => 1,
                Standing::RejectedByUser => 4,
            },
            Self::Learned(one) if one.benched != users => 2,
            Self::Learned(_) => 3,
            Self::Rejected(_) => 4,
        };
        let (since, id) = self.since();
        (users, class, since, id)
    }

    /// The order of GR7; a rejection never wins.
    pub(super) fn rank(self) -> Option<(u8, bool, &'a str, &'a NodeId)> {
        let class = match self {
            Self::Learned(one) => u8::from(one.benched),
            Self::Candidate(one) if one.state == Standing::RejectedByUser => return None,
            Self::Candidate(_) => 2,
            Self::Rejected(_) => return None,
        };
        let (since, id) = self.since();
        Some((class, self.is_users(), since, id))
    }

    /// What it marks a candidate with, when the user rejected it.
    pub(super) fn rejection(self) -> Option<RejectedBefore> {
        let (id, at) = match self {
            Self::Rejected(one) => (&one.id, &one.at),
            Self::Candidate(one) => (&one.id, one.rejected.as_ref()?),
            Self::Learned(_) => return None,
        };
        Some(RejectedBefore {
            id: id.clone(),
            at: at.clone(),
        })
    }

    pub(super) fn is_at(self, path: &str) -> bool {
        match self {
            Self::Candidate(one) => one.path.as_deref().is_some_and(|own| is_same(own, path)),
            Self::Learned(one) => {
                one.kind == Kind::Pointer && one.paths.iter().any(|own| is_same(own, path))
            }
            Self::Rejected(one) => one.kind == Kind::Pointer && one.title == pointer_title(path),
        }
    }

    pub(super) fn line(self) -> Line {
        let (text, when) = match self {
            Self::Candidate(one) => (
                one.claim.clone().unwrap_or_default(),
                one.applies_when.clone(),
            ),
            Self::Learned(one) => (format!("{}: {}", one.title, one.summary), one.hint.clone()),
            Self::Rejected(one) => (format!("{}: {}", one.title, one.summary), String::new()),
        };
        let mark = match (self, self.is_users()) {
            (Self::Candidate(one), _) => match one.state {
                Standing::Open | Standing::Benched => "candidate",
                Standing::Refused => "refused",
                Standing::RejectedByUser => "rejected",
            },
            (Self::Learned(one), false) if one.benched => "benched",
            (Self::Learned(one), true) if one.benched => "user, benched",
            (Self::Learned(_), false) => "live",
            (Self::Learned(_), true) => "user, live",
            (Self::Rejected(_), false) => "rejected",
            (Self::Rejected(_), true) => "user, rejected",
        };
        Line {
            mark,
            kind: self.kind(),
            text,
            when,
        }
    }
}

/// The title that code gives a pointer (AF3).
pub(crate) fn pointer_title(path: &str) -> String {
    let path = path.replace('\\', "/");
    let length = path.chars().count();
    if length <= POINTER_TITLE {
        return format!("Where to look: {path}");
    }
    let end: String = path.chars().skip(length - (POINTER_TITLE - 3)).collect();
    format!("Where to look: ...{end}")
}

/// Whether two paths name the same place (GR2).
pub(super) fn is_same(one: &str, other: &str) -> bool {
    one.replace('\\', "/") == other.replace('\\', "/")
}

/// What `project` and the user have of `bucket`, or its pointers with none; a benched candidate is there as its memory.
pub(super) fn known<'a>(
    project: &ProjectId,
    bucket: Option<Bucket>,
    candidates: &'a [Candidate],
    library: &'a Library,
) -> Vec<Known<'a>> {
    let is_seen = |scope: &Scope| match scope {
        Scope::User => true,
        Scope::Project(of) => of == project,
    };
    let own = candidates
        .iter()
        .filter(|one| one.project == *project && one.state != Standing::Benched && !one.unseen);
    let learned = library.learned.iter().filter(|one| is_seen(&one.scope));
    let rejected = library.rejected.iter().filter(|one| is_seen(&one.scope));
    let mut all: Vec<Known<'a>> = own
        .map(Known::Candidate)
        .chain(learned.map(Known::Learned))
        .chain(rejected.map(Known::Rejected))
        .filter(|one| Bucket::of(one.kind()) == bucket)
        .collect();
    all.sort_by(|a, b| a.order().cmp(&b.order()));
    all
}
