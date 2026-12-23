//! Runs each memory method on its own thread and queues its answer (M4 SV, ER).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use svapna_memory::{CommitId, MemoryError, MemoryReader};
use svapna_protocol::{
    ErrorCode, ErrorObject, InvalidParamsData, InvalidParamsReason, MemoryRefusal,
    MemoryRefusedData, MemoryStatus, RequestId, Response, method,
};
use tokio::sync::Semaphore;

use super::problems::wire_problems;
use super::status::{starting, wire_status};
use super::{Memory, MemoryStep, outside, reads};
use crate::conn::Shared;
use crate::outbox::Outbox;

const MAX_RUNNING: usize = 8;
const MAX_ANSWER: usize = 4 * 1024 * 1024;
const READ_LIMIT: Duration = Duration::from_secs(10);
const OUTSIDE_LIMIT: Duration = Duration::from_secs(20);

/// How many more memory methods one connection may run (SV3).
pub struct MemoryCalls(Arc<Semaphore>);

impl Default for MemoryCalls {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(MAX_RUNNING)))
    }
}

/// Why a method gives no result.
pub(super) enum Refusal {
    /// The params haven't the method's form.
    InvalidParams,
    /// svapna doesn't know the project.
    UnknownProject,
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

    /// Its name in the log, with nothing from memory in it (LG2).
    fn name(&self) -> String {
        match self {
            Self::InvalidParams => "invalidParams".to_owned(),
            Self::UnknownProject => "unknownProject".to_owned(),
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
            Self::UnknownProject => ErrorObject::with_data(
                ErrorCode::InvalidParams,
                serde_json::to_value(InvalidParamsData {
                    reason: InvalidParamsReason::UnknownProject,
                    ask_id: None,
                    last_seq: None,
                    message: None,
                    field: None,
                })
                .unwrap_or(Value::Null),
            ),
            Self::Internal => ErrorObject::new(ErrorCode::InternalError),
            Self::Because(data) => ErrorObject::with_data(
                ErrorCode::MemoryRefused,
                serde_json::to_value(data).unwrap_or(Value::Null),
            ),
        }
    }
}

/// One running method: memory, its deadline, and who asked.
pub(super) struct Call {
    pub(super) memory: Memory,
    pub(super) shared: Arc<Shared>,
    pub(super) deadline: Instant,
    outbox: Arc<Outbox>,
}

impl Call {
    /// Memory's reader for one read, which this refuses once the time is up or the connection is gone (SV4, SV5).
    pub(super) fn reader(&self) -> Result<&MemoryReader, Refusal> {
        self.go_on()?;
        Ok(&self.memory.reader)
    }

    /// Refuses once the connection is gone (SV5).
    pub(super) fn connected(&self) -> Result<(), Refusal> {
        if self.outbox.is_closed() {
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
fn internal(kind: &'static str) -> Refusal {
    tracing::error!(kind, "memory failed inside svapna");
    Refusal::Internal
}

/// Whether the daemon has begun to stop (UP6).
pub(super) fn is_stopping(shared: &Shared) -> bool {
    *shared.shutdown.borrow() || shared.chats.is_shutting_down()
}

type Run = fn(&Call, Option<Value>) -> Result<Value, Refusal>;

/// Each memory method: its name, how long it may take, and what it does.
const METHODS: [(&str, Duration, Run); 9] = [
    (method::MEMORY_GET_STATUS, READ_LIMIT, |call, params| {
        answer(params, |params| get_status(call, &params))
    }),
    (method::MEMORY_SCOPES, READ_LIMIT, |call, params| {
        answer(params, |params| reads::scopes(call, &params))
    }),
    (method::MEMORY_GRAPH, READ_LIMIT, |call, params| {
        answer(params, |params| reads::graph(call, &params))
    }),
    (method::MEMORY_NODE, READ_LIMIT, |call, params| {
        answer(params, |params| reads::node(call, &params))
    }),
    (method::MEMORY_HISTORY, READ_LIMIT, |call, params| {
        answer(params, |params| reads::history(call, &params))
    }),
    (method::MEMORY_VERSION, READ_LIMIT, |call, params| {
        answer(params, |params| reads::version(call, &params))
    }),
    (method::MEMORY_DELETED, READ_LIMIT, |call, params| {
        answer(params, |params| reads::deleted(call, &params))
    }),
    (
        method::MEMORY_OUTSIDE_CHANGE,
        OUTSIDE_LIMIT,
        |call, params| answer(params, |params| outside::change(call, &params)),
    ),
    (method::MEMORY_OUTSIDE_FILE, READ_LIMIT, |call, params| {
        answer(params, |params| outside::file(call, &params))
    }),
];

/// Runs a method on its params, which must be an object of the method's form (WT7).
fn answer<P: DeserializeOwned, R: Serialize>(
    params: Option<Value>,
    run: impl FnOnce(P) -> Result<R, Refusal>,
) -> Result<Value, Refusal> {
    let params = params
        .filter(Value::is_object)
        .and_then(|params| serde_json::from_value(params).ok())
        .ok_or(Refusal::InvalidParams)?;
    let result = serde_json::to_value(run(params)?);
    result.map_err(|_| internal("serialize"))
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

/// Starts `name` when it is a memory method, and says whether it is one; the answer is queued on `outbox` (SV2).
pub fn start(
    shared: &Arc<Shared>,
    calls: &MemoryCalls,
    outbox: &Arc<Outbox>,
    id: &RequestId,
    name: &str,
    params: Option<&Value>,
) -> bool {
    let Some(&(name, limit, run)) = METHODS.iter().find(|(known, ..)| *known == name) else {
        return false;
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
    let Ok(slot) = Arc::clone(&calls.0).try_acquire_owned() else {
        asked.end(Err(MemoryRefusal::Busy.into()));
        return true;
    };
    let params = params.cloned();
    let call = Call {
        memory,
        shared: Arc::clone(shared),
        deadline: began + limit,
        outbox: Arc::clone(outbox),
    };
    thread::spawn(move || {
        let ran = catch_unwind(AssertUnwindSafe(|| {
            call.shared.memory.seams.step(MemoryStep::Called(name));
            run(&call, params)
        }));
        drop((call, slot));
        asked.end(ran.unwrap_or_else(|_| Err(internal("panic"))));
    });
    true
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
        tracing::info!(method = self.name, outcome, ms, "memory method");
        let seams = &self.shared.memory.seams;
        seams.step(MemoryStep::Ended(self.name, &outcome));
        let _ = self.outbox.push_answer(self.id, self.name, line);
    }
}
