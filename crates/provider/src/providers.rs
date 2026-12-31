//! Which provider answers a model's name, and the clients of all of them behind one [`Provider`] (Claude C1 N1, N2).

use std::fmt;
use std::sync::Arc;

use svapna_protocol::ProviderId;
use tokio::sync::mpsc;

use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::decide::{Decide, DecideRequest};
use crate::gemini::GeminiProvider;
use crate::gemini::model::UNKNOWN_MODEL;
use crate::secrets::Secrets;
use crate::types::{CallRequest, Event, ModelCapabilities, ProviderError};

/// The provider of a model, the only place that decides it (N1).
#[must_use]
pub fn provider_of(model: &str) -> ProviderId {
    if model.starts_with("claude-") {
        ProviderId::Claude
    } else {
        ProviderId::Gemini
    }
}

/// One client per provider; each request goes to its model's (N2).
#[derive(Clone)]
pub struct Providers {
    gemini: GeminiProvider,
    claude: Option<Arc<dyn Provider>>,
}

impl fmt::Debug for Providers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers")
            .field("gemini", &self.gemini)
            .field("claude", &self.claude.is_some())
            .finish()
    }
}

impl Providers {
    /// Gemini alone: a Claude name finds no model.
    #[must_use]
    pub const fn new(gemini: GeminiProvider) -> Self {
        Self {
            gemini,
            claude: None,
        }
    }

    /// The same with a client for Claude's models.
    #[must_use]
    pub fn with_claude(mut self, claude: Arc<dyn Provider>) -> Self {
        self.claude = Some(claude);
        self
    }

    /// The same with another Gemini client.
    #[must_use]
    pub fn with_gemini(mut self, gemini: GeminiProvider) -> Self {
        self.gemini = gemini;
        self
    }

    /// Gemini's client.
    #[must_use]
    pub const fn gemini(&self) -> &GeminiProvider {
        &self.gemini
    }

    /// The one list of what must stay hidden (N5).
    #[must_use]
    pub fn secrets(&self) -> &Secrets {
        self.gemini.secrets()
    }

    fn client(&self, model: &str) -> Option<&dyn Provider> {
        match provider_of(model) {
            ProviderId::Gemini => Some(&self.gemini),
            ProviderId::Claude => self.claude.as_deref(),
        }
    }
}

impl Provider for Providers {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.client(model).map_or(
            ModelCapabilities {
                flex: false,
                ..UNKNOWN_MODEL
            },
            |client| client.capabilities(model),
        )
    }

    fn call(&self, request: CallRequest) -> Call {
        if let Some(client) = self.client(&request.model) {
            return client.call(request);
        }
        let (events, received) = mpsc::unbounded_channel();
        let _ = events.send(Event::Error(ProviderError::ModelNotFound));
        Call {
            events: EventStream::new(received, Box::pin(async move { drop(events) })),
            usage: UsageHandle::new(),
        }
    }

    fn decide(&self, request: DecideRequest) -> Decide {
        match self.client(&request.model) {
            Some(client) => client.decide(request),
            None => Decide {
                future: Box::pin(std::future::ready(Err(ProviderError::ModelNotFound))),
                usage: UsageHandle::new(),
            },
        }
    }

    fn count(&self, request: CallRequest) -> Counted {
        match self.client(&request.model) {
            Some(client) => client.count(request),
            None => Box::pin(std::future::ready(Err(ProviderError::ModelNotFound))),
        }
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        self.client(&request.model)
            .unwrap_or(&self.gemini)
            .estimate(request)
    }

    fn counts_judged(&self, model: &str) -> bool {
        self.client(model)
            .is_some_and(|client| client.counts_judged(model))
    }
}
