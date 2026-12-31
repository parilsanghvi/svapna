//! The app's methods about dreams (V2.5 D10a SM1).

use std::collections::BTreeSet;

use svapna_dream::view::{Judged, Lens, Refused, Undoing, View, report};
use svapna_dream::{DreamError, DreamState, Reason};
use svapna_memory::{CommitId, NodeId};
use svapna_protocol::{
    DreamAcceptParams, DreamAcceptResult, DreamDropRejectionParams, DreamDropRejectionResult,
    DreamFault, DreamItemsParams, DreamItemsResult, DreamMarksParams, DreamMarksResult,
    DreamMemoryParams, DreamMemoryResult, DreamNoteSeenParams, DreamNoteSeenResult,
    DreamNotesParams, DreamNotesResult, DreamRefusal, DreamRejectParams, DreamRejectResult,
    DreamReportParams, DreamReportResult, DreamRunParams, DreamRunResult, DreamRunsParams,
    DreamRunsResult, DreamSettingsParams, DreamStartFreshParams, DreamStartFreshResult,
    DreamStopParams, DreamStopResult, DreamUndoParams, DreamUndoPreviewParams,
    DreamUndoPreviewResult, DreamUndoResult, MemoryRefusal, method,
};
use svapna_store::ProjectId;

use super::locked;
use super::purge::preview;
use super::settings::{consent, set_settings, settings};
use crate::memory::{
    CHANGE_LIMIT, Call, Kind, Method, READ_LIMIT, Ready, Refusal, answer, ready_reject, ready_undo,
    secret_values,
};

/// Each method of dreams but `dream.now` and `dream.status`.
pub const METHODS: [Method; 19] = [
    (
        method::CHAT_DELETE_PREVIEW,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| preview(call, &params)),
    ),
    (
        method::DREAM_NOTES,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| notes(call, &params)),
    ),
    (
        method::DREAM_RUNS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| runs(call, &params)),
    ),
    (method::DREAM_RUN, Kind::Read, READ_LIMIT, |call, params| {
        answer(params, |params| run(call, &params))
    }),
    (
        method::DREAM_ITEMS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| items(call, &params)),
    ),
    (
        method::DREAM_MEMORY,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| memory(call, &params)),
    ),
    (
        method::DREAM_MARKS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| marks(call, &params)),
    ),
    (
        method::DREAM_REPORT,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| numbers(call, &params)),
    ),
    (
        method::DREAM_SETTINGS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |DreamSettingsParams {}| Ok(settings(call))),
    ),
    (
        method::DREAM_NOTE_SEEN,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| note_seen(call, &params)),
    ),
    (
        method::DREAM_ACCEPT,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| accept(call, &params)),
    ),
    (
        method::DREAM_REJECT,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| reject(call, &params)),
    ),
    (
        method::DREAM_DROP_REJECTION,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| drop_rejection(call, &params)),
    ),
    (
        method::DREAM_UNDO_PREVIEW,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |_: DreamUndoPreviewParams| undo_preview(call)),
    ),
    (
        method::DREAM_UNDO,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| undo(call, &params)),
    ),
    (
        method::DREAM_STOP,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| stop(call, &params)),
    ),
    (
        method::DREAM_START_FRESH,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| start_fresh(call, &params)),
    ),
    (
        method::DREAM_CONSENT,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| consent(call, params)),
    ),
    (
        method::DREAM_SET_SETTINGS,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| set_settings(call, &params)),
    ),
];

/// Dream state; none is left once the daemon stops.
fn dreams(call: &Call) -> Result<std::sync::Arc<DreamState>, Refusal> {
    let dreams = call.shared.pending.dreams();
    dreams.ok_or_else(|| DreamRefusal::DreamStateBusy.into())
}

