//! Which folder a project's code references are looked up in, and what is there (M4 CO, WR3).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use svapna_memory::{Checkout, CodeRef, RefResult, RefResults, Unchecked};
use svapna_store::git::run::Cancel;
use svapna_store::{Owner, Project, ProjectId};

use super::serve::{Call, Refusal};
use crate::conn::Shared;

/// How long one write may look up its references, all projects together (WR3).
pub(super) const GATHER_LIMIT: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// Where the project's code is; `None` when that can't be told (CO1, CO2).
pub(super) fn checkout_of(call: &Call, project: &ProjectId, deadline: Instant) -> Option<Checkout> {
    match call.shared.store.load_project(project) {
        Ok(record) if !record.root_commits.is_empty() => folder_of(call, record, deadline),
        _ => Some(Checkout::None),
    }
}

/// As [`checkout_of`], for a record that needn't be a git project's (CC6).
pub(super) fn folder_of(call: &Call, record: Project, deadline: Instant) -> Option<Checkout> {
    let given_up: Arc<dyn Cancel + Send + Sync> = call.given_up.clone();
    folder_by(&call.shared, record, deadline, &given_up)
}

/// As [`folder_of`], without a call.
pub(super) fn folder_by(
    shared: &Shared,
    record: Project,
    deadline: Instant,
    given_up: &Arc<dyn Cancel + Send + Sync>,
) -> Option<Checkout> {
    let (resolver, cancel) = (Arc::clone(&shared.resolver), Arc::clone(given_up));
    let (done, found) = channel();
    thread::spawn(move || {
        let folder = Path::new(&record.last_known_path);
        let found = if folder.is_dir() {
            match resolver.owner(&record.last_known_path, deadline, cancel) {
                Ok(Owner::Project(id)) if id == record.project_id => {
                    Some(Checkout::At(folder.to_owned()))
                }
                Ok(Owner::Project(_) | Owner::Nobody) => Some(Checkout::Mismatched),
                Ok(Owner::Unknown) | Err(_) => None,
            }
        } else {
            Some(Checkout::None)
        };
        let _ = done.send(found);
    });
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match found.recv_timeout(left.min(LOOK_EVERY)) {
            Ok(found) => return found,
            Err(RecvTimeoutError::Timeout) if !left.is_zero() && !given_up.is_cancelled() => {}
            Err(_) => return None,
        }
    }
}

/// What the checkouts hold at each reference, every project by the one deadline (WR3).
pub(super) fn gathered(
    call: &Call,
    refs: Vec<(ProjectId, CodeRef)>,
    deadline: Instant,
) -> Result<RefResults, Refusal> {
    let mut projects: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (project, code_ref) in refs {
        projects.entry(project).or_default().push(code_ref);
    }
    let mut results = RefResults::default();
    for (project, refs) in projects {
        call.connected()?;
        if let Some(checkout) = checkout_of(call, &project, deadline) {
            let resolver = &call.memory.resolver;
            let cancel = &*call.given_up;
            results.extend(resolver.check_at_commit(&project, &checkout, &refs, deadline, cancel));
        } else {
            for code_ref in refs {
                let failed = RefResult::Unchecked(Unchecked::GitFailed);
                results.insert(project.clone(), code_ref, failed);
            }
        }
    }
    call.connected()?;
    Ok(results)
}
