//! The provider between the judge and Gemini: plays one stage at a time, sets the thinking level and Flex, and counts what each call cost.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use svapna_provider::clock::BoxFuture;
use svapna_provider::transport::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, EventStream, ModelCapabilities, Provider,
    ProviderError, UsageHandle,
};
use svapna_store::{Looked, Pass};

/// Which stage may reach the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Play {
    /// The light stage; the strong one fails at once, unsent.
    Light,
    /// The strong stage; the light one says not sure at once, unsent.
    Strong,
}

/// How long a Flex call may wait in Google's queue.
const FLEX_DEADLINE: Duration = Duration::from_mins(15);

/// A provider that plays one stage of the judge.
pub struct Gate {
    /// The real provider, or a fake one in tests.
    pub inner: Arc<dyn Provider>,
    /// The stage to play.
    pub play: Play,
    /// A thinking level in place of the judge's own.
    pub level: Option<String>,
    /// Whether strong calls go on Flex, whose queue outlasts the judge's deadline.
    pub flex: bool,
}

impl Provider for Gate {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.inner.capabilities(model)
    }

    fn call(&self, mut request: CallRequest, pass: Pass) -> Call {
        if self.play == Play::Light {
            // A stream that ends at once: the judge reads it as a call that never answered.
            let (_, events) = tokio::sync::mpsc::unbounded_channel();
            return Call {
                events: EventStream::new(events, Box::pin(std::future::ready(()))),
                usage: UsageHandle::new(),
            };
        }
        if let Some(level) = &self.level {
            request.thinking_level = Some(level.clone());
        }
        if self.flex {
            request.deadline = Some(FLEX_DEADLINE);
        }
        self.inner.call(request, pass)
    }

    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        if self.play == Play::Strong {
            return Decide {
                future: Box::pin(std::future::ready(Err(ProviderError::Transient))),
                usage: UsageHandle::new(),
            };
        }
        self.inner.decide(request, pass)
    }

    fn count(&self, request: CallRequest, looked: &Looked) -> Counted {
        self.inner.count(request, looked)
    }
}

/// The response header that names the tier Google served and bills.
const TIER_HEADER: &str = "x-gemini-service-tier";

/// Adds Flex's `service_tier` to every generate request, and notes in the flag an answer Google didn't mark as Flex; decide calls have no Flex.
pub struct FlexTransport<T>(pub T, pub Arc<AtomicBool>);

impl<T: Transport> Transport for FlexTransport<T> {
    fn send(
        &self,
        mut request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let generate = request.path.contains("enerateContent");
        if generate
            && let Ok(serde_json::Value::Object(mut body)) = serde_json::from_slice(&request.body)
        {
            body.insert("service_tier".to_owned(), "flex".into());
            request.body = serde_json::Value::Object(body).to_string().into_bytes();
        }
        let sent = self.0.send(request);
        let off_flex = Arc::clone(&self.1);
        Box::pin(async move {
            let response = sent.await?;
            let flex = response
                .header(TIER_HEADER)
                .is_some_and(|t| t.eq_ignore_ascii_case("flex"));
            if generate && response.status == 200 && !flex {
                off_flex.store(true, Ordering::SeqCst);
            }
            Ok(response)
        })
    }
}
