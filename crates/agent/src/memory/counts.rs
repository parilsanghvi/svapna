//! How often recent tasks used each memory (M3 RC6): a pure count over stored `finished` records.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use svapna_memory::Scope;
use svapna_store::ProjectId;

use super::FinishedMemory;

/// How many of the newest tasks are counted (Q16).
pub const COUNT_WINDOW: usize = 50;

/// How many tasks of the window did each thing with one memory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UseCounts {
    /// Had it in their Memory section.
    pub shown: u32,
    /// Opened a memory that lists it.
    pub listed: u32,
    /// Opened it.
    pub opened: u32,
    /// Said it shaped their work.
    pub declared: u32,
}

/// The counts for a memory of `scope`, by id, over `tasks.jsonl` records each given with its chat's project: that project's tasks, or everyone's for the user's.
#[must_use]
pub fn use_counts<'a>(
    records: impl IntoIterator<Item = (Option<&'a ProjectId>, &'a Map<String, Value>)>,
    scope: &Scope,
) -> BTreeMap<String, UseCounts> {
    let text = |record: &'a Map<String, Value>, key: &str| record.get(key).and_then(Value::as_str);
    let mut finished: Vec<_> = records
        .into_iter()
        .filter(|(project, _)| match scope {
            Scope::User => true,
            Scope::Project(id) => *project == Some(id),
        })
        .filter_map(|(_, record)| {
            let memory = FinishedMemory::in_record(record)?;
            Some((text(record, "at")?, text(record, "taskId")?, memory))
        })
        .collect();
    finished.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    let mut out = BTreeMap::new();
    for (.., memory) in finished.iter().take(COUNT_WINDOW) {
        let FinishedMemory { start, used } = memory;
        let shown = start.shown.user.iter().chain(&start.shown.project);
        count(&mut out, shown, |c| &mut c.shown);
        count(&mut out, used.listed.iter().map(|l| &l.id), |c| {
            &mut c.listed
        });
        count(&mut out, used.opened.iter().map(|o| &o.id), |c| {
            &mut c.opened
        });
        let declared = used.declared.iter().map(|d| &d.applied.id);
        count(&mut out, declared, |c| &mut c.declared);
    }
    out
}

/// Counts one task for each of these ids, however often it names one.
fn count<'a>(
    out: &mut BTreeMap<String, UseCounts>,
    ids: impl Iterator<Item = &'a String>,
    of: impl Fn(&mut UseCounts) -> &mut u32,
) {
    for id in ids.collect::<BTreeSet<_>>() {
        *of(out.entry(id.clone()).or_default()) += 1;
    }
}
