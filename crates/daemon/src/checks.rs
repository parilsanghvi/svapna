//! Auto's judge and the end check of one chat, with the models they have at the moment they are asked (Claude C3 J1 to J6).

use std::sync::Arc;

use svapna_agent::auto::{AutoJudge, BoxFuture};
use svapna_agent::gate::EndCheck;
use svapna_judge::{
    ClassTable, CompletionJudge, DEFAULT_JUDGE_STRONG, FailureCause, Judge, JudgeInput,
    JudgeOutcome, JudgePair, MeterHandle, Method,
};
use svapna_provider::{Clock, Provider, ProviderId, Providers, provider_of};
use svapna_store::{ChatId, Store};

use crate::chats::ChatHub;
use crate::conn::Shared;
use crate::models::{CheckJob, ModelBook};

/// The checks of one chat.
#[derive(Clone)]
pub struct ChatChecks {
    models: Arc<ModelBook>,
    store: Arc<Store>,
    chats: Arc<ChatHub>,
    provider: Providers,
    clock: Arc<dyn Clock>,
    chat: ChatId,
}

impl ChatChecks {
    pub fn new(shared: &Shared, chat: &ChatId) -> Self {
        Self {
            models: Arc::clone(&shared.models),
            store: Arc::clone(&shared.store),
            chats: Arc::clone(&shared.chats),
            provider: shared.services.provider.clone(),
            clock: Arc::clone(&shared.services.clock),
            chat: chat.clone(),
        }
    }

    /// The model of a check now; `None` when it is off.
    fn model(&self, job: CheckJob) -> Option<String> {
        let model = match self.store.chat_meta(&self.chat) {
            Ok(meta) => self.models.of_chat(&meta, &self.chats),
            Err(error) => {
                tracing::warn!(chat = %self.chat, %error, "the chat's model could not be read for a check");
                None
            }
        };
        let provider = model.as_deref().map_or(ProviderId::Gemini, provider_of);
        self.models.for_check(job, provider)
    }

    /// The first check, when this build allows it and it is one that counts.
    fn first(&self) -> Option<String> {
        self.model(CheckJob::First)
            .filter(|model| self.models.may_check(model))
    }

    fn strong(&self) -> String {
        let model = self.model(CheckJob::Strong);
        model.unwrap_or_else(|| DEFAULT_JUDGE_STRONG.to_owned())
    }

    /// The two stages as they may run now, or why neither may (J5, J6).
    fn pair(&self) -> Result<JudgePair, FailureCause> {
        let strong = self.strong();
        if !self.models.may_check(&strong) {
            return Err(FailureCause::NotReady);
        }
        let light = self.first();
        let needs_light = !self.models.is_measured(&strong);
        let decides = |model: &String| self.provider.capabilities(model).decide;
        if needs_light && !light.as_ref().is_some_and(decides) {
            return Err(FailureCause::NotMeasured);
        }
        Ok(JudgePair {
            light,
            strong,
            needs_light,
        })
    }
}

impl AutoJudge for ChatChecks {
    fn judge<'a>(
        &'a self,
        input: &'a JudgeInput,
        meter: &'a MeterHandle,
    ) -> BoxFuture<'a, JudgeOutcome> {
        Box::pin(async move {
            match self.pair() {
                Ok(pair) => {
                    let provider = Arc::new(self.provider.clone());
                    let judge = Judge::of(pair, provider, Arc::clone(&self.clock));
                    judge.judge(input, meter).await
                }
                Err(cause) => JudgeOutcome::not_run(Method::Decide, cause),
            }
        })
    }

    fn class_table(&self) -> &ClassTable {
        ClassTable::shipped()
    }

    fn strong_model(&self) -> Option<String> {
        Some(self.strong())
    }

    fn asks_claude(&self) -> bool {
        self.pair().is_ok_and(|pair| {
            let mut models = pair.light.iter().chain([&pair.strong]);
            models.any(|model| provider_of(model) == ProviderId::Claude)
        })
    }
}

impl EndCheck for ChatChecks {
    fn now(&self) -> CompletionJudge {
        let model = self.model(CheckJob::End);
        let model = model.unwrap_or_else(|| DEFAULT_JUDGE_STRONG.to_owned());
        let is_ready = self.models.may_check(&model);
        let provider = Arc::new(self.provider.clone());
        CompletionJudge::of(model, is_ready, provider, Arc::clone(&self.clock))
    }
}
