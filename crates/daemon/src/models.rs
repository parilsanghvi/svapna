//! Which model each chat and each job uses (Claude C3 M, J): what config.toml names, what svapna kept, and which keys there are.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use svapna_dream::Models;
use svapna_judge::{DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, LIGHT_OFF, is_measured};
use svapna_protocol::{
    InvalidParamsReason, JobModel, JobModels, ModelJob, ModelsSetParams, ModelsSetResult,
};
use svapna_provider::claude::model::SONNET_MODEL;
use svapna_provider::{OFFERED_MODELS, Provider, ProviderId, Providers, provider_of, start_model};
use svapna_store::{
    ChatId, ChatMeta, Config, ConfigValue, DEFAULT_WAKE_MODEL, KeptDreams, KeptModels,
    SetConfigError, StartModel, Store, read_kept_models, write_kept_models,
};

use crate::chats::{ChatError, ChatHub, blocking, params_as};
use crate::conn::Shared;
use crate::dreams::DreamChoice;

/// The Claude model whose dreams passed the golden set, and the logic it passed with, as `build.rs` reads it from the recording (Claude C8 G5).
const DREAMED_ON_CLAUDE: Option<(&str, &str)> =
    include!(concat!(env!("OUT_DIR"), "/dreamed_on_claude.rs"));

/// Whether this svapna still dreams as it did when Claude passed.
fn has_dreamed_well() -> bool {
    DREAMED_ON_CLAUDE.is_some_and(|(model, logic)| {
        model == start_model(ProviderId::Claude) && logic == svapna_dream::logic()
    })
}

/// Test-only stand-ins for what this build lets Claude's models do.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModelSeams {
    /// The two checks; Auto's needs a measured model besides.
    pub checks_on_claude: Option<bool>,
    /// Dreams.
    pub dreams_on_claude: Option<bool>,
    /// Another strong model that counts as measured (J6).
    pub measured: Option<&'static str>,
}

/// A check that follows the provider of the chat it is for (J2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckJob {
    /// Auto's first check.
    First,
    /// Auto's strong check.
    Strong,
    /// The check at a task's end.
    End,
}

/// The names set in config.toml.
#[derive(Debug, Clone, Default)]
struct Named {
    wake: Option<String>,
    first: Option<String>,
    strong: Option<String>,
    end: Option<String>,
    dream: Option<String>,
    skeptic: Option<String>,
}

impl Named {
    fn of(config: &Config, providers: &Providers) -> Self {
        let role = |role| config.role_model(role).map(str::to_owned);
        // A name that can't do the check counts as unset; config.toml's warnings say so (A2 R3, O5 R3).
        let chats = |name: &String| name != LIGHT_OFF && providers.capabilities(name).chat;
        Self {
            wake: role("wake"),
            first: role("judgeLight"),
            strong: role("judgeStrong").filter(chats),
            end: role("completionJudge").filter(chats),
            dream: role("dream"),
            skeptic: role("dreamSkeptic"),
        }
    }
}

/// The one place that says which model does what now; asked anew each time (J1).
pub struct ModelBook {
    providers: Providers,
    seams: ModelSeams,
    named: Mutex<Named>,
    kept: Mutex<KeptModels>,
    /// Held while the user's pick is stored, so that the file, the records and what holds now agree on the last one.
    picking: Mutex<()>,
    /// The models that refused the setting that asks for notes (T2).
    without_notes: Mutex<HashSet<String>>,
}

impl ModelBook {
    /// Reads what svapna kept, and keeps it now if this is the first start that does (M2, J7). Blocking.
    pub fn open(
        store: &Store,
        config: &Config,
        providers: &Providers,
        seams: ModelSeams,
    ) -> Arc<Self> {
        Arc::new(Self {
            providers: providers.clone(),
            seams,
            named: Mutex::new(Named::of(config, providers)),
            kept: Mutex::new(kept(store, config)),
            picking: Mutex::default(),
            without_notes: Mutex::default(),
        })
    }

    fn named(&self) -> MutexGuard<'_, Named> {
        self.named.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn kept(&self) -> MutexGuard<'_, KeptModels> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Held over one pick of the user.
    pub fn picking(&self) -> MutexGuard<'_, ()> {
        self.picking.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes `model` the one new chats start on (Claude C4 S8); call it under [`Self::picking`]. Blocking.
    /// # Errors
    /// As for [`Store::set_config_values`]; new chats then keep theirs.
    pub fn start_chats_on(&self, store: &Store, model: &str) -> Result<(), SetConfigError> {
        let value = ConfigValue::String(model.to_owned());
        store.set_config_values(&[("models.wake", value)])?;
        self.named().wake = Some(model.to_owned());
        Ok(())
    }

