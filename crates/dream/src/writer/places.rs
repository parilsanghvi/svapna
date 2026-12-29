//! Which places in memory are the user's, read back once after dreams were started fresh (V2.5 D1 SF3).

use std::collections::HashSet;
use std::time::SystemTime;

use svapna_memory::{CommitId, Date, MemoryError, MemoryReader, NodeId};

use super::commit::deadline;
use crate::change::{Change, Event};
use crate::scores::{Did, is_users, live, moved, user_acts};

/// The places of the memories live in `base` that the user gave them last, by the whole history before it (D1 SF3).
/// # Errors
/// [`MemoryError`], when a read failed that may work later.
pub(crate) fn places_at(
    reader: &MemoryReader,
    base: CommitId,
    day_of: &dyn Fn(Option<SystemTime>) -> Date,
) -> Result<Vec<Change>, MemoryError> {
    let line = reader.whole_line(base, deadline())?;
    let mut places = Vec::new();
    let Some(newest) = line.commits.first() else {
        return Ok(places);
    };
    let mut after = reader.tree_view(newest.id, deadline())?;
    let mut left = live(&after);
    // Those that the user restored: their place may be older than the delete.
    let mut away = HashSet::new();
    for commit in &line.commits {
        let Some(before_id) = commit
            .before
            .filter(|_| !(left.is_empty() && away.is_empty()))
        else {
            break;
        };
        let before = reader.tree_view(before_id, deadline())?;
        if is_users(commit) {
            let acts = user_acts(commit, &day_of(commit.time), &before, &after)?;
            let back = acts.iter();
            let back = back.filter(|act| matches!(act.did, Did::Restored { .. }));
            let back: Vec<NodeId> = back.map(|act| act.node.clone()).collect();
            let own = acts.into_iter().filter(|act| act.did == Did::Placed);
            let own = own.filter(|act| left.remove(&act.node));
            places.extend(own.map(|act| Change::Event {
                key: format!("placedByUser:{}:{}", act.node, act.commit),
                event: Event::PlacedByUser {
                    node: act.node,
                    day: act.day,
                },
            }));
            away.extend(back.iter().filter_map(|id| left.take(id)));
        } else if commit.trailers.dream_run.is_some() {
            for id in moved(&before, &after)? {
                left.remove(&id);
            }
        }
        // Where one came to life isn't a place that somebody gave it later.
        let old = live(&before);
        left.retain(|id| old.contains(id));
        left.extend(away.extract_if(|id| old.contains(id)));
        after = before;
    }
    Ok(places)
}
