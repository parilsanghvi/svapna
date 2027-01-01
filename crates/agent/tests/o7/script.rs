//! Tt, the scripted model transport, and the turns it answers with; shared with the daemon's O7 tests.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{HttpRequest, HttpResponse, ResponseBody, Transport, TransportError};
use tokio::sync::Semaphore;

#[derive(Clone)]
enum Step {
    Chunk(Vec<u8>),
    Hold(Arc<Semaphore>),
}

/// One scripted HTTP answer.
#[derive(Clone)]
pub struct Reply {
    status: u16,
    content_type: &'static str,
    steps: Vec<Step>,
}

impl Reply {
    fn sse(values: &[Value]) -> Self {
        Self {
            status: 200,
            content_type: "text/event-stream",
            steps: values
                .iter()
                .map(|v| Step::Chunk(format!("data: {v}\r\n\r\n").into_bytes()))
                .collect(),
        }
    }

    fn error(status: u16, body: &Value) -> Self {
        Self {
            status,
            content_type: "application/json",
            steps: vec![Step::Chunk(body.to_string().into_bytes())],
        }
    }

    /// The same answer with its last chunk held until the gate opens (`inCall`).
    pub fn held(mut self, gate: &Arc<Semaphore>) -> Self {
        let at = self.steps.len().saturating_sub(1);
        self.steps.insert(at, Step::Hold(Arc::clone(gate)));
        self
    }
}

#[derive(Default)]
struct State {
    script: VecDeque<Reply>,
    requests: Vec<(String, Vec<u8>)>,
    unscripted: usize,
}

/// Answers model calls in order and records every request's bytes; a call with no answer left is counted and refused.
#[derive(Clone, Default)]
pub struct Tt(Arc<Mutex<State>>);

impl Tt {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn push(&self, replies: impl IntoIterator<Item = Reply>) {
        self.lock().script.extend(replies);
    }

    /// The model calls' HTTP requests so far, as sent: path and body.
    pub fn raw(&self) -> Vec<(String, Vec<u8>)> {
        let all = self.lock().requests.clone();
        all.into_iter()
            .filter(|(path, _)| path.contains("enerateContent"))
            .collect()
    }

    pub fn requests(&self) -> Vec<Value> {
        self.raw()
            .iter()
            .map(|(_, b)| serde_json::from_slice(b).expect("a JSON request"))
            .collect()
    }

    /// Every step was used, unless `spare`, and no call was unscripted.
    pub fn done(&self, spare: bool) -> Result<(), String> {
        let s = self.lock();
        if s.unscripted > 0 {
            return Err(format!("Tt: {} unscripted calls", s.unscripted));
        }
        if !spare && !s.script.is_empty() {
            return Err(format!("Tt: {} scripted steps left", s.script.len()));
        }
        Ok(())
    }
}

impl Transport for Tt {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let reply = {
            let mut s = self.lock();
            s.requests
                .push((request.path.clone(), request.body.clone()));
            let next = s.script.pop_front();
            s.unscripted += usize::from(next.is_none());
            next
        };
        Box::pin(async move {
            let reply = reply.ok_or(TransportError::Connect)?;
            Ok(HttpResponse {
                status: reply.status,
                headers: vec![("content-type".to_owned(), reply.content_type.to_owned())],
                body: Box::new(Body(reply.steps.into())),
            })
        })
    }
}

struct Body(VecDeque<Step>);

impl ResponseBody for Body {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            loop {
                match self.0.pop_front() {
                    None => return Ok(None),
                    Some(Step::Chunk(b)) => return Ok(Some(b)),
                    Some(Step::Hold(gate)) => {
                        if let Ok(permit) = gate.acquire().await {
                            permit.forget();
                        }
                    }
                }
            }
        })
    }
}

pub fn gate() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(0))
}

