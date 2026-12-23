//! Runs each memory method on its own thread and queues its answer (M4 SV, ER).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use svapna_memory::{CommitId, MemoryError, MemoryReader, MemoryRepo};
use svapna_protocol::{
    ErrorCode, ErrorObject, InvalidParamsData, InvalidParamsReason, MemoryCancelCheckResult,
    MemoryRefusal, MemoryRefusedData, MemoryStatus, RequestId, Response, method,
};
use svapna_store::git::run::Cancel;
use tokio::sync::Semaphore;

use super::problems::wire_problems;
use super::status::{Hold, starting, wire_status};
use super::{Memory, MemoryStep, locked, outside, reads, refs, tasks, writes};
use crate::conn::Shared;
use crate::outbox::Outbox;

const MAX_RUNNING: usize = 8;
const MAX_ANSWER: usize = 4 * 1024 * 1024;
const READ_LIMIT: Duration = Duration::from_secs(10);
const OUTSIDE_LIMIT: Duration = Duration::from_secs(20);
const CHECK_OUTSIDE_LIMIT: Duration = Duration::from_secs(40);
/// A change has no limit of its own; this only bounds a wait nothing should ever reach (SV4).
const CHANGE_LIMIT: Duration = Duration::from_hours(1);
const MAX_CHECK_ID: usize = 64;

/// The running checks of one connection, by the name the app gave each.
type Checks = Arc<Mutex<HashMap<String, Arc<Owed>>>>;

/// What one connection has running (SV3, CC5).
pub struct MemoryCalls {
    slots: Arc<Semaphore>,
    checks: Checks,
}

impl Default for MemoryCalls {
    fn default() -> Self {
        Self {
            slots: Arc::new(Semaphore::new(MAX_RUNNING)),
            checks: Checks::default(),
        }
    }
}

/// Why a method gives no result.
pub(super) enum Refusal {
    /// The params haven't the method's form.
    InvalidParams,
    /// svapna doesn't know the project.
    UnknownProject,
    /// svapna has no such chat.
    UnknownChat,
    /// A failure inside svapna, already logged.
    Internal,
    /// Refused, with what the app is told.
    Because(Box<MemoryRefusedData>),
}

impl From<MemoryRefusal> for Refusal {
    fn from(reason: MemoryRefusal) -> Self {
        Self::Because(Box::new(MemoryRefusedData {
            reason,
            status: None,
            commit: None,
            count: None,
            problems: None,
            more: None,
            path: None,
            what: None,
            cause: None,
        }))
    }
}

impl Refusal {
    /// A refusal with more than its reason.
    pub(super) fn with(reason: MemoryRefusal, fill: impl FnOnce(&mut MemoryRefusedData)) -> Self {
        let mut refusal = Self::from(reason);
        if let Self::Because(data) = &mut refusal {
            fill(data);
        }
        refusal
    }

    /// The codes of a refused check, each with how often it was found (LG2).
    fn codes(&self) -> String {
        let Self::Because(data) = self else {
            return String::new();
        };
        let mut counts = BTreeMap::new();
        for problem in data.problems.iter().flatten() {
            let code = serde_json::to_value(problem.code).unwrap_or_default();
            let code = code.as_str().unwrap_or_default().to_owned();
            *counts.entry(code).or_insert(0) += 1;
        }
        if let Some(more) = data.more.filter(|more| *more > 0) {
            counts.insert("more".to_owned(), more);
        }
        let counts = counts.iter().map(|(code, count)| format!("{code}={count}"));
        counts.collect::<Vec<_>>().join(",")
    }

    /// Its name in the log, with nothing from memory in it (LG2).
    fn name(&self) -> String {
        match self {
            Self::InvalidParams => "invalidParams".to_owned(),
            Self::UnknownProject => "unknownProject".to_owned(),
            Self::UnknownChat => "unknownChat".to_owned(),
            Self::Internal => "internalError".to_owned(),
            Self::Because(data) => serde_json::to_value(data.reason)
                .ok()
                .and_then(|name| name.as_str().map(str::to_owned))
                .unwrap_or_default(),
        }
    }

