//! svapna's model providers (P1.3); only the provider calls the network (N1) and the key never leaks (N2).

pub mod call;
pub mod clock;
pub mod decide;
pub mod fake;
#[cfg(feature = "fake-provider")]
pub mod fake_provider;
pub mod fixture;
pub mod gemini;
pub mod keychain;
pub mod scrub;
pub mod sse;
pub mod transport;
pub mod types;

pub use call::{Call, Counted, EventStream, Provider, UsageHandle};
pub use clock::{Clock, Jitter, RandomJitter, TokioClock};
pub use decide::{Decide, DecideAnswer, DecideQuestion, DecideRequest, DecideResponse};
pub use fake::{BodyStep, FakeExchange, FakeResponse, FakeTransport, RecordedRequest};
pub use fixture::Fixture;
pub use gemini::{GeminiOptions, GeminiParts, GeminiProvider};
pub use keychain::{KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, WindowsKeyStore};
pub use transport::{
    HttpRequest, HttpResponse, ReqwestTransport, ResponseBody, Transport, TransportError,
};
pub use types::{
    AttemptErrorKind, AttemptFailure, AuthCause, CallOptions, CallRequest, Event, Message,
    ModelCapabilities, Part, ProviderError, RetryPolicy, RetryReason, Role, Tier, TooLargeLimit,
    ToolDeclaration, ToolOutcome, Usage,
};
