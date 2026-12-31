//! Which model each chat and each job uses (Claude C3 M, J): what config.toml names, what svapna kept, and which keys there are.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use svapna_dream::Models;
use svapna_judge::{DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, LIGHT_OFF, is_measured};
use svapna_provider::claude::model::SONNET_MODEL;
use svapna_provider::{OFFERED_MODELS, Provider, ProviderId, Providers, provider_of, start_model};
use svapna_store::{
    ChatId, ChatMeta, Config, DEFAULT_WAKE_MODEL, KeptDreams, KeptModels, StartModel, Store,
    read_kept_models, write_kept_models,
};

use crate::chats::ChatHub;

/// Whether Claude's models may do the two checks; the package that measures them makes it true (J5).
const CHECKS_ON_CLAUDE: bool = false;

/// Whether they may do dreams; the package that judges their dreams makes it true (J5).
const DREAMS_ON_CLAUDE: bool = false;

/// Test-only stand-ins for what this build lets Claude's models do.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModelSeams {
    /// The two checks.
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
    kept: KeptModels,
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
            kept: kept(store, config),
            without_notes: Mutex::default(),
        })
    }

    fn named(&self) -> MutexGuard<'_, Named> {
        self.named.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The model a chat was created on; `None` while it has none (M1, M2).
    pub fn first_of(&self, meta: &ChatMeta) -> Option<String> {
        match &meta.start_model {
            StartModel::Before => Some(self.kept.chats.clone()),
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
        let on_claude = self.seams.checks_on_claude.unwrap_or(CHECKS_ON_CLAUDE);
        on_claude || provider_of(model) != ProviderId::Claude
    }

    /// Whether `model` was measured as Auto's strong check (J6).
    pub fn is_measured(&self, model: &str) -> bool {
        is_measured(model) || self.seams.measured == Some(model)
    }

    /// Whether this build lets `model` dream (J5).
    pub fn may_dream(&self, model: &str) -> bool {
        let on_claude = self.seams.dreams_on_claude.unwrap_or(DREAMS_ON_CLAUDE);
        on_claude || provider_of(model) != ProviderId::Claude
    }

    /// The models of a dream under a yes to these providers (J2, J3, J7).
    pub fn for_dreams(&self, agreed: &[String]) -> Models {
        let named = self.named().clone();
        let kept = self.kept.dreams.as_ref();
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

    /// As [`Self::name_dream`], for the side that argues against.
    pub fn name_skeptic(&self, name: &str) {
        self.named().skeptic = Some(name.to_owned());
    }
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