    /// Gives a check the default model of `provider`, or none of its own (Claude C4 J1). Blocking.
    /// # Errors
    /// As for [`Store::set_config_values`]; the check then keeps its model.
    pub fn set_check(
        &self,
        store: &Store,
        job: CheckJob,
        provider: Option<ProviderId>,
    ) -> Result<(), SetConfigError> {
        let _picking = self.picking();
        let strong = provider.map(|provider| default_check(provider).to_owned());
        let value = |name: Option<&String>| {
            name.map_or(ConfigValue::Unset, |name| ConfigValue::String(name.clone()))
        };
        if job == CheckJob::End {
            store.set_config_values(&[("models.completionJudge", value(strong.as_ref()))])?;
            self.named().end = strong;
            return Ok(());
        }
        let first = provider.map(|provider| match provider {
            ProviderId::Gemini => DEFAULT_JUDGE_LIGHT.to_owned(),
            ProviderId::Claude => LIGHT_OFF.to_owned(),
        });
        store.set_config_values(&[
            ("models.judgeLight", value(first.as_ref())),
            ("models.judgeStrong", value(strong.as_ref())),
        ])?;
        let mut named = self.named();
        named.first = first;
        named.strong = strong;
        Ok(())
    }

    /// The model each job uses now, dreams under a yes to these providers (Claude C4 J5).
    pub fn jobs(&self, agreed: &[String]) -> JobModels {
        let check = |job, picked: Option<String>| {
            let on = |provider| self.for_check(job, provider).unwrap_or_default();
            JobModel {
                picked,
                on_gemini: on(ProviderId::Gemini),
                on_claude: on(ProviderId::Claude),
                offered: offered(default_check, |model| self.may_pick(job, model)),
            }
        };
        let named = self.named().clone();
        let dream = self.for_dreams(agreed).dream;
        JobModels {
            auto_checks: check(CheckJob::Strong, named.strong),
            end_check: check(CheckJob::End, named.end),
            dreams: JobModel {
                picked: Some(dream.clone()),
                on_gemini: dream.clone(),
                on_claude: dream,
                offered: offered(start_model, |model| self.may_dream(model)),
            },
            keys: self.providers.with_keys(),
        }
    }

    /// The model a chat was created on; `None` while it has none (M1, M2).
    pub fn first_of(&self, meta: &ChatMeta) -> Option<String> {
        match &meta.start_model {
            StartModel::Before => Some(self.kept().chats.clone()),
            StartModel::Open => None,
            StartModel::Named(name) => Some(name.clone()),
        }
    }

    /// The model a chat uses now (M3).
    pub fn of_chat(&self, meta: &ChatMeta, hub: &ChatHub) -> Option<String> {
        hub.changed_model(&meta.chat_id)
            .or_else(|| self.first_of(meta))
    }

    /// The model a chat was created on, when the menu doesn't have it (Claude C5 W2).
    pub fn unlisted_start(&self, meta: &ChatMeta) -> Option<String> {
        self.first_of(meta)
            .filter(|name| !OFFERED_MODELS.contains(&name.as_str()))
    }

    /// The model a new chat starts on; `None` without any key (M1). Blocking.
    pub fn for_new_chat(&self, store: &Store, hub: &ChatHub) -> Option<String> {
        let keys = self.providers.with_keys();
        let named = self.named().wake.clone();
        if !keys.is_empty() && named.is_some() {
            return named;
        }
        match keys[..] {
            [] => None,
            [only] => Some(start_model(only).to_owned()),
            _ => {
                let newest = self.of_newest_chat(store, hub);
                Some(newest.unwrap_or_else(|| DEFAULT_WAKE_MODEL.to_owned()))
            }
        }
    }

    fn of_newest_chat(&self, store: &Store, hub: &ChatHub) -> Option<String> {
        let chats = store.list_chats().unwrap_or_else(|error| {
            tracing::warn!(%error, "the chats could not be listed for a new chat's model");
            Vec::new()
        });
        let model = |chat: &ChatId| self.of_chat(&store.chat_meta(chat).ok()?, hub);
        chats.iter().rev().find_map(model)
    }

    /// Whether a model refused the setting that asks for notes, since the daemon started (T2).
    pub fn are_notes_refused(&self, model: &str) -> bool {
        self.without_notes().contains(model)
    }

    /// This model refused it.
    pub fn notes_refused(&self, model: &str) {
        self.without_notes().insert(model.to_owned());
    }