    fn into_error(self) -> ErrorObject {
        match self {
            Self::InvalidParams => ErrorObject::new(ErrorCode::InvalidParams),
            Self::UnknownProject => invalid_params(InvalidParamsReason::UnknownProject),
            Self::UnknownChat => invalid_params(InvalidParamsReason::UnknownChat),
            Self::Internal => ErrorObject::new(ErrorCode::InternalError),
            Self::Because(data) => ErrorObject::with_data(
                ErrorCode::MemoryRefused,
                serde_json::to_value(data).unwrap_or(Value::Null),
            ),
        }
    }
}

fn invalid_params(reason: InvalidParamsReason) -> ErrorObject {
    let data = InvalidParamsData {
        reason,
        ask_id: None,
        last_seq: None,
        message: None,
        field: None,
    };
    ErrorObject::with_data(
        ErrorCode::InvalidParams,
        serde_json::to_value(data).unwrap_or(Value::Null),
    )
}

/// Whether anyone still wants a method's answer (SV5, CC5, UP6).
pub(super) struct GivenUp {
    asked: AtomicBool,
    outbox: Arc<Outbox>,
    /// Set for a method that the daemon's stop ends.
    stops: Option<Arc<Shared>>,
}

impl Cancel for GivenUp {
    fn is_cancelled(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
            || self.outbox.is_closed()
            || self
                .stops
                .as_ref()
                .is_some_and(|shared| is_stopping(shared))
    }
}

impl fmt::Debug for GivenUp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GivenUp").finish_non_exhaustive()
    }
}

/// One running method: memory, its deadline, and whether its answer is still wanted.
pub(super) struct Call {
    pub(super) memory: Memory,
    pub(super) shared: Arc<Shared>,
    pub(super) deadline: Instant,
    pub(super) given_up: Arc<GivenUp>,
    hold: RefCell<Option<Hold>>,
}

impl Call {
    /// Memory's reader for one read, which this refuses once the time is up or the connection is gone (SV4, SV5).
    pub(super) fn reader(&self) -> Result<&MemoryReader, Refusal> {
        self.go_on()?;
        Ok(&self.memory.reader)
    }

    /// Refuses once nobody wants the answer (SV5, CC5).
    pub(super) fn connected(&self) -> Result<(), Refusal> {
        if self.given_up.is_cancelled() {
            return Err(MemoryRefusal::Cancelled.into());
        }
        Ok(())
    }

    /// Ends a read whose time is up or whose connection is gone (SV4, SV5).
    pub(super) fn go_on(&self) -> Result<(), Refusal> {
        self.connected()?;
        if Instant::now() >= self.deadline {
            return Err(MemoryRefusal::NotReady.into());
        }
        Ok(())
    }

    /// The commit reads use now (RD1).
    pub(super) fn trusted(&self) -> Result<Option<CommitId>, Refusal> {
        let trusted = self.reader()?.trusted_commit(self.deadline);
        trusted.map_err(|error| self.refused(error))
    }

    /// Refuses a change while the start steps run (WR3, OP14).
    pub(super) fn started(&self) -> Result<(), Refusal> {
        if self.shared.memory.has_started() {
            Ok(())
        } else {
            Err(MemoryRefusal::NotReady.into())
        }
    }

    /// Runs a call that changes memory, unless it was given up; from here on it runs to its end, and no connection hears of it before the answer is queued (SV2, SV5).
    pub(super) fn change<T>(&self, run: impl FnOnce(&MemoryRepo) -> T) -> Result<T, Refusal> {
        let hold = self.memory.publisher.hold(self.status());
        self.hold.replace(Some(hold));
        self.connected()?;
        Ok(run(&self.memory.repo))
    }

    /// Counts a commit svapna has just made or put back (HK2).
    pub(super) fn wrote(&self) {
        self.shared.memory.upkeep.wrote();
    }

    /// As [`Call::wrote`], for a write, which leaves memory's state as it was and so tells no listener.
    pub(super) fn wrote_quietly(&self) {
        self.wrote();
        if let Some(hold) = self.hold.borrow_mut().as_mut() {
            hold.wrote();
        }
    }

    pub(super) fn status(&self) -> MemoryStatus {
        wire_status(&self.memory.repo.status(), &self.shared.store)
    }

    /// A refusal that carries memory's status.
    pub(super) fn refused_with_status(&self, reason: MemoryRefusal) -> Refusal {
        Refusal::with(reason, |data| data.status = Some(self.status()))
    }

