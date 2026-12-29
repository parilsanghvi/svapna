//! The indexes a dream makes, one for each kind, with their fixed text (V2.5 D3 PL2, PL5).

use crate::header::{Format, Timestamp};
use crate::ids::NodeId;
use crate::layout::ScopeKind;
use crate::node::{Author, Kind, NodeFile};

/// The text of one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexText {
    /// The kind it collects.
    pub holds: Kind,
    /// Its title, unless a live memory has it.
    pub title: String,
    /// Its summary.
    pub summary: &'static str,
    /// When an agent should open it.
    pub open_when: &'static str,
}

impl IndexText {
    /// The text for the first index of a kind, or for the one that follows it when `more`; an `index` has none.
    #[must_use]
    pub fn of(holds: Kind, more: bool) -> Option<Self> {
        let (title, next, summary, open_when) = match holds {
            Kind::UserPreference => (
                "Preferences",
                "More preferences",
                "How the user wants things done.",
                "choosing how to do something the user may have a view on",
            ),
            Kind::Behavior => (
                "How the user works",
                "More how the user works",
                "Habits seen over time, each with its situation.",
                "planning a longer task",
            ),
            Kind::ProjectConvention => (
                "Project conventions",
                "More project conventions",
                "Rules and habits of this project.",
                "adding or changing code here",
            ),
            Kind::ProjectPointer => (
                "Where things are",
                "More where things are",
                "Places in this project and when to look there.",
                "looking for something in this project",
            ),
            Kind::AiFailure => (
                "Lessons learned",
                "More lessons learned",
                "Things that went wrong here before.",
                "starting work like something done before",
            ),
            Kind::Index => return None,
        };
        Some(Self {
            holds,
            title: if more { next } else { title }.to_owned(),
            summary,
            open_when,
        })
    }

    /// The index itself, still empty.
    #[must_use]
    pub fn node(
        &self,
        id: NodeId,
        scope: ScopeKind,
        title: String,
        dream_logic: String,
        at: Timestamp,
    ) -> NodeFile {
        NodeFile {
            format: Format::Two,
            id,
            title,
            kind: Kind::Index,
            scope,
            summary: self.summary.to_owned(),
            open_when: self.open_when.to_owned(),
            links: Vec::new(),
            code_refs: Vec::new(),
            pinned: false,
            protected: false,
            immune: false,
            stated: false,
            holds: Some(self.holds),
            author: Author::Dream {
                model: None,
                dream_logic,
            },
            created: at.clone(),
            updated: at,
            evidence: Vec::new(),
            body: String::new(),
        }
    }

    /// Whether the title is this one, or this one and a number from 2.
    fn has_title(&self, title: &str) -> bool {
        let Some(rest) = title.strip_prefix(&self.title) else {
            return false;
        };
        let number = rest.strip_prefix(' ').and_then(|n| n.parse::<u32>().ok());
        rest.is_empty() || number.is_some_and(|n| n >= 2 && rest == format!(" {n}"))
    }
}

/// Whether a new index holds only what svapna gives it (CK9).
pub(crate) fn is_own_index(node: &NodeFile) -> bool {
    let Some(holds) = node.holds else {
        return false;
    };
    let mut texts = [false, true]
        .into_iter()
        .filter_map(|more| IndexText::of(holds, more));
    let same = texts.any(|text| {
        text.has_title(&node.title)
            && node.summary == text.summary
            && node.open_when == text.open_when
    });
    same && node.body.is_empty() && node.code_refs.is_empty()
}
