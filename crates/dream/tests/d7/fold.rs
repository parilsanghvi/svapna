//! The ledger's lines as the state that a night reads (D1 L, D7 E), written from the specs; `whole.rs` holds it against the real one.

use svapna_dream::{
    Bench, BenchState, Blame, Day, Event, Fresh, Labelled, LedgerState, NodeState, SeenTask,
    Source, Strike,
};
use svapna_memory::{Date, NodeId};

const FULL: i64 = 100_000;

/// The part of a key after its kind and its memory.
pub fn part(key: &str, n: usize) -> &str {
    key.split(':').nth(n).unwrap_or_default()
}

fn newest(old: &mut Option<Date>, day: &Date) {
    if old.as_ref().is_none_or(|old| old < day) {
        *old = Some(day.clone());
    }
}

pub fn add(state: &mut LedgerState, key: &str, event: &Event, at: &str) {
    let by_a_run = matches!(
        event,
        Event::Seen { .. } | Event::Day { .. } | Event::ScoreSet { .. } | Event::Decay { .. }
    );
    if by_a_run && state.began.is_none() {
        state.began = Some(at.to_owned());
    }
    match event {
        Event::Day { project, day } => {
            let days = state.days.entry(project.clone()).or_default();
            days.0.insert(day.clone());
        }
        Event::Fresh { day, base } => {
            state.fresh = Some(Fresh {
                at: at.to_owned(),
                day: day.clone(),
                base: *base,
            });
        }
        Event::Decay { .. } | Event::Look { .. } => of_scope(state, event),
        Event::Seen { .. } | Event::Label { .. } | Event::Cause { .. } => of_task(state, event),
        Event::TaskMemory { .. } | Event::Dreamed { .. } | Event::UserChanged { .. } => {}
        _ => of_node(state, key, event),
    }
}

fn of_scope(state: &mut LedgerState, event: &Event) {
    let latest = |old: &mut Day, day: &Date| {
        if old.0 < *day {
            old.0 = day.clone();
        }
    };
    match event {
        Event::Decay {
            scope,
            day,
            amounts,
        } => {
            for (lost, ids) in amounts {
                for id in &ids.0 {
                    let known = state.nodes.get_mut(id).expect("a memory with a score");
                    let score = known.score.expect("its score");
                    known.score = Some(score.saturating_sub(*lost));
                }
            }
            let old = state.decayed.entry(scope.clone());
            latest(old.or_insert_with(|| Day(day.clone())), day);
        }
        Event::Look {
            project,
            day,
            stale,
            found,
        } => {
            for id in &stale.0 {
                let gone = &mut state.nodes.entry(id.clone()).or_default().gone.0;
                gone.insert(day.clone());
                while gone.len() > 3 {
                    gone.pop_first();
                }
            }
            for id in &found.0 {
                if let Some(known) = state.nodes.get_mut(id) {
                    known.gone.0.clear();
                }
            }
            let old = state.looked.entry(project.clone());
            latest(old.or_insert_with(|| Day(day.clone())), day);
        }
        _ => unreachable!("not of a scope"),
    }
}

fn of_task(state: &mut LedgerState, event: &Event) {
    match event {
        Event::Seen {
            project,
            task,
            started,
            ended,
        } => {
            if !state.labels.contains_key(task) {
                let seen = SeenTask {
                    project: project.clone(),
                    started: started.clone(),
                    ended: ended.clone(),
                    corrections: std::collections::BTreeSet::new(),
                };
                state.tasks.insert(task.clone(), seen);
            }
        }
        Event::Label {
            project,
            task,
            label,
            ended,
            failed_runs,
            weakened,
            ..
        } => {
            state.tasks.remove(task);
            let labelled = Labelled {
                project: project.clone(),
                label: *label,
                ended: ended.clone(),
                failed_runs: *failed_runs,
                weakened: *weakened,
            };
            state.labels.insert(task.clone(), labelled);
        }
        Event::Cause { task, cause, node } => {
            let blame = Blame {
                cause: *cause,
                node: node.clone(),
            };
            state.causes.insert(task.clone(), blame);
        }
        _ => unreachable!("not of a task"),
    }
}

fn of_node(state: &mut LedgerState, key: &str, event: &Event) {
    let id: &NodeId = event.node().expect("an event about a memory");
    let known = state.nodes.entry(id.clone()).or_default();
    match event {
        Event::ScoreSet { value, day, .. } => {
            known.score = Some(*value);
            newest(&mut known.scored, day);
            match part(key, 2) {
                "first" => {
                    known.first = Some(day.clone());
                    known.anew = Some(day.clone());
                }
                "restore" => known.anew = Some(day.clone()),
                _ => {}
            }
        }
        Event::Score { delta, day, .. } => {
            let sum = i64::from(known.score.expect("a score")) + delta;
            known.score = Some(u32::try_from(sum.clamp(0, FULL)).expect("in range"));
            newest(&mut known.scored, day);
            if part(key, 2) == "contradicted" {
                newest(&mut known.against, day);
            }
        }
        Event::Bench {
            state,
            since,
            from,
            until,
            ..
        } => {
            newest(
                &mut known.benched,
                &Date::parse(part(key, 3)).expect("a day"),
            );
            known.bench = (*state != BenchState::None).then(|| Bench {
                state: *state,
                since: since.clone(),
                from: from.clone(),
                until: until.clone(),
            });
        }
        Event::Strike { task, day, .. } => known.strikes.push(Strike {
            task: task.clone(),
            day: day.clone(),
        }),
        Event::Source {
            chat,
            task,
            message,
            day,
            origin,
            ..
        } => known.sources.push(Source {
            chat: chat.clone(),
            task: task.clone(),
            message: *message,
            day: day.clone(),
            origin: *origin,
        }),
        Event::Cleared { at, .. } => {
            known.strikes.clear();
            known.not_working.clear();
            known.missed.clear();
            known.cleared = known.cleared.take().max(Some(at.clone()));
        }
        _ => mark(known, event),
    }
}

fn mark(known: &mut NodeState, event: &Event) {
    match event {
        Event::NotWorking { task, .. } => {
            known.not_working.insert(task.clone());
        }
        Event::Missed { task, .. } => {
            known.missed.insert(task.clone());
        }
        Event::Contradicted { by, .. } => {
            known.contradicted.insert(by.clone());
        }
        Event::CodeChanged { .. } => known.gone.0.clear(),
        Event::PlacedByUser { day, .. } => known.placed = Some(day.clone()),
        other => panic!("no test of D7 writes {}", other.kind()),
    }
}
