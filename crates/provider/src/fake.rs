//! The fake transport (F1): replays scripted exchanges, usually built from
//! recorded fixtures, byte for byte and in the recorded chunks, and records
//! every request it receives. All Gemini parsing runs on it exactly as on
//! live traffic. It never touches the network.
//!
//! Each `send` takes the next scripted exchange, in order. When the script
//! is empty, `send` fails as a refused connection. Requests are recorded
//! either way, so a test can count attempts and read the key that was sent.
//!
//! A test can also script stalls (a response or a chunk that never comes,
//! for the timeouts of G7) and mid-body failures, and can check with
//! [`FakeTransport::in_flight`] that a dropped stream let go of the
//! transport (A11).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use svapna_protocol::Secret;

use crate::clock::BoxFuture;
use crate::fixture::Fixture;
use crate::transport::{HttpRequest, HttpResponse, ResponseBody, Transport, TransportError};

/// One scripted answer to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakeExchange {
    /// A response with a status, headers and a scripted body.
    Respond(FakeResponse),
    /// The connection is refused (an attempt that failed on connect).
    ConnectError,
    /// No response ever comes (until the request is dropped).
    Stall,
}

/// A scripted response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeResponse {
    /// The HTTP status code.
    pub status: u16,
    /// Headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// The body, step by step; the body ends after the last step.
    pub body: Vec<BodyStep>,
}

/// One step of a scripted body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyStep {
    /// These bytes arrive as one chunk.
    Chunk(Vec<u8>),
    /// The connection fails here.
    Fail,
    /// Nothing more ever arrives (until the body is dropped).
    Stall,
}

impl From<&Fixture> for FakeResponse {
    fn from(fixture: &Fixture) -> Self {
        Self {
            status: fixture.response.status,
            headers: fixture.response.headers.clone(),
            body: fixture
                .response
                .chunks
                .iter()
                .map(|c| BodyStep::Chunk(c.as_bytes().to_vec()))
                .collect(),
        }
    }
}

impl From<&Fixture> for FakeExchange {
    fn from(fixture: &Fixture) -> Self {
        Self::Respond(FakeResponse::from(fixture))
    }
}

/// A request the fake received.
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    /// The HTTP method.
    pub method: String,
    /// The path and query.
    pub path: String,
    /// The key that would have gone in the `x-goog-api-key` header.
    pub api_key: Secret,
    /// The body.
    pub body: Vec<u8>,
}

impl RecordedRequest {
    /// The body parsed as JSON, if it is JSON.
    #[must_use]
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

#[derive(Debug, Default)]
struct State {
    script: VecDeque<FakeExchange>,
    requests: Vec<RecordedRequest>,
    in_flight: usize,
}

/// The fake transport. Cheap to clone; clones share the script and the
/// record.
#[derive(Debug, Clone, Default)]
pub struct FakeTransport {
    state: Arc<Mutex<State>>,
}

impl FakeTransport {
    /// A fake with an empty script.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A fake that answers with these exchanges, in order.
    #[must_use]
    pub fn with_script(script: impl IntoIterator<Item = FakeExchange>) -> Self {
        let fake = Self::new();
        for exchange in script {
            fake.push(exchange);
        }
        fake
    }

    /// Adds an exchange at the end of the script.
    pub fn push(&self, exchange: FakeExchange) {
        self.lock().script.push_back(exchange);
    }

    /// Adds a fixture's response at the end of the script.
    pub fn push_fixture(&self, fixture: &Fixture) {
        self.push(FakeExchange::from(fixture));
    }

    /// Every request received so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.lock().requests.clone()
    }

    /// How many scripted exchanges are left.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.lock().script.len()
    }

    /// How many requests are still held: a pending response or a body that
    /// has not been dropped. Zero once a dropped stream has let go.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.lock().in_flight
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Counts one held request while alive.
struct Held(Arc<Mutex<State>>);

impl Held {
    fn new(state: &Arc<Mutex<State>>) -> Self {
        state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .in_flight += 1;
        Self(Arc::clone(state))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.in_flight = state.in_flight.saturating_sub(1);
    }
}

impl Transport for FakeTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let exchange = {
            let mut state = self.lock();
            state.requests.push(RecordedRequest {
                method: request.method,
                path: request.path,
                api_key: request.api_key,
                body: request.body,
            });
            state.script.pop_front()
        };
        let held = Held::new(&self.state);
        Box::pin(async move {
            match exchange {
                None | Some(FakeExchange::ConnectError) => Err(TransportError::Connect),
                Some(FakeExchange::Stall) => {
                    let _held = held;
                    std::future::pending().await
                }
                Some(FakeExchange::Respond(response)) => Ok(HttpResponse {
                    status: response.status,
                    headers: response
                        .headers
                        .into_iter()
                        .map(|(n, v)| (n.to_ascii_lowercase(), v))
                        .collect(),
                    body: Box::new(FakeBody {
                        steps: response.body.into(),
                        _held: held,
                    }),
                }),
            }
        })
    }
}

struct FakeBody {
    steps: VecDeque<BodyStep>,
    _held: Held,
}

impl ResponseBody for FakeBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        let step = self.steps.pop_front();
        Box::pin(async move {
            match step {
                None => Ok(None),
                Some(BodyStep::Chunk(bytes)) => Ok(Some(bytes)),
                Some(BodyStep::Fail) => Err(TransportError::Io),
                Some(BodyStep::Stall) => std::future::pending().await,
            }
        })
    }
}
