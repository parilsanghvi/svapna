//! svapna's model providers (P1.3); only the provider calls the network (N1) and the key never leaks (N2).

mod attempt;
pub mod call;
pub mod claude;
pub mod clock;
pub mod decide;
pub mod fake;
#[cfg(feature = "fake-provider")]
pub mod fake_provider;
pub mod fixture;
pub mod gemini;
mod json;
pub mod keychain;
pub mod levels;
pub mod providers;
pub mod retry;
pub mod scrub;
pub mod secrets;
#[cfg(feature = "test-seam")]
pub mod sign_in;
pub mod sizes;
pub mod sse;
mod timing;
pub mod transport;
pub mod types;
pub mod wire;

pub use call::{Call, Counted, EventStream, Provider, UsageHandle};
pub use claude::{ClaudeParts, ClaudeProvider};
pub use clock::{Clock, Jitter, RandomJitter, TokioClock};
pub use decide::{Decide, DecideAnswer, DecideQuestion, DecideRequest, DecideResponse};
pub use fake::{BodyStep, FakeExchange, FakeResponse, FakeTransport, RecordedRequest};
pub use fixture::Fixture;
pub use gemini::{GeminiOptions, GeminiParts, GeminiProvider};
pub use keychain::{KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, WindowsKeyStore};
pub use providers::{OFFERED_MODELS, Providers, provider_of, start_model};
pub use secrets::{Hide, KeyPattern, Secrets};
pub use svapna_protocol::ProviderId;
pub use transport::{
    Endpoint, HttpRequest, HttpResponse, ReqwestTransport, ResponseBody, Transport, TransportError,
};
pub use types::{
    AttemptErrorKind, AttemptFailure, AuthCause, CacheUse, CallOptions, CallRequest, CreditCause,
    Event, FinishKind, Message, ModelCapabilities, Part, ProviderError, RetryPolicy, RetryReason,
    Role, Tier, TooLargeLimit, ToolDeclaration, ToolOutcome, Usage,
};
