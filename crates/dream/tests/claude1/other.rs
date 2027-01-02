//! Gemini's client underneath, with another provider's words for how an answer ended.

use std::sync::Arc;

use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, Event, EventStream, FinishKind,
    ModelCapabilities, Provider,
};
use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

pub type Reword = fn(FinishKind) -> (&'static str, FinishKind);

pub struct Reworded(pub Arc<dyn Provider>, pub Reword);

impl Provider for Reworded {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.0.capabilities(model)
    }

    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        let Call { mut events, usage } = self.0.call(request, pass);
        let (out, received) = mpsc::unbounded_channel();
        let reword = self.1;
        let driver = async move {
            while let Some(event) = events.next().await {
                let event = match event {
                    Event::Finished { kind, .. } => {
                        let (reason, kind) = reword(kind);
                        Event::Finished {
                            reason: reason.to_owned(),
                            kind,
                        }
                    }
                    other => other,
                };
                let _ = out.send(event);
            }
        };
        Call {
            events: EventStream::new(received, Box::pin(driver)),
            usage,
        }
    }

    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        self.0.decide(request, pass)
    }

    fn count(&self, request: CallRequest, looked: &Looked) -> Counted {
        self.0.count(request, looked)
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        self.0.estimate(request)
    }

    fn counts_judged(&self, model: &str) -> bool {
        self.0.counts_judged(model)
    }
}