    fn without_notes(&self) -> MutexGuard<'_, HashSet<String>> {
        let refused = self.without_notes.lock();
        refused.unwrap_or_else(PoisonError::into_inner)
    }

    /// The model of a check in a chat on `chat`; `None` when it is off (J2 to J4).
    pub fn for_check(&self, job: CheckJob, chat: ProviderId) -> Option<String> {
        let named = self.named();
        let (named, on_gemini, on_claude) = match job {
            CheckJob::First => (&named.first, DEFAULT_JUDGE_LIGHT, None),
            CheckJob::Strong => (&named.strong, DEFAULT_JUDGE_STRONG, Some(SONNET_MODEL)),
            CheckJob::End => (&named.end, DEFAULT_JUDGE_STRONG, Some(SONNET_MODEL)),
        };
        if let Some(name) = named {
            let is_off = job == CheckJob::First && name == LIGHT_OFF;
            return (!is_off).then(|| name.clone());
        }
        let default = match chat {
            ProviderId::Gemini => Some(on_gemini),
            ProviderId::Claude => on_claude,
        };
        default.map(str::to_owned)
    }

    /// Whether this build lets `model` do a check (J5).
    pub fn may_check(&self, model: &str) -> bool {
        let on_claude = self.seams.checks_on_claude.unwrap_or(true);
        on_claude || provider_of(model) != ProviderId::Claude
    }

    /// Whether the menu offers `model` for a check: for Auto's only a measured one (Claude C6 M3).
    pub fn may_pick(&self, job: CheckJob, model: &str) -> bool {
        self.may_check(model) && (job == CheckJob::End || self.is_measured(model))
    }

    /// Whether `model` was measured as Auto's strong check (J6).
    pub fn is_measured(&self, model: &str) -> bool {
        is_measured(model) || self.seams.measured == Some(model)
    }

    /// Whether this build lets `model` dream (J5).
    pub fn may_dream(&self, model: &str) -> bool {
        let on_claude = self.seams.dreams_on_claude.unwrap_or_else(has_dreamed_well);
        on_claude || provider_of(model) != ProviderId::Claude
    }

    /// The models of a dream under a yes to these providers (J2, J3, J7).
    pub fn for_dreams(&self, agreed: &[String]) -> Models {
        let named = self.named().clone();
        let kept = self.kept().dreams.clone();
        let kept = kept.as_ref();
        let dream = named
            .dream
            .or_else(|| kept.map(|kept| kept.dream.clone()))
            .unwrap_or_else(|| start_model(self.dreams_on(agreed)).to_owned());
        let provider = provider_of(&dream);
        let of_same = |name: &String| provider_of(name) == provider;
        let kept_skeptic = kept.map(|kept| kept.skeptic.clone()).filter(of_same);
        let skeptic = named.skeptic.or(kept_skeptic);
        let skeptic = skeptic.unwrap_or_else(|| match provider {
            ProviderId::Gemini => {
                let strong = named.strong.filter(of_same);
                strong.unwrap_or_else(|| DEFAULT_JUDGE_STRONG.to_owned())
            }
            ProviderId::Claude => dream.clone(),
        });
        Models { dream, skeptic }
    }

    /// The provider last agreed to; before any yes, the only one with a key, or Gemini.
    fn dreams_on(&self, agreed: &[String]) -> ProviderId {
        let is_first =
            |provider: &ProviderId| agreed.first().is_some_and(|a| a == provider.as_str());
        if !agreed.is_empty() {
            let mut all = ProviderId::ALL.into_iter();
            return all.find(is_first).unwrap_or(ProviderId::Gemini);
        }
        match self.providers.with_keys()[..] {
            [only] => only,
            _ => ProviderId::Gemini,
        }
    }

    /// Takes a name the user chose for dreams, which config.toml already holds.
    pub fn name_dream(&self, name: &str) {
        self.named().dream = Some(name.to_owned());
    }

    /// Takes the model the user picked for dreams, for both sides, in place of what svapna kept (Claude C4 J1); config.toml already holds it. Blocking.
    pub fn pick_dream(&self, store: &Store, name: &str) {
        let mut named = self.named();
        named.dream = Some(name.to_owned());
        named.skeptic = None;
        drop(named);
        let mut kept = self.kept();
        if kept.dreams.take().is_some()
            && let Err(error) = write_kept_models(store.root(), &kept)
        {
            tracing::warn!(%error, "the earlier models of dreams couldn't be taken out");
        }
    }

    /// As [`Self::name_dream`], for the side that argues against.
    pub fn name_skeptic(&self, name: &str) {
        self.named().skeptic = Some(name.to_owned());
    }
}

