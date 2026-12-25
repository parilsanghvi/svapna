//! What changed in memory outside svapna, for the user to look at, accept or undo, and memory's other ways back to ok (M4 OC, OP10 to OP14).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use svapna_agent::auto::scripts::{VIEW_BYTES, VIEW_LINES, diff_entries};
use svapna_agent::shell::redaction_values;
use svapna_memory::{
    Change, CommitId, LiveRef, MemoryError, MemoryPath, MemoryRepo, NodeFile, NotNow, PathKind,
    Record, RedactionValues, RefResults, StateName, Tombstone, Tree, TreeView as _,
    UnavailableReason, Unreadable, WriteInputs, new_refs,
};
use svapna_protocol::{
    DiffEntry, MemoryAcknowledgeParams, MemoryCheckOutsideParams, MemoryCheckOutsideResult,
    MemoryFileChange, MemoryFileKind, MemoryLive, MemoryOutsideChangeParams,
    MemoryOutsideChangeResult, MemoryOutsideEntry, MemoryOutsideFault, MemoryOutsideFileParams,
    MemoryOutsideFileResult, MemoryRecheckParams, MemoryRefusal, MemoryRevertParams,
    MemoryStartFreshParams, MemoryStatus, MemoryUnexpected,
};
use svapna_store::{GitLocatorInputs, locate_git};

use super::checkout::{GATHER_LIMIT, gathered};
use super::graph::is_failure;
use super::problems::{cut_path, wire_problems};
use super::serve::{Call, Refusal};
use super::wire::{cap_out, commit_in, count, live_in, live_out, scope_out};

const MAX_FILES: usize = 1_000;
const MAX_UNEXPECTED: usize = 100;

/// Where `live` is now and the last accepted commit, when memory is held (OC6).
fn held(call: &Call) -> Result<(LiveRef, Option<CommitId>), Refusal> {
    let status = call.reader()?.check_live(call.deadline);
    let status = status.map_err(|error| refused(call, error))?;
    if status.state == StateName::Held {
        Ok((status.live, status.last))
    } else {
        Err(call.refused_with_status(MemoryRefusal::NotHeld))
    }
}

/// An outside change as the user was shown it (OC6).
type Shown = (LiveRef, Option<CommitId>);

fn shown_in(live: &MemoryLive, last: Option<&str>) -> Result<Shown, Refusal> {
    Ok((live_in(live)?, last.map(commit_in).transpose()?))
}

/// Refuses unless memory is held just as the user was shown it (OC6).
fn still_shown(call: &Call, shown: Shown) -> Result<(), Refusal> {
    if held(call)? == shown {
        Ok(())
    } else {
        Err(call.refused_with_status(MemoryRefusal::StaleChange))
    }
}

/// The outside commit, when `live` is one (OC6).
fn commit_of(live: LiveRef) -> Result<CommitId, Refusal> {
    match live {
        LiveRef::At(commit) => Ok(commit),
        LiveRef::Absent | LiveRef::Foreign => Err(unreadable(MemoryOutsideFault::Live, None)),
    }
}

/// As [`Call::refused`], but memory that can't be used has no outside change to show.
fn refused(call: &Call, error: MemoryError) -> Refusal {
    match error {
        MemoryError::Unavailable { .. } => call.refused_with_status(MemoryRefusal::NotHeld),
        error => call.refused(error),
    }
}

fn unreadable(what: MemoryOutsideFault, path: Option<&str>) -> Refusal {
    Refusal::with(MemoryRefusal::OutsideUnreadable, |data| {
        data.what = Some(what);
        data.path = path.map(|path| cut_path(path).0);
    })
}

/// What a failure to read the outside commit is to the app (ER2).
fn outside_refused(call: &Call, error: MemoryError) -> Refusal {
    match &error {
        MemoryError::Unreadable { what } => match what {
            Unreadable::Live => unreadable(MemoryOutsideFault::Live, None),
            Unreadable::Commit(_) => unreadable(MemoryOutsideFault::Commit, None),
            Unreadable::Path(path) => unreadable(MemoryOutsideFault::Path, Some(path)),
        },
        MemoryError::TooLarge { path, .. } => unreadable(MemoryOutsideFault::TooLarge, Some(path)),
        MemoryError::InvalidPath { path } => {
            unreadable(MemoryOutsideFault::InvalidPath, Some(path))
        }
        MemoryError::NewerFormat { path } => Refusal::with(MemoryRefusal::OutsideNewer, |data| {
            data.path = Some(cut_path(path).0);
        }),
        _ => refused(call, error),
    }
}

