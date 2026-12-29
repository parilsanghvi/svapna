//! What moved a memory's score, read from the ledger's lines (V2.5 D7 PT4, RP4).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Date, NodeId};
use svapna_store::ProjectId;

use super::facts::Used;
use crate::change::Event;
use crate::state::what;

/// One moment of a memory's score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// The day it counts on.
    pub day: Date,
    /// What happened: a fixed word, such as `reward`, `decay` or `strike`.
    pub what: String,
    /// The task, the waiting item or the commit behind it.
    pub who: Option<String>,
    /// The points in thousandths, or the score itself.
    pub by: Moved,
}

/// How the score moved, in thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// By this much, before the limits of a score.
    By(i64),
    /// To this score.
    To(u32),
}

/// The memory's moments in the order of the file.
pub(crate) fn moments(lines: &[(String, Event)], id: &NodeId) -> Vec<Moment> {
    let moment = |(key, event): &(String, Event)| match event {
        Event::ScoreSet { node, value, day } if node == id => Some(Moment {
            day: day.clone(),
            what: what(key).to_owned(),
            who: who(key),
            by: Moved::To(*value),
        }),
        Event::Score { node, delta, day } if node == id => Some(Moment {
            day: day.clone(),
            what: what(key).to_owned(),
            who: who(key),
            by: Moved::By(*delta),
        }),
        Event::Strike { node, task, day } if node == id => Some(Moment {
            day: day.clone(),
            what: "strike".to_owned(),
            who: Some(task.clone()),
            by: Moved::By(0),
        }),
        Event::Decay { day, amounts, .. } => {
            let mut amounts = amounts.iter();
            let (lost, _) = amounts.find(|(_, ids)| ids.0.contains(id))?;
            Some(Moment {
                day: day.clone(),
                what: "decay".to_owned(),
                who: None,
                by: Moved::By(-i64::from(*lost)),
            })
        }
        _ => None,
    };
    lines.iter().filter_map(moment).collect()
}

/// The last part of a score line's key.
pub(super) fn who(key: &str) -> Option<String> {
    key.splitn(4, ':').nth(3).map(str::to_owned)
}

/// What each task gave each memory of `wanted` since its score was last set (PT4).
pub(crate) fn gave(
    lines: &[(String, Event)],
    wanted: &BTreeSet<NodeId>,
) -> BTreeMap<(NodeId, String), i64> {
    let mut gave = BTreeMap::new();
    for (key, event) in lines {
        match event {
            Event::ScoreSet { node, .. } if wanted.contains(node) => {
                gave.retain(|(of, _), _| of != node);
            }
            Event::Score { node, delta, .. } if wanted.contains(node) => {
                let who = who(key).unwrap_or_default();
                *gave.entry((node.clone(), who)).or_default() += delta;
            }
            _ => {}
        }
    }
    gave
}

/// What the line about a labelled task says of its use of memory (PT3).
pub(super) fn used(event: Event) -> Option<(String, String, TaskMemory)> {
    let Event::TaskMemory {
        project,
        task,
        started,
        shown,
        opened,
        declared,
        ..
    } = event
    else {
        return None;
    };
    let used = Used {
        shown: shown.into_iter().collect(),
        opened: opened.into_iter().collect(),
        declared: declared.into_iter().collect(),
    };
    Some((task, started, TaskMemory { project, used }))
}

/// A labelled task's project and what it had.
pub(super) struct TaskMemory {
    pub(super) project: ProjectId,
    pub(super) used: Used,
}