fn chunk(parts: &[Value], finish: Option<&str>) -> Value {
    let mut candidate = json!({ "content": { "parts": parts, "role": "model" }, "index": 0 });
    let mut chunk = json!({ "modelVersion": "test-model-001" });
    if let Some(reason) = finish {
        candidate["finishReason"] = json!(reason);
        chunk["usageMetadata"] =
            json!({ "promptTokenCount": 10, "candidatesTokenCount": 5, "totalTokenCount": 15 });
    }
    chunk["candidates"] = json!([candidate]);
    chunk
}

pub fn turn(parts: &[Value], finish: &str) -> Reply {
    let mut values: Vec<Value> = parts
        .iter()
        .map(|p| chunk(std::slice::from_ref(p), None))
        .collect();
    values.push(chunk(&[], Some(finish)));
    Reply::sse(&values)
}

/// A call a model turn makes.
#[derive(Debug, Clone, PartialEq)]
pub struct C(pub String, pub Value);

pub fn call(name: &str, args: Value) -> C {
    C(name.to_owned(), args)
}

pub fn rf(path: &str) -> C {
    call("read_file", json!({ "path": path }))
}

pub fn ls(path: &str) -> C {
    call("list", json!({ "path": path }))
}

pub fn sr(pattern: &str, path: &str) -> C {
    call("search", json!({ "pattern": pattern, "path": path }))
}

pub fn pr(proposal: Value) -> C {
    call("propose_project_config", proposal)
}

/// One turn with these calls.
pub fn calls(list: impl IntoIterator<Item = C>) -> Reply {
    let parts: Vec<Value> = list
        .into_iter()
        .map(|C(name, args)| json!({ "functionCall": { "name": name, "args": args } }))
        .collect();
    turn(&parts, "STOP")
}

pub fn one(c: C) -> Reply {
    calls([c])
}

/// A turn with no tool call.
pub fn say(text: &str) -> Reply {
    turn(&[json!({ "text": text })], "STOP")
}

pub fn malformed() -> Reply {
    turn(&[], "MALFORMED_FUNCTION_CALL")
}

pub fn api_error(status: u16, name: &str, details: &Value) -> Reply {
    Reply::error(
        status,
        &json!({ "error": { "code": status, "status": name, "message": "scripted", "details": details } }),
    )
}

const RETRY_INFO: &str = "type.googleapis.com/google.rpc.RetryInfo";
const QUOTA_FAILURE: &str = "type.googleapis.com/google.rpc.QuotaFailure";

/// A 503 that may be retried at once.
pub fn unavailable() -> Reply {
    api_error(
        503,
        "UNAVAILABLE",
        &json!([{ "@type": RETRY_INFO, "retryDelay": "0s" }]),
    )
}

/// A per-minute 429 that may be retried at once.
pub fn minute_limit() -> Reply {
    api_error(
        429,
        "RESOURCE_EXHAUSTED",
        &json!([
            { "@type": QUOTA_FAILURE, "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }] },
            { "@type": RETRY_INFO, "retryDelay": "0.01s" }
        ]),
    )
}

/// A per-day 429.
pub fn day_limit() -> Reply {
    api_error(
        429,
        "RESOURCE_EXHAUSTED",
        &json!([{ "@type": QUOTA_FAILURE, "violations": [{ "quotaId": "GenerateRequestsPerDayPerProjectPerModel-FreeTier" }] }]),
    )
}

/// A 429 that names no quota and may be retried at once.
pub fn unnamed_limit() -> Reply {
    api_error(
        429,
        "RESOURCE_EXHAUSTED",
        &json!([{ "@type": RETRY_INFO, "retryDelay": "0s" }]),
    )
}

/// An answer that breaks off after `text`.
pub fn broken_off(text: &str) -> Reply {
    Reply::sse(&[chunk(&[json!({ "text": text })], None)])
}

/// The answer of a token count.
pub fn counted(tokens: u64) -> Reply {
    Reply::error(200, &json!({ "totalTokens": tokens }))
}

pub fn refused(status: u16, name: &str) -> Reply {
    api_error(status, name, &json!([]))
}