/// The two trees of an outside change.
struct Trees {
    last: Option<(CommitId, Arc<Tree>)>,
    live: (CommitId, Arc<Tree>),
}

impl Trees {
    fn read(call: &Call, live: CommitId, last: Option<CommitId>) -> Result<Self, Refusal> {
        let tree = call.reader()?.read_tree(live, call.deadline);
        let live = (live, tree.map_err(|error| outside_refused(call, error))?);
        let mut trees = Self { last: None, live };
        if let Some(last) = last {
            let tree = call.reader()?.read_tree(last, call.deadline);
            let tree = tree.map_err(|error| refused(call, error))?;
            tree.whole().map_err(|error| refused(call, error))?;
            trees.last = Some((last, tree));
        }
        Ok(trees)
    }

    /// What was done to a file; `None` when nothing was, or when the change wasn't read that far.
    fn change(&self, path: &MemoryPath) -> Option<MemoryFileChange> {
        let last = self.last.as_ref();
        let old = last.and_then(|(_, tree)| tree.files.get(path));
        let live = &self.live.1;
        match (old, live.files.get(path)) {
            (None, Some(_)) => Some(MemoryFileChange::Added),
            (Some(old), Some(new)) => (old.id != new.id).then_some(MemoryFileChange::Changed),
            (Some(_), None) => live.outline.is_none().then_some(MemoryFileChange::Removed),
            (None, None) => None,
        }
    }

    /// Every file that differs, by path.
    fn changes(&self) -> BTreeSet<&MemoryPath> {
        let last = self.last.iter().flat_map(|(_, tree)| tree.files.keys());
        let all = last.chain(self.live.1.files.keys());
        all.filter(|path| self.change(path).is_some()).collect()
    }
}

/// OC1's order: the user scope's paths, then the projects', each by path.
fn shown_order(path: &str) -> (bool, &str) {
    (!path.starts_with("user/"), path)
}

/// `memory.outsideChange` (OC1).
pub(super) fn change(
    call: &Call,
    params: &MemoryOutsideChangeParams,
) -> Result<MemoryOutsideChangeResult, Refusal> {
    let (live, last) = held(call)?;
    let mut found = MemoryOutsideChangeResult {
        last: last.map(|commit| commit.to_string()),
        live: live_out(live),
        files: Vec::new(),
        more: 0,
        capped: None,
        unexpected: Vec::new(),
        unexpected_more: 0,
    };
    let LiveRef::At(live) = live else {
        return Ok(found);
    };
    let trees = Trees::read(call, live, last)?;
    let tree = &trees.live.1;
    found.capped = tree.outline.as_ref().map(|outline| cap_out(outline.what));
    let unexpected = tree.unexpected.iter().take(MAX_UNEXPECTED).map(|entry| {
        let (path, cut) = cut_path(&entry.path);
        MemoryUnexpected { path, cut }
    });
    found.unexpected = unexpected.collect();
    found.unexpected_more = count(tree.unexpected.len().saturating_sub(MAX_UNEXPECTED));
    let after = params.after.as_deref();
    let mut left: Vec<_> = trees
        .changes()
        .into_iter()
        .filter(|path| after.is_none_or(|after| shown_order(path.as_str()) > shown_order(after)))
        .collect();
    left.sort_by_key(|path| shown_order(path.as_str()));
    found.more = count(left.len().saturating_sub(MAX_FILES));
    let values = secret_values(call);
    for path in left.into_iter().take(MAX_FILES) {
        let Some(change) = trees.change(path) else {
            continue;
        };
        let title = match &values {
            Some(values) => title(call, &trees, path)?.filter(|title| values.allow_title(title)),
            None => None,
        };
        found.files.push(MemoryOutsideEntry {
            path: path.to_string(),
            change,
            what: match path.kind() {
                PathKind::Node => MemoryFileKind::Memory,
                PathKind::Root => MemoryFileKind::Root,
                PathKind::Tombstone => MemoryFileKind::DeletedEntry,
                PathKind::Bench => MemoryFileKind::Bench,
            },
            scope: Some(scope_out(path.scope())),
            id: Some(path.id().to_string()),
            title,
        });
    }
    Ok(found)
}

/// What no title may hold; `None` when it can't be listed, and then no title is sent (SL).
pub(super) fn secret_values(call: &Call) -> Option<RedactionValues> {
    let held = crate::workspaces::held_keys(&call.shared)()?;
    Some(RedactionValues::new(redaction_values(&held)))
}

