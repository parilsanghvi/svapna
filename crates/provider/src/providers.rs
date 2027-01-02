//! Which provider answers a model's name, and the clients of all of them behind one [`Provider`] (Claude C1 N1, N2).

use std::fmt;
use std::sync::Arc;

use svapna_protocol::{ProviderId, Secret};
use tokio::sync::mpsc;

use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::claude::ClaudeProvider;
use crate::claude::model::{OPUS_MODEL, SONNET_MODEL};
use crate::decide::{Decide, DecideRequest};
use crate::gemini::GeminiProvider;
use crate::gemini::model::{DEFAULT_WAKE_MODEL, UNKNOWN_MODEL};
use crate::keychain::{KeyEntry, KeyStore, KeyStoreError};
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

/// The models offered for a chat (Claude C5 W2).
pub const OFFERED_MODELS: [&str; 3] = [DEFAULT_WAKE_MODEL, OPUS_MODEL, SONNET_MODEL];

/// The model a chat starts on when only this provider has a key (Claude C3 M1).
#[must_use]
pub const fn start_model(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::Gemini => DEFAULT_WAKE_MODEL,
        ProviderId::Claude => SONNET_MODEL,
    }
}

/// One client per provider; each request goes to its model's (N2).
#[derive(Clone)]
pub struct Providers {
    gemini: GeminiProvider,
    claude: Option<Arc<dyn Provider>>,
    /// Where Claude's key is kept.
    claude_key: Option<(Arc<dyn KeyStore>, KeyEntry)>,
    /// Models taken to read pictures before the table says so (b8 MG10).
    picture_models: &'static [&'static str],
}

impl fmt::Debug for Providers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers")
            .field("gemini", &self.gemini)
            .field("claude", &self.claude.is_some())
            .finish_non_exhaustive()
    }
}

impl Providers {
    /// Gemini alone: a Claude name finds no model.
    #[must_use]
    pub const fn new(gemini: GeminiProvider) -> Self {
        Self {
            gemini,
            claude: None,
            claude_key: None,
            picture_models: &[],
        }
    }

    /// The same, with these models taken to read pictures: for tests, and the live check that the table waits for (b8 MG10).
    #[must_use]
    pub const fn with_picture_models(mut self, models: &'static [&'static str]) -> Self {
        self.picture_models = models;
        self
    }

    /// The same with a client for Claude's models that keeps no key in svapna's store.
    #[must_use]
    pub fn with_claude(mut self, claude: Arc<dyn Provider>) -> Self {
        self.claude = Some(claude);
        self
    }

    /// The same with Claude's own client and its key.
    #[must_use]
    pub fn with_claude_client(mut self, claude: ClaudeProvider) -> Self {
        let entry = claude.key_entry().clone();
        self.claude_key = Some((Arc::clone(claude.key_store()), entry));
        self.with_claude(Arc::new(claude))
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

    /// Where a provider's key is kept; `None` for a provider without a client.
    #[must_use]
    pub fn key_place(&self, provider: ProviderId) -> Option<(&Arc<dyn KeyStore>, &KeyEntry)> {
        match provider {
            ProviderId::Gemini => Some((self.gemini.key_store(), self.gemini.key_entry())),
            ProviderId::Claude => self.claude_key.as_ref().map(|(keys, entry)| (keys, entry)),
        }
    }

    /// The provider's stored key, which stays hidden from then on.
    /// # Errors
    /// When the store can't be read.
    pub fn key(&self, provider: ProviderId) -> Result<Option<Secret>, KeyStoreError> {
        let Some((store, entry)) = self.key_place(provider) else {
            return Ok(None);
        };
        let key = store.get(entry)?;
        if let Some(key) = &key {
            self.secrets().add(key);
        }
        Ok(key)
    }

    /// The providers that have a key; one whose store can't be read counts as without.
    #[must_use]
    pub fn with_keys(&self) -> Vec<ProviderId> {
        let has_key = |provider: &ProviderId| {
            self.key(*provider).unwrap_or_else(|error| {
                tracing::warn!(%provider, %error, "the provider key store could not be read");
                None
            })
        };
        let all = ProviderId::ALL.into_iter();
        all.filter(|provider| has_key(provider).is_some()).collect()
    }
}

impl Provider for Providers {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut supports = self.client(model).map_or(
            ModelCapabilities {
                flex: false,
                ..UNKNOWN_MODEL
            },
            |client| client.capabilities(model),
        );
        supports.images |= self.picture_models.contains(&model);
        supports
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