fn refused(call: &Call, refused: Refused) -> Refusal {
    match refused {
        Refused::InvalidParams => Refusal::InvalidParams,
        Refused::UnknownProject => Refusal::UnknownProject,
        Refused::UnknownRun => DreamRefusal::UnknownRun.into(),
        Refused::UnknownLearning => DreamRefusal::UnknownLearning.into(),
        Refused::NotWaiting => DreamRefusal::NotWaiting.into(),
        Refused::StaleBase(now) => Refusal::stale(now),
        Refused::UnknownMemory => MemoryRefusal::UnknownMemory.into(),
        Refused::DeletedMemory => MemoryRefusal::DeletedMemory.into(),
        Refused::NoMemory => {
            let why = call.changeable().err();
            why.unwrap_or_else(|| MemoryRefusal::NotReady.into())
        }
        Refused::NoSecrets => MemoryRefusal::SecretsUnavailable.into(),
        Refused::Because(why) => why.into(),
        Refused::Failed(DreamError::Memory(error)) => call.refused(error),
        Refused::Failed(error) => error.into(),
    }
}

/// Answers with what memory has now; where that can't be read, without titles (NO4).
fn seen<T>(call: &Call, show: impl Fn(&View<'_>) -> Result<T, Refused>) -> Result<T, Refusal> {
    let dreams = dreams(call)?;
    let values = secret_values(call);
    let at = call.trusted();
    // Nobody waits for the answer any more.
    call.connected()?;
    let head = at.unwrap_or_else(|_| {
        tracing::warn!("memory can't be read, so dreams are shown without titles");
        None
    });
    let mut lens = Lens {
        memory: head.map(|head| (call.lent_reader(), head)),
        values: values.as_ref(),
        deadline: call.deadline,
    };
    let look = |lens| show(&dreams.view(lens)?);
    let shown = match look(lens) {
        Err(Refused::Failed(DreamError::Memory(error))) if lens.memory.is_some() => {
            call.connected()?;
            tracing::warn!(%error, "memory can't be read, so dreams are shown without titles");
            lens.memory = None;
            look(lens)
        }
        shown => shown,
    };
    shown.map_err(|why| refused(call, why))
}

/// Answers from dream state alone.
fn without_memory<T>(
    call: &Call,
    show: impl Fn(&View<'_>) -> Result<T, Refused>,
) -> Result<T, Refusal> {
    let dreams = dreams(call)?;
    let lens = Lens {
        memory: None,
        values: None,
        deadline: call.deadline,
    };
    let view = dreams.view(lens).map_err(Refused::from);
    let shown = view.and_then(|view| show(&view));
    shown.map_err(|why| refused(call, why))
}

/// Judges with what memory has now, and without it while it starts, since a change waits for nothing.
fn judged<T>(call: &Call, judge: impl Fn(&View<'_>) -> Result<T, Refused>) -> Result<T, Refusal> {
    if call.started().is_ok() {
        seen(call, judge)
    } else {
        without_memory(call, judge)
    }
}

/// Answers only with memory at hand.
pub(super) fn with_memory<T>(
    call: &Call,
    show: impl Fn(&View<'_>) -> Result<T, Refused>,
) -> Result<T, Refusal> {
    let dreams = dreams(call)?;
    let head = call.trusted()?;
    let values = secret_values(call);
    let lens = Lens {
        memory: head.map(|head| (call.lent_reader(), head)),
        values: values.as_ref(),
        deadline: call.deadline,
    };
    let view = dreams.view(lens).map_err(Refused::from);
    let shown = view.and_then(|view| show(&view));
    shown.map_err(|why| refused(call, why))
}

fn notes(call: &Call, params: &DreamNotesParams) -> Result<DreamNotesResult, Refusal> {
    seen(call, |view| view.notes(params))
}

fn runs(call: &Call, params: &DreamRunsParams) -> Result<DreamRunsResult, Refusal> {
    without_memory(call, |view| view.runs(params))
}

fn run(call: &Call, params: &DreamRunParams) -> Result<DreamRunResult, Refusal> {
    seen(call, |view| view.run(params))
}

fn items(call: &Call, params: &DreamItemsParams) -> Result<DreamItemsResult, Refusal> {
    seen(call, |view| view.items(params))
}

fn memory(call: &Call, params: &DreamMemoryParams) -> Result<DreamMemoryResult, Refusal> {
    with_memory(call, |view| view.memory(params))
}

fn marks(call: &Call, params: &DreamMarksParams) -> Result<DreamMarksResult, Refusal> {
    seen(call, |view| view.marks(params))
}

fn numbers(call: &Call, _: &DreamReportParams) -> Result<DreamReportResult, Refusal> {
    let store = &call.shared.store;
    report(store.root().to_owned(), store.clock()).map_err(Refusal::from)
}

fn note_seen(call: &Call, params: &DreamNoteSeenParams) -> Result<DreamNoteSeenResult, Refusal> {
    call.connected()?;
    if without_memory(call, |view| view.note_seen(params))? {
        call.shared.dreams.asks();
    }
    Ok(DreamNoteSeenResult {})
}

fn accept(call: &Call, params: &DreamAcceptParams) -> Result<DreamAcceptResult, Refusal> {
    call.connected()?;
    call.started()?;
    if with_memory(call, |view| view.accept(params))? {
        call.shared.dreams.asks();
    }
    Ok(DreamAcceptResult {})
}

/// `dream.reject` (RJ): a candidate changes in dream state alone, a memory goes with a commit of the user's.
fn reject(call: &Call, params: &DreamRejectParams) -> Result<DreamRejectResult, Refusal> {
    call.connected()?;
    match judge(call, params) {
        // Memory moved on while the commit was made ready.
        Err(Refusal::Because(data)) if data.reason == MemoryRefusal::StaleBase => {
            judge(call, params)
        }
        done => done,
    }
}

fn judge(call: &Call, params: &DreamRejectParams) -> Result<DreamRejectResult, Refusal> {
    let names = |ids: &[NodeId]| ids.iter().map(NodeId::to_string).collect();
    let only = |id: &NodeId| DreamRejectResult {
        commit: None,
        ids: vec![id.to_string()],
        made_from: None,
    };
    match judged(call, |view| view.reject(params))? {
        Judged::Already(id) => Ok(only(&id)),
        Judged::Candidate(id, projects) => {
            call.shared.pending.tell(&projects);
            call.shared.dreams.asks();
            Ok(only(&id))
        }
        Judged::Memory {
            scope,
            id,
            head,
            items,
            made_from,
        } => {
            let shown = CommitId::parse(&params.base).ok_or_else(|| Refusal::stale(head))?;
            let at = (shown, head);
            let ready = ready_reject(call, (&scope, &id), at, params.orphans.as_ref())?;
            let commit = write_and_follow(call, &items, &ready)?;
            Ok(DreamRejectResult {
                commit: Some(commit.to_string()),
                ids: names(&ready.ids),
                made_from: (!made_from.is_empty()).then_some(made_from),
            })
        }
    }
}

fn drop_rejection(
    call: &Call,
    params: &DreamDropRejectionParams,
) -> Result<DreamDropRejectionResult, Refusal> {
    call.connected()?;
    if judged(call, |view| view.drop_rejection(params))? {
        call.shared.dreams.asks();
    }
    Ok(DreamDropRejectionResult {})
}

fn undo_preview(call: &Call) -> Result<DreamUndoPreviewResult, Refusal> {
    match undoing(call) {
        Ok((undoing, _)) => {
            let lists = with_memory(call, |view| Ok(view.show_undo(&undoing)))?;
            Ok(DreamUndoPreviewResult::Lists(lists))
        }
        Err(Refusal::Dream(data)) if is_no_undo(data.reason) => {
            let none = data.reason;
            Ok(DreamUndoPreviewResult::Nothing { none })
        }
        Err(refusal) => Err(refusal),
    }
}

const fn is_no_undo(why: DreamRefusal) -> bool {
    matches!(
        why,
        DreamRefusal::NothingToUndo | DreamRefusal::TooOld | DreamRefusal::AlreadyUndone
    )
}

/// The undo of the newest night; what points at code that isn't there stays deleted.
fn undoing(call: &Call) -> Result<(Undoing, Ready), Refusal> {
    let mut no_code = BTreeSet::new();
    loop {
        call.connected()?;
        let store = &call.shared.store;
        let undoing = with_memory(call, |view| view.undoing(store, &no_code))?;
        let changes = undoing.changes.clone();
        let (ready, missing) = ready_undo(call, &undoing.run, undoing.base, changes)?;
        let known = no_code.len();
        no_code.extend(missing);
        if no_code.len() == known {
            return Ok((undoing, ready));
        }
    }
}

/// `dream.undo` (UD): one commit of the user's, and what follows from it in dream state.
fn undo(call: &Call, params: &DreamUndoParams) -> Result<DreamUndoResult, Refusal> {
    call.connected()?;
    call.changeable()?;
    call.shared.dreams.wait_answered();
    // A night whose commit is being applied is the newest one.
    dreams(call)?.wait_settled()?;
    match take_back(call, params) {
        // Memory moved on while the commit was made ready.
        Err(Refusal::Because(data)) if data.reason == MemoryRefusal::StaleBase => {
            take_back(call, params)
        }
        done => done,
    }
}

fn take_back(call: &Call, params: &DreamUndoParams) -> Result<DreamUndoResult, Refusal> {
    with_memory(call, |view| view.may_undo(params))?;
    let (undoing, ready) = undoing(call)?;
    with_memory(call, |view| view.is_as_shown(&undoing, params))?;
    let commit = write_and_follow(call, &undoing.items, &ready)?;
    Ok(DreamUndoResult {
        commit: commit.to_string(),
    })
}

/// Makes a commit of the user's together with what follows from it for dreams, and tells the windows.
fn write_and_follow(
    call: &Call,
    items: &[(ProjectId, NodeId)],
    ready: &Ready,
) -> Result<CommitId, Refusal> {
    // The worker's first look needs the lock that is taken next.
    call.shared.dreams.wait_answered();
    let (projects, items): (Vec<_>, Vec<_>) = items.iter().cloned().unzip();
    let commit = dreams(call)?.with_commit(&items, || ready.write(call))?;
    call.shared.pending.tell(&projects);
    call.shared.dreams.asks();
    Ok(commit)
}

/// `dream.stop`: ends what can still be ended, and answers the same when nothing can.
fn stop(call: &Call, _: &DreamStopParams) -> Result<DreamStopResult, Refusal> {
    call.connected()?;
    let shared = &call.shared;
    if let Some(dreams) = shared.dreams.state(shared) {
        shared.dreams.stop_tonight(&dreams);
    }
    Ok(DreamStopResult {})
}

/// `dream.startFresh` (D1 SF), only for the reason the user read.
fn start_fresh(
    call: &Call,
    params: &DreamStartFreshParams,
) -> Result<DreamStartFreshResult, Refusal> {
    call.changeable()?;
    let dreams = dreams(call)?;
    // The second of two windows finds what the first one did.
    let one = locked(&call.shared.dreams.choosing);
    let Err(DreamError::Unavailable { reason: seen }) = dreams.read() else {
        return Err(DreamRefusal::NotAllowed.into());
    };
    let is_seen = match &seen {
        Reason::Damaged { .. } => params.seen == DreamFault::Damaged,
        Reason::NewerFormat { .. } => params.seen == DreamFault::NewerFormat,
        Reason::GuardFailed { .. } | Reason::Io { .. } => false,
    };
    if !is_seen {
        return Err(DreamRefusal::NotAllowed.into());
    }
    call.connected()?;
    let started = call.shared.pending.start_fresh(&seen);
    drop(one);
    call.shared.dreams.look_again();
    started.map_err(|why| refused(call, why.into()))?;
    call.shared.dreams.asks();
    Ok(DreamStartFreshResult {})
}