/// The file's title in `live`, or in the last accepted commit when `live` gives none; a root has none (OC1, WT2).
fn title(call: &Call, trees: &Trees, path: &MemoryPath) -> Result<Option<String>, Refusal> {
    if path.kind() == PathKind::Root {
        return Ok(None);
    }
    for (commit, tree) in std::iter::once(&trees.live).chain(&trees.last) {
        let Some(file) = tree.files.get(path) else {
            continue;
        };
        if file.size.is_none() {
            continue;
        }
        if let Some(header) = call.shared.memory.checker.header(file.id) {
            return Ok(Some(header.node.title.clone()));
        }
        let read = call.reader()?.read_blob(*commit, path, call.deadline);
        let title = read.and_then(|bytes| match path.kind() {
            PathKind::Tombstone => Tombstone::parse(path, &bytes).map(|entry| entry.title),
            _ => NodeFile::parse(path, &bytes).map(|node| node.title),
        });
        match title {
            Ok(title) => return Ok(Some(title)),
            Err(error) if is_failure(&error) => return Err(refused(call, error)),
            Err(_) => {}
        }
    }
    Ok(None)
}

/// `memory.outsideFile` (OC3).
pub(super) fn file(
    call: &Call,
    params: &MemoryOutsideFileParams,
) -> Result<MemoryOutsideFileResult, Refusal> {
    let shown = shown_in(&params.live, params.last.as_deref())?;
    still_shown(call, shown)?;
    let (live, last) = (commit_of(shown.0)?, shown.1);
    let unknown = || Refusal::from(MemoryRefusal::UnknownPath);
    let path = MemoryPath::parse(&params.path).map_err(|_| unknown())?;
    let trees = Trees::read(call, live, last)?;
    let change = trees.change(&path).ok_or_else(unknown)?;
    let read = |commit| {
        let reader = call.reader()?;
        Ok::<_, Refusal>(reader.read_blob(commit, &path, call.deadline))
    };
    let old = match &trees.last {
        Some((last, _)) if change != MemoryFileChange::Added => {
            read(*last)?.map_err(|error| refused(call, error))?
        }
        _ => Vec::new(),
    };
    let new = if change == MemoryFileChange::Removed {
        Vec::new()
    } else {
        read(live)?.map_err(|error| outside_refused(call, error))?
    };
    call.go_on()?;
    let (Some(old), Some(new)) = (text(&old), text(&new)) else {
        return Ok(MemoryOutsideFileResult {
            entries: Vec::new(),
            cut: false,
            binary: true,
            line_endings_only: false,
        });
    };
    let all = diff_entries(old, new);
    let same = |entry: &DiffEntry| matches!(entry, DiffEntry::Same { .. } | DiffEntry::Skip { .. });
    let line_endings_only = change == MemoryFileChange::Changed && all.iter().all(same);
    let skip = usize::try_from(params.skip.unwrap_or(0)).unwrap_or(usize::MAX);
    let (entries, cut) = page(all, skip);
    Ok(MemoryOutsideFileResult {
        entries,
        cut,
        binary: false,
        line_endings_only,
    })
}