    /// What a failure of memory is to the app (ER2, ER3).
    pub(super) fn refused(&self, error: MemoryError) -> Refusal {
        match error {
            MemoryError::Unavailable { .. } => self.refused_with_status(MemoryRefusal::Unavailable),
            MemoryError::Held { .. } => self.refused_with_status(MemoryRefusal::Held),
            MemoryError::NotHeld => self.refused_with_status(MemoryRefusal::NotHeld),
            MemoryError::NoLast => self.refused_with_status(MemoryRefusal::NoLast),
            MemoryError::StaleAcknowledge { .. } => {
                self.refused_with_status(MemoryRefusal::StaleChange)
            }
            MemoryError::StaleBase { live } => Refusal::with(MemoryRefusal::StaleBase, |data| {
                data.commit = Some(live.to_string());
            }),
            MemoryError::NotNow { .. } => self
                .connected()
                .err()
                .unwrap_or_else(|| MemoryRefusal::NotReady.into()),
            MemoryError::NotFound { .. } => MemoryRefusal::UnknownMemory.into(),
            MemoryError::CheckFailed { problems } => {
                let (problems, more) = wire_problems(&problems, &self.shared.store);
                Refusal::with(MemoryRefusal::CheckFailed, |data| {
                    data.problems = Some(problems);
                    data.more = Some(more);
                })
            }
            MemoryError::EmptyChange => internal("emptyChange"),
            MemoryError::NoChange => internal("noChange"),
            MemoryError::InvalidChange { .. } => internal("invalidChange"),
            MemoryError::InvalidPath { .. } => internal("invalidPath"),
            MemoryError::NotCanonical { .. } => internal("notCanonical"),
            MemoryError::NewerFormat { .. } => internal("newerFormat"),
            MemoryError::TooLarge { .. } => internal("tooLarge"),
            MemoryError::Unreadable { .. } => internal("unreadable"),
            MemoryError::Git(_) => internal("git"),
            MemoryError::Io { .. } => internal("io"),
        }
    }
}

/// A failure inside svapna, with its kind alone in the log (ER3).
pub(super) fn internal(kind: &'static str) -> Refusal {
    tracing::error!(kind, "memory failed inside svapna");
    Refusal::Internal
}

/// Whether the daemon has begun to stop (UP6).
pub(super) fn is_stopping(shared: &Shared) -> bool {
    *shared.shutdown.borrow() || shared.chats.is_shutting_down()
}

type Run = fn(&mut Call, Option<Value>) -> Result<Value, Refusal>;

/// What else a method needs or holds up.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Read,
    /// It has a `checkId`, by which it can be given up (CC5).
    Check,
    Change,
}

/// Each memory method: its name, how long it may take, and what it does.
const METHODS: [(&str, Kind, Duration, Run); 27] = [
    (
        method::MEMORY_GET_STATUS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| get_status(call, &params)),
    ),
    (
        method::MEMORY_SCOPES,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::scopes(call, &params)),
    ),
    (
        method::MEMORY_GRAPH,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::graph(call, &params)),
    ),
    (
        method::MEMORY_NODE,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::node(call, &params)),
    ),
    (
        method::MEMORY_HISTORY,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::history(call, &params)),
    ),
    (
        method::MEMORY_VERSION,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::version(call, &params)),
    ),
    (
        method::MEMORY_DELETED,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| reads::deleted(call, &params)),
    ),
    (
        method::MEMORY_OUTSIDE_CHANGE,
        Kind::Read,
        OUTSIDE_LIMIT,
        |call, params| answer(params, |params| outside::change(call, &params)),
    ),
    (
        method::MEMORY_OUTSIDE_FILE,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| outside::file(call, &params)),
    ),
    (
        method::MEMORY_CHECK_OUTSIDE,
        Kind::Check,
        CHECK_OUTSIDE_LIMIT,
        |call, params| answer(params, |params| outside::check(call, &params)),
    ),
    (
        method::MEMORY_CREATE,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::create(call, params)),
    ),
    (
        method::MEMORY_EDIT,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::edit(call, params)),
    ),
    (
        method::MEMORY_PIN,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::pin(call, &params)),
    ),
    (
        method::MEMORY_RELINK,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::relink(call, &params)),
    ),
    (
        method::MEMORY_GROUP,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::group(call, &params)),
    ),
    (
        method::MEMORY_DELETE_PREVIEW,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| writes::delete_preview(call, &params)),
    ),
    (
        method::MEMORY_DELETE,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::delete(call, params)),
    ),
    (
        method::MEMORY_RESTORE_PREVIEW,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| writes::restore_preview(call, &params)),
    ),
    (
        method::MEMORY_RESTORE,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| writes::restore(call, params)),
    ),
    (
        method::MEMORY_ACKNOWLEDGE,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| outside::acknowledge(call, &params)),
    ),
    (
        method::MEMORY_REVERT,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| outside::revert(call, &params)),
    ),
    (
        method::MEMORY_START_FRESH,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| outside::start_fresh(call, &params)),
    ),
    (
        method::MEMORY_RECHECK,
        Kind::Change,
        CHANGE_LIMIT,
        |call, params| answer(params, |params| outside::recheck(call, &params)),
    ),
    (
        method::MEMORY_CHECK_CODE_REFS,
        Kind::Check,
        refs::PROJECT_LIMIT,
        |call, params| answer(params, |params| refs::check(call, &params)),
    ),
    (
        method::MEMORY_HEAD,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| refs::head(call, &params)),
    ),
    (
        method::MEMORY_COUNTS,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| tasks::counts(call, &params)),
    ),
    (
        method::MEMORY_CHAT_NOTICES,
        Kind::Read,
        READ_LIMIT,
        |call, params| answer(params, |params| tasks::chat_notices(call, &params)),
    ),
];

