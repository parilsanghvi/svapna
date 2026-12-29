//! What a night's scores are worked out from: tonight's files and the user's words that are on their way (V2.5 D7 OD3, FA2).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::NodeId;

use super::build::is_users;
use super::draft::Draft;
use super::op::{Decisions, Op};
use super::waiting::kept;
use crate::change::{Change, Event};
use crate::scores::{Again, Facts, Memory, Tonight, Worked, days};
use crate::state::{LedgerState, Source, State};

/// Works through the days up to tonight; `ledger` has the night's own events already.
pub(super) fn worked(
    (state, ledger): (&State, &LedgerState),
    files: &Draft,
    (decisions, facts): (&Decisions, &Facts),
    knows: &dyn Fn(&str) -> bool,
) -> Worked {
    let tonight = Tonight {
        facts,
        memories: &memories(files),
        again: &again(state, decisions, knows),
        today: &decisions.day,
        at: decisions.at.as_str(),
        knows,
    };
    days(ledger, tonight)
}

fn memories(files: &Draft) -> BTreeMap<NodeId, Memory> {
    let mut all = BTreeMap::new();
    for scope in files.scopes() {
        let entries: BTreeSet<NodeId> = files.opens(scope, &NodeId::root()).into_iter().collect();
        let live = files.all_live(scope).filter(|node| !node.id.is_root());
        let live = live.map(|node| (node, true));
        for (node, live) in live.chain(files.bench(scope).map(|node| (node, false))) {
            let memory = Memory {
                scope: scope.clone(),
                kind: node.kind,
                live,
                in_root: live && entries.contains(&node.id),
                pinned: node.pinned,
                by_user: is_users(node),
                created: node.created.as_str().to_owned(),
            };
            all.insert(node.id.clone(), memory);
        }
    }
    all
}

/// What the user said again and the ledger hasn't got, also while its evidence waits.
fn again(state: &State, decisions: &Decisions, knows: &dyn Fn(&str) -> bool) -> Vec<Again> {
    let (waiting, _) = kept(state);
    let waiting = waiting.iter().flat_map(|decision| &decision.own);
    let waits: BTreeSet<&String> = waiting.filter_map(|change| Some(said(change)?.0)).collect();
    let list = decisions.list.iter();
    let own = list.filter(|decision| matches!(decision.op, Op::AddEvidence { .. }));
    let own = own.flat_map(|decision| &decision.own);
    let all = own.chain(&decisions.events).filter_map(said);
    let new = all.filter(|(key, ..)| !knows(key));
    new.map(|(key, node, source)| Again {
        node: node.clone(),
        source,
        is_new: !waits.contains(key),
    })
    .collect()
}

fn said(change: &Change) -> Option<(&String, &NodeId, Source)> {
    let Change::Event {
        key,
        event:
            Event::Source {
                node,
                chat,
                task,
                message,
                day,
                origin,
            },
    } = change
    else {
        return None;
    };
    let source = Source {
        chat: chat.clone(),
        task: task.clone(),
        message: *message,
        day: day.clone(),
        origin: *origin,
    };
    Some((key, node, source))
}
