//! svapna's model providers (P1.3): the provider trait and normalised
//! format, the Gemini provider, the key store, and the recorded-response
//! tooling that lets tests and CI replay Gemini without calling it.
//!
//! - [`types`]: messages, parts, tool declarations, events, usage, errors
//!   (I2 to I4, I7, E1).
//! - [`call`]: the [`Provider`] trait, the event stream and the usage handle
//!   (I1, I8).
//! - [`gemini`]: the Gemini provider (G, E), its model table (I6), request
//!   building, response assembly and error classification.
//! - [`sse`]: the server-sent events reader (G4).
//! - [`transport`]: the HTTP transport trait and the reqwest implementation
//!   (F1, G1, G7).
//! - [`fake`]: the fake transport that replays fixtures (F1).
//! - [`fixture`]: the fixture file format (V22).
//! - [`scrub`]: the recorder's scrubber and refusal check (F2, V23).
//! - [`keychain`]: the key store trait, the Windows Credential Manager store
//!   and the in-memory store (K1 to K5, D2).
//! - [`clock`]: the injectable clock and jitter (V15, V25).
//!
//! Nothing but the provider makes a network call (N1), and the key never
//! reaches a URL, a log, an error, a panic, a file or a fixture (N2).

pub mod call;
pub mod clock;
pub mod fake;
pub mod fixture;
pub mod gemini;
pub mod keychain;
pub mod scrub;
pub mod sse;
pub mod transport;
pub mod types;

pub use call::{Call, EventStream, Provider, UsageHandle};
pub use clock::{Clock, Jitter, RandomJitter, TokioClock};
pub use fake::{BodyStep, FakeExchange, FakeResponse, FakeTransport, RecordedRequest};
pub use fixture::Fixture;
pub use gemini::{GeminiOptions, GeminiParts, GeminiProvider};
pub use keychain::{KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, WindowsKeyStore};
pub use transport::{
    HttpRequest, HttpResponse, ReqwestTransport, ResponseBody, Transport, TransportError,
};
pub use types::{
    AuthCause, CallRequest, Event, Message, ModelCapabilities, Part, ProviderError, RetryReason,
    Role, TooLargeLimit, ToolDeclaration, ToolOutcome, Usage,
};
