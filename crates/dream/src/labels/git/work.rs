//! What svapna's records say of a task's own commits and of where its files went (V2.5 D2 GE1, MB1).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::{Map, Value};
use svapna_store::git::history::{BranchName, Oid};
use svapna_store::{ChatId, Store};

/// A task's commits, and its last bring-back.
#[derive(Debug, Clone, Default)]
pub(super) struct Work {
    /// The commit it started from; none for an empty clone.
    pub(super) start: Option<Oid>,
    pub(super) commit: Option<Oid>,
    /// None for a detached `HEAD` and for a name git wouldn't take.
    pub(super) branch: Option<BranchName>,
    /// None in records from before it was kept.
    pub(super) head: Option<Oid>,
    /// The files that were written into the checkout, when the record names them.
    pub(super) paths: Option<BTreeSet<String>>,
    /// The files of which the user kept their own version (i304 K1).
    pub(super) kept: BTreeSet<String>,
}

/// One chat's work, and its two repos as far as they are known.
#[derive(Debug, Default)]
pub(super) struct ChatWork {
    pub(super) tasks: BTreeMap<String, Work>,
    pub(super) clone: Option<PathBuf>,
    pub(super) checkout: Option<PathBuf>,
}

impl ChatWork {
    /// What can be read; the rest is absent.
    pub(super) fn read(store: &Store, chat: &ChatId) -> Self {
        let tasks = store.read_tasks(chat).unwrap_or_default();
        let place = store.read_workspace(chat).ok().flatten();
        let (clone, checkout) = place.map_or((None, None), |p| (p.path, p.checkout));
        Self {
            tasks: works(&tasks),
            clone: clone.map(PathBuf::from),
            checkout: checkout.map(PathBuf::from),
        }
    }
}

fn works(records: &[Map<String, Value>]) -> BTreeMap<String, Work> {
    let mut works = BTreeMap::<String, Work>::new();
    for record in records {
        let text = |name: &str| record.get(name).and_then(Value::as_str);
        let id = |name: &str| text(name).and_then(Oid::parse);
        let list = |name: &str| {
            let list = record.get(name).and_then(Value::as_array);
            list.into_iter().flatten().filter_map(Value::as_str)
        };
        match (text("type"), text("taskId")) {
            (Some("finished"), Some(task)) => {
                let work = works.entry(task.to_owned()).or_default();
                work.commit = id("commit");
                work.start = id("startCommit");
                if work.start.is_none() && text("startCommit").is_some() {
                    work.commit = None;
                }
            }
            (Some("broughtBack"), _) => {
                for task in list("taskIds") {
                    let work = works.entry(task.to_owned()).or_default();
                    work.branch = text("branch").and_then(BranchName::parse);
                    work.head = id("headCommit");
                    let paths = list("paths").map(str::to_owned).collect();
                    work.paths = record.contains_key("paths").then_some(paths);
                    let kept = ["kept", "keptHidden", "keptDeleted"]
                        .into_iter()
                        .flat_map(list);
                    work.kept = kept.map(str::to_owned).collect();
                }
            }
            _ => {}
        }
    }
    works
}