/// The name a check's params give it (CC5).
fn check_id(params: Option<&Value>) -> Result<String, Refusal> {
    let id = params.and_then(|params| params.get("checkId"));
    let id = id.and_then(Value::as_str).ok_or(Refusal::InvalidParams)?;
    let allowed = |c: u8| c.is_ascii_alphanumeric() || c == b'-';
    if (1..=MAX_CHECK_ID).contains(&id.len()) && id.bytes().all(allowed) {
        Ok(id.to_owned())
    } else {
        Err(Refusal::InvalidParams)
    }
}

/// `memory.cancelCheck` (CC5): the check is answered at once, and its thread stops when it next looks.
fn cancel_check(
    calls: &MemoryCalls,
    params: Option<&Value>,
) -> Result<MemoryCancelCheckResult, Refusal> {
    let id = check_id(params)?;
    let owed = locked(&calls.checks).get(&id).cloned();
    if let Some(owed) = owed {
        owed.given_up.asked.store(true, Ordering::SeqCst);
        owed.end(Err(MemoryRefusal::Cancelled.into()));
    }
    Ok(MemoryCancelCheckResult {})
}

/// Runs a method on its params, which must be an object of the method's form (WT7).
fn answer<P: DeserializeOwned, R: Serialize>(
    params: Option<Value>,
    run: impl FnOnce(P) -> Result<R, Refusal>,
) -> Result<Value, Refusal> {
    let params = params
        .filter(Value::is_object)
        .and_then(|params| serde_json::from_value(params).ok())
        .ok_or(Refusal::InvalidParams)?;
    to_value(&run(params)?)
}

fn to_value(result: &impl Serialize) -> Result<Value, Refusal> {
    serde_json::to_value(result).map_err(|_| internal("serialize"))
}

/// `memory.getStatus` (ST3).
fn get_status(
    call: &Call,
    _: &svapna_protocol::MemoryGetStatusParams,
) -> Result<MemoryStatus, Refusal> {
    if !call.shared.memory.has_started() {
        return Ok(starting());
    }
    let status = call.reader()?.check_live(call.deadline);
    let status = status.map_err(|error| call.refused(error))?;
    Ok(wire_status(&status, &call.shared.store))
}