fn text(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// The whole entries from `skip` on that fit in one answer, at least one, and whether any are left (OC3).
fn page(all: Vec<DiffEntry>, skip: usize) -> (Vec<DiffEntry>, bool) {
    let mut rest = all.into_iter().skip(skip).peekable();
    let mut entries = Vec::new();
    let mut bytes = 0;
    while let Some(entry) = rest.peek() {
        bytes += match entry {
            DiffEntry::Same { text } | DiffEntry::Add { text } | DiffEntry::Del { text } => {
                text.len()
            }
            DiffEntry::Skip { .. } => 0,
        };
        if entries.len() == VIEW_LINES || (bytes > VIEW_BYTES && !entries.is_empty()) {
            return (entries, true);
        }
        entries.extend(rest.next());
    }
    (entries, false)
}

/// What the checker needs to judge the outside change the user was shown, in OC5's order. A change that can't be read whole, or that a newer svapna wrote, ends it before anything else is built.
fn inputs(call: &Call, shown: Shown) -> Result<WriteInputs, Refusal> {
    still_shown(call, shown)?;
    let (live, last) = (commit_of(shown.0)?, shown.1);
    let trees = Trees::read(call, live, last)?;
    let tree = &trees.live.1;
    tree.whole().map_err(|error| outside_refused(call, error))?;
    if let Some(entry) = tree.unexpected.first() {
        return Err(unreadable(
            MemoryOutsideFault::InvalidPath,
            Some(&entry.path),
        ));
    }
    let view = call.reader()?.tree_view(live, call.deadline);
    let view = view.map_err(|error| outside_refused(call, error))?;
    let mut added = Vec::new();
    for path in trees.changes() {
        if !tree.files.contains_key(path) {
            continue;
        }
        call.go_on()?;
        let bytes = view.bytes(path);
        let bytes = bytes.map_err(|error| outside_refused(call, error))?;
        if let Err(error @ MemoryError::NewerFormat { .. }) = Record::parse(path, &bytes) {
            return Err(outside_refused(call, error));
        }
        if last.is_some() && path.kind() == PathKind::Node {
            let path = path.clone();
            added.push(Change::Put { path, bytes });
        }
    }
    drop(view);
    let values = secret_values(call).ok_or(MemoryRefusal::SecretsUnavailable)?;
    let mut refs = RefResults::default();
    if let Some(last) = last {
        let base = call.reader()?.tree_view(last, call.deadline);
        let base = base.map_err(|error| refused(call, error))?;
        let new = new_refs(&added, &base, &values, None);
        let deadline = call.deadline.min(Instant::now() + GATHER_LIMIT);
        refs = gathered(call, new, deadline)?;
    }
    let refs = Some(refs);
    Ok(WriteInputs { values, refs })
}

/// `memory.checkOutside` (OC5).
pub(super) fn check(
    call: &Call,
    params: &MemoryCheckOutsideParams,
) -> Result<MemoryCheckOutsideResult, Refusal> {
    let shown = shown_in(&params.live, params.last.as_deref())?;
    let inputs = inputs(call, shown)?;
    call.go_on()?;
    let repo = &call.memory.repo;
    let problems = repo.check_outside(shown.0, shown.1, &inputs, call.deadline);
    let problems = problems.map_err(|error| outside_refused(call, error))?;
    let (problems, more) = wire_problems(&problems, &call.shared.store);
    Ok(MemoryCheckOutsideResult { problems, more })
}

/// `memory.acknowledge` (OP10).
pub(super) fn acknowledge(
    call: &Call,
    params: &MemoryAcknowledgeParams,
) -> Result<MemoryStatus, Refusal> {
    let shown = shown_in(&params.live, params.last.as_deref())?;
    call.started()?;
    let inputs = inputs(call, shown)?;
    let accepted = call.change(|repo| repo.acknowledge(shown.0, shown.1, &inputs))?;
    accepted.map_err(|error| outside_refused(call, error))?;
    call.wrote();
    Ok(call.status())
}

/// `memory.revert` (OP11): it reads nothing of the outside change, so it works however broken that is.
pub(super) fn revert(call: &Call, params: &MemoryRevertParams) -> Result<MemoryStatus, Refusal> {
    let shown = shown_in(&params.live, params.last.as_deref())?;
    call.started()?;
    still_shown(call, shown)?;
    let reverted = call.change(|repo| repo.revert(shown.0, shown.1))?;
    reverted.map_err(|error| refused(call, error))?;
    call.wrote();
    Ok(call.status())
}

/// `memory.startFresh` (OP12).
pub(super) fn start_fresh(
    call: &Call,
    params: &MemoryStartFreshParams,
) -> Result<MemoryStatus, Refusal> {
    call.started()?;
    let status = call.status();
    let kind = status.reason.as_ref().map(|reason| reason.kind);
    if (status.state, kind) != (params.seen.state, params.seen.reason_kind) {
        return Err(call.refused_with_status(MemoryRefusal::NotAllowed));
    }
    call.change(MemoryRepo::start_fresh)?
        .map_err(|error| match error {
            MemoryError::NotNow {
                reason: NotNow::State(_),
            } => call.refused_with_status(MemoryRefusal::NotAllowed),
            error => call.refused(error),
        })?;
    call.shared.memory.upkeep.started_fresh();
    Ok(call.status())
}

/// `memory.recheck` (OP13), which looks for git again only when memory had none it could use (UP5).
pub(super) fn recheck(call: &Call, _: &MemoryRecheckParams) -> Result<MemoryStatus, Refusal> {
    call.started()?;
    let reason = call.memory.repo.status().reason;
    let without_git = matches!(
        reason,
        Some(UnavailableReason::GitMissing | UnavailableReason::GitTooOld)
    );
    let git = without_git.then(|| locate_git(&GitLocatorInputs::afresh()));
    call.change(|repo| repo.recheck(git.flatten()))?;
    Ok(call.status())
}