/// The default model of `provider` for both checks (J3).
pub const fn default_check(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::Gemini => DEFAULT_JUDGE_STRONG,
        ProviderId::Claude => SONNET_MODEL,
    }
}

fn offered(default: fn(ProviderId) -> &'static str, may: impl Fn(&str) -> bool) -> Vec<String> {
    let models = ProviderId::ALL.into_iter().map(default);
    let models = models.filter(|model| may(model));
    models.map(str::to_owned).collect()
}

/// What the file says; made now when there is none, so that later changes of config.toml move no old chat and no agreed dream.
fn kept(store: &Store, config: &Config) -> KeptModels {
    match read_kept_models(store.root()) {
        Ok(Some(kept)) => kept,
        Ok(None) => {
            let kept = from_before(config);
            if let Err(error) = write_kept_models(store.root(), &kept) {
                tracing::warn!(%error, "the models of earlier chats couldn't be kept");
            }
            kept
        }
        Err(error) => {
            tracing::warn!(%error, "the kept models can't be read, so earlier chats use the default");
            KeptModels {
                chats: DEFAULT_WAKE_MODEL.to_owned(),
                dreams: None,
            }
        }
    }
}

/// The models of the version before: a Claude name picked nothing then (M2, J7).
fn from_before(config: &Config) -> KeptModels {
    let on_gemini = |name: &&str| provider_of(name) == ProviderId::Gemini;
    let or_default = |name: Option<&str>, default: &str| name.unwrap_or(default).to_owned();
    let wake = Some(config.wake_model()).filter(on_gemini);
    let dreams = (!config.dreams().agreed.is_empty()).then(|| {
        let strong = config.role_model("judgeStrong").filter(on_gemini);
        KeptDreams {
            dream: or_default(config.role_model("dream").or(wake), DEFAULT_WAKE_MODEL),
            skeptic: or_default(
                config.role_model("dreamSkeptic").or(strong),
                DEFAULT_JUDGE_STRONG,
            ),
        }
    });
    KeptModels {
        chats: or_default(wake, DEFAULT_WAKE_MODEL),
        dreams,
    }
}

/// `models.set` (Claude C4 J1): holds from the job's next check or question on, or changes nothing.
pub async fn set(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let object = params.and_then(Value::as_object);
    let object = object.filter(|given| given.contains_key("model"));
    let Some(Value::String(name)) = object.and_then(|given| given.get("job")) else {
        return Err(ChatError::InvalidParams);
    };
    if serde_json::from_value::<ModelJob>(json!(name)).is_err() {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownJob));
    }
    let ModelsSetParams { job, model } = params_as(params)?;
    let models = &shared.models;
    let default = match job {
        ModelJob::Dreams => start_model,
        ModelJob::AutoChecks | ModelJob::EndCheck => default_check,
    };
    let provider = model.as_deref().map(provider_of);
    let is_default = model.as_deref() == provider.map(default);
    if !is_default || (job == ModelJob::Dreams && model.is_none()) {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownModel));
    }
    let may = |model: &str| match job {
        ModelJob::Dreams => models.may_dream(model),
        ModelJob::AutoChecks => models.may_pick(CheckJob::Strong, model),
        ModelJob::EndCheck => models.may_pick(CheckJob::End, model),
    };
    if !model.as_deref().is_none_or(may) {
        return Err(ChatError::Reason(InvalidParamsReason::NotReleased));
    }
    let shared = Arc::clone(shared);
    let stored = blocking(move || {
        let check = match (job, model) {
            (ModelJob::Dreams, Some(model)) if !shared.dreams.is_agreed_to(&model) => {
                return Err(ChatError::Reason(InvalidParamsReason::NeedsYes));
            }
            (ModelJob::Dreams, model) => {
                let picked = model.map(DreamChoice::Picked);
                return Ok(shared.dreams.choose(picked.as_slice()).map(|_| ()));
            }
            (ModelJob::AutoChecks, _) => CheckJob::Strong,
            (ModelJob::EndCheck, _) => CheckJob::End,
        };
        let stored = shared.models.set_check(&shared.store, check, provider);
        if stored.is_ok() {
            shared.dreams.tell_models();
        }
        Ok(stored)
    });
    stored.await??.map_err(|error| {
        tracing::warn!(%error, "a job's model couldn't be stored");
        ChatError::Internal
    })?;
    serde_json::to_value(ModelsSetResult {}).map_err(|_| ChatError::Internal)
}