/// Starts `name` when it is a memory method, and says whether it is one; the answer is queued on `outbox` (SV2). `memory.cancelCheck` runs here, on the connection's own loop (CC5).
pub fn start(
    shared: &Arc<Shared>,
    calls: &MemoryCalls,
    outbox: &Arc<Outbox>,
    id: &RequestId,
    name: &str,
    params: Option<&Value>,
) -> bool {
    let found = METHODS.iter().find(|(known, ..)| *known == name);
    let name = match found {
        Some((name, ..)) => *name,
        None if name == method::MEMORY_CANCEL_CHECK => method::MEMORY_CANCEL_CHECK,
        None => return false,
    };
    let began = Instant::now();
    let asked = Asked {
        shared: Arc::clone(shared),
        outbox: Arc::clone(outbox),
        id: id.clone(),
        name,
        began,
    };
    let memory = shared.memory.memory().filter(|_| !is_stopping(shared));
    let Some(memory) = memory else {
        asked.end(Err(MemoryRefusal::ShuttingDown.into()));
        return true;
    };
    let Some(&(_, kind, limit, run)) = found else {
        let cancelled = cancel_check(calls, params);
        asked.end(cancelled.and_then(|done| to_value(&done)));
        return true;
    };
    let check = match (kind == Kind::Check).then(|| check_id(params)).transpose() {
        Ok(check) => check,
        Err(refusal) => {
            asked.end(Err(refusal));
            return true;
        }
    };
    let taken = check
        .as_ref()
        .is_some_and(|id| locked(&calls.checks).contains_key(id));
    let slot = Arc::clone(&calls.slots).try_acquire_owned();
    let (false, Ok(slot)) = (taken, slot) else {
        asked.end(Err(MemoryRefusal::Busy.into()));
        return true;
    };
    let given_up = Arc::new(GivenUp {
        asked: AtomicBool::new(false),
        outbox: Arc::clone(outbox),
        stops: (kind != Kind::Read).then(|| Arc::clone(shared)),
    });
    let owed = Arc::new(Owed {
        asked: Mutex::new(Some(asked)),
        given_up: Arc::clone(&given_up),
        check: check.map(|id| (id, Arc::clone(&calls.checks))),
    });
    if let Some((id, checks)) = &owed.check {
        locked(checks).insert(id.clone(), Arc::clone(&owed));
    }
    let working = (kind != Kind::Read).then(|| shared.memory.upkeep.working());
    let params = params.cloned();
    let mut call = Call {
        memory,
        shared: Arc::clone(shared),
        deadline: began + limit,
        given_up,
        hold: RefCell::new(None),
    };
    thread::spawn(move || {
        let ran = catch_unwind(AssertUnwindSafe(|| {
            call.shared.memory.seams.step(MemoryStep::Called(name));
            run(&mut call, params)
        }));
        let hold = call.hold.take();
        drop((call, slot, working));
        owed.end(ran.unwrap_or_else(|_| Err(internal("panic"))));
        drop(hold);
    });
    true
}

/// A request's one answer, given by its method or by the check's cancel, whichever is first.
struct Owed {
    asked: Mutex<Option<Asked>>,
    given_up: Arc<GivenUp>,
    /// A check's name, free again before its answer is queued.
    check: Option<(String, Checks)>,
}

impl Owed {
    fn end(&self, ran: Result<Value, Refusal>) {
        let Some(asked) = locked(&self.asked).take() else {
            return;
        };
        if let Some((id, checks)) = &self.check {
            locked(checks).remove(id);
        }
        asked.end(ran);
    }
}

/// A request that is still owed its answer.
struct Asked {
    shared: Arc<Shared>,
    outbox: Arc<Outbox>,
    id: RequestId,
    name: &'static str,
    began: Instant,
}

impl Asked {
    /// Queues the answer and logs one line (SV3, LG2).
    fn end(self, ran: Result<Value, Refusal>) {
        let mut outcome = ran.as_ref().map_or_else(Refusal::name, |_| "ok".to_owned());
        let codes = ran.as_ref().map_or_else(Refusal::codes, |_| String::new());
        let response = match ran {
            Ok(result) => Response::success(self.id.clone(), result),
            Err(refusal) => Response::error(Some(self.id.clone()), refusal.into_error()),
        };
        let mut line = serde_json::to_string(&response).unwrap_or_default();
        if line.is_empty() || line.len() > MAX_ANSWER {
            let error = internal("answerTooLarge");
            outcome = error.name();
            let response = Response::error(Some(self.id.clone()), error.into_error());
            line = serde_json::to_string(&response).unwrap_or_default();
        }
        let ms = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        if codes.is_empty() {
            tracing::info!(method = self.name, outcome, ms, "memory method");
        } else {
            tracing::info!(method = self.name, outcome, codes, ms, "memory method");
        }
        let seams = &self.shared.memory.seams;
        seams.step(MemoryStep::Ended(self.name, &outcome));
        let _ = self.outbox.push_answer(self.id, self.name, line);
    }
}
