//! What the user decides about dreams: the card's answer and the settings, in `config.toml` and at once in the daemon (V2.5 D10a CO).

use std::time::SystemTime;

use serde_json::{Map, Value};
use svapna_dream::price::{PRICES, Tokens};
use svapna_dream::{Models, Role as DreamRole};
use svapna_protocol::{
    DreamConsentParams, DreamConsentResult, DreamModels, DreamPrice, DreamRefusal,
    DreamSetSettingsResult, DreamSettingsResult, JobModels, method,
};
use svapna_provider::{ProviderId, provider_of, start_model};
use svapna_store::{
    ConfigValue, NIGHTLY_TOKENS_RANGE, SetConfigError, Store, is_valid_model_name, rfc3339_utc,
};

use super::{Board, Dreams, Known, locked};
use crate::chats::notification_line;
use crate::memory::{Call, Refusal};

/// What a usual night uses (D10b CS3).
const USUAL_TOKENS: u64 = 80_000;

/// The most providers a yes may name.
const MAX_PROVIDERS: usize = 16;

/// What the user can change about dreams (O5, D10a CO3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DreamChoice {
    /// They may work, and send chats to these providers.
    Yes(Vec<String>),
    /// They may not.
    No,
    /// Whether svapna may keep the PC awake for them.
    KeepAwake(bool),
    /// The most tokens a night may use.
    NightlyTokens(u64),
    /// The model that reads and writes.
    DreamModel(String),
    /// The model that argues against.
    SkepticModel(String),
    /// The model of both, picked in the menu (Claude C4 J1).
    Picked(String),
}

impl DreamChoice {
    /// The keys it sets when made at `now`.
    fn values(&self, now: SystemTime) -> Vec<(&'static str, ConfigValue)> {
        match self {
            Self::Yes(providers) => vec![
                ("dreams.agreed", ConfigValue::Strings(providers.clone())),
                ("dreams.agreed_at", ConfigValue::String(rfc3339_utc(now))),
                ("dreams.enabled", ConfigValue::Bool(true)),
            ],
            Self::No => vec![("dreams.enabled", ConfigValue::Bool(false))],
            Self::KeepAwake(on) => vec![("dreams.keep_awake", ConfigValue::Bool(*on))],
            Self::NightlyTokens(tokens) => {
                let tokens = i64::try_from(*tokens).unwrap_or(i64::MAX);
                vec![("dreams.nightly_tokens", ConfigValue::Integer(tokens))]
            }
            Self::DreamModel(name) => {
                vec![("models.dream", ConfigValue::String(name.clone()))]
            }
            Self::SkepticModel(name) => {
                vec![("models.dreamSkeptic", ConfigValue::String(name.clone()))]
            }
            Self::Picked(name) => vec![
                ("models.dream", ConfigValue::String(name.clone())),
                ("models.dreamSkeptic", ConfigValue::Unset),
            ],
        }
    }

    /// Whether it holds even when it can't be stored: it only takes something away.
    const fn is_less(&self) -> bool {
        matches!(self, Self::No | Self::KeepAwake(false))
    }

    fn hold(&self, known: &mut Known, board: &Board, now: SystemTime) {
        let models = &board.models;
        let settings = &mut known.settings;
        match self {
            Self::Yes(providers) => {
                settings.enabled = Some(true);
                settings.agreed.clone_from(providers);
                settings.agreed_at = Some(now);
            }
            Self::No => {
                settings.enabled = Some(false);
                known.wish = false;
            }
            Self::KeepAwake(on) => settings.keep_awake = *on,
            Self::NightlyTokens(tokens) => settings.nightly_tokens = *tokens,
            Self::DreamModel(name) => models.name_dream(name),
            Self::SkepticModel(name) => models.name_skeptic(name),
            Self::Picked(name) => models.pick_dream(&board.store, name),
        }
    }
}

impl Dreams {
    /// Makes the user's choices hold at once and stores them with one write: a no and the wish to sleep hold even when they can't be stored, anything else only once it is (O5, D10a CO1). Tells every window of a change. Blocking.
    /// # Errors
    /// Fails if `config.toml` can't be written.
    pub fn choose(&self, choices: &[DreamChoice]) -> Result<bool, SetConfigError> {
        let board = &self.board;
        let set = |known: &Known| (known.settings.clone(), board.models(known));
        let before = set(&board.known());
        let now = board.wall().now();
        let less = || {
            let mut less = choices.iter().filter(|choice| choice.is_less()).peekable();
            if less.peek().is_some() {
                let hold = |known: &mut Known, _| {
                    less.for_each(|choice| choice.hold(known, board, now));
                };
                board.write(hold);
            }
        };
        less();
        let one = locked(&self.choosing);
        less();
        let values: Vec<_> = choices.iter().flat_map(|one| one.values(now)).collect();
        let stored = board.store.set_config_values(&values);
        // A trial goes by its own file, and only stops for what is set in the app.
        if stored.is_ok() && !board.is_trial {
            board.write(|known, _| {
                let choices = choices.iter();
                choices.for_each(|choice| choice.hold(known, board, now));
            });
        }
        board.at_login();
        let is_changed = set(&board.known()) != before;
        drop(one);
        if is_changed {
            board.tell_changed();
            self.tell_models();
        }
        stored.map(|()| is_changed)
    }

    /// Whether the card is shown as soon as this provider has a key (CO1, Claude C3 J2).
    pub fn may_ask_on(&self, provider: ProviderId) -> bool {
        self.board.may_ask() && provider_of(&self.board.dream_model()) == provider
    }

    /// The model each job uses now (Claude C4 J5). Blocking.
    pub fn job_models(&self) -> JobModels {
        let agreed = self.board.known().settings.agreed.clone();
        self.board.models.jobs(&agreed)
    }

    /// `models.changed` to every window (Claude C4 J5). Blocking.
    pub fn tell_models(&self) {
        let name = method::MODELS_CHANGED;
        let line = notification_line(name, serde_json::to_value(self.job_models()).ok());
        self.board.chats.broadcast(name, name, &line);
    }

    /// Whether the user's yes names the provider of `model` (Claude C4 J1).
    pub fn is_agreed_to(&self, model: &str) -> bool {
        let provider = (self.board.provider_of)(model);
        self.board.known().settings.agreed.contains(&provider)
    }

    /// Tells every window that the question is there now.
    pub fn asks(&self) {
        self.board.tell_changed();
    }
}

impl Board {
    fn may_ask(&self) -> bool {
        let known = self.known();
        let is_open = match known.settings.enabled {
            None => true,
            Some(true) => !self.is_agreed_to_all(&known),
            Some(false) => false,
        };
        self.switched_on && is_open && self.is_ready(&known)
    }

    /// The providers of the models in use, each once.
    fn providers(&self, models: &Models) -> Vec<String> {
        let mut names = vec![(self.provider_of)(&models.dream)];
        let skeptic = (self.provider_of)(&models.skeptic);
        if !names.contains(&skeptic) {
            names.push(skeptic);
        }
        names
    }
}

/// `dream.settings` (CO3).
pub(super) fn settings(call: &Call) -> DreamSettingsResult {
    let shared = &call.shared;
    let board = &shared.dreams.board;
    let ask = board.may_ask() && has_key(call);
    let known = board.known();
    let settings = known.settings.clone();
    let models = board.models(&known);
    drop(known);
    DreamSettingsResult {
        enabled: settings.enabled,
        ask,
        nightly_tokens: settings.nightly_tokens,
        usual_tokens: USUAL_TOKENS,
        keep_awake: settings.keep_awake,
        providers: board.providers(&models),
        models: DreamModels {
            dream: models.dream,
            dream_skeptic: models.skeptic,
        },
        agreed: settings.agreed,
        prices: prices(&shared.store),
    }
}

/// The prices svapna knows, with a usual night from the user's own ones (Claude C8 P5, P6).
fn prices(store: &Store) -> Vec<DreamPrice> {
    let rows = store.meter_rows().unwrap_or_else(|error| {
        tracing::warn!(%error, "what earlier dreams used could not be read");
        Vec::new()
    });
    let of_dreams = [DreamRole::Dream, DreamRole::Skeptic].map(DreamRole::as_str);
    let nights = |provider: ProviderId| {
        let mut nights: Vec<(&str, Vec<Tokens>)> = Vec::new();
        let own = rows.iter().filter(|row| {
            of_dreams.contains(&row.role.as_str()) && row.provider == provider.as_str()
        });
        for row in own {
            let call = Tokens {
                input: row.input_tokens.unwrap_or(0),
                output: row.output_tokens.unwrap_or(0),
                is_flex: row.tier.as_deref() == Some("flex"),
            };
            match nights.iter_mut().find(|(run, _)| *run == row.owner) {
                Some((_, calls)) => calls.push(call),
                None => nights.push((&row.owner, vec![call])),
            }
        }
        nights
            .into_iter()
            .map(|(_, calls)| calls)
            // One that got no answer at all says nothing of what a night costs.
            .filter(|calls| calls.iter().any(|call| call.output > 0))
            .collect::<Vec<_>>()
    };
    let price = |price: &svapna_dream::price::Price| {
        let [usual_low, usual_high] = price.usual_night(&nights(provider_of(price.model)));
        DreamPrice {
            model: price.model.to_owned(),
            usual_low,
            usual_high,
            output: price.output,
            as_of: price.as_of.to_owned(),
        }
    };
    PRICES.iter().map(price).collect()
}

/// Whether the provider that dreams would ask first has a key (Claude C3 J2).
fn has_key(call: &Call) -> bool {
    let shared = &call.shared;
    let provider = provider_of(&shared.dreams.board.dream_model());
    match shared.services.provider.key(provider) {
        Ok(key) => key.is_some(),
        Err(error) => {
            tracing::warn!(%error, "the provider key store could not be read");
            false
        }
    }
}

/// `dream.consent` (CO1, CO2, CO4).
pub(super) fn consent(
    call: &Call,
    params: DreamConsentParams,
) -> Result<DreamConsentResult, Refusal> {
    let mut providers = params.providers;
    let is_named = !providers.is_empty() && providers.len() <= MAX_PROVIDERS;
    if params.enabled && !(is_named && providers.iter().all(|name| is_valid_model_name(name))) {
        return Err(Refusal::InvalidParams);
    }
    let keep_awake = DreamChoice::KeepAwake(params.keep_awake);
    if !params.enabled {
        store(call, &[DreamChoice::No, keep_awake])?;
        return Ok(DreamConsentResult {});
    }
    let board = &call.shared.dreams.board;
    let may_be_picked = |model: &String| {
        let is_offered = *model == start_model(provider_of(model)) && board.models.may_dream(model);
        is_offered && providers.contains(&(board.provider_of)(model))
    };
    if !params.model.iter().all(may_be_picked) {
        return Err(Refusal::dream(DreamRefusal::BadSetting, |data| {
            data.key = Some("model".to_owned());
        }));
    }
    // An earlier yes to another provider stays one, after the newest (Claude C8 P1).
    let settings = board.known().settings.clone();
    if settings.enabled == Some(true) {
        let earlier = settings.agreed.into_iter();
        let earlier: Vec<_> = earlier.filter(|name| !providers.contains(name)).collect();
        providers.extend(earlier);
        providers.truncate(MAX_PROVIDERS);
    }
    let mut choices = vec![DreamChoice::Yes(providers), keep_awake];
    choices.extend(params.model.map(DreamChoice::Picked));
    store(call, &choices)?;
    Ok(DreamConsentResult {})
}

/// `dream.setSettings` (CO3 to CO5): every value is looked at before one is stored.
pub(super) fn set_settings(
    call: &Call,
    params: &Map<String, Value>,
) -> Result<DreamSetSettingsResult, Refusal> {
    if params.get("enabled") == Some(&Value::Bool(true)) {
        return Err(DreamRefusal::NeedsConsent.into());
    }
    let mut choices = Vec::new();
    for (key, value) in params {
        let bad = || {
            Refusal::dream(DreamRefusal::BadSetting, |data| {
                data.key = Some(key.clone());
            })
        };
        match key.as_str() {
            "enabled" if value.is_boolean() => choices.push(DreamChoice::No),
            "keepAwake" => {
                let on = value.as_bool().ok_or_else(bad)?;
                choices.push(DreamChoice::KeepAwake(on));
            }
            "nightlyTokens" => {
                let tokens = value.as_i64();
                let tokens = tokens.filter(|tokens| NIGHTLY_TOKENS_RANGE.contains(tokens));
                let tokens = tokens.and_then(|tokens| u64::try_from(tokens).ok());
                choices.push(DreamChoice::NightlyTokens(tokens.ok_or_else(bad)?));
            }
            "models" => {
                let models = value.as_object().ok_or_else(bad)?;
                for (role, name) in models {
                    choices.push(model(call, role, name)?);
                }
            }
            _ => return Err(bad()),
        }
    }
    if !choices.is_empty() {
        store(call, &choices)?;
    }
    Ok(DreamSetSettingsResult {})
}

/// A model of a provider the user has said yes to, or of one in use while they haven't answered (CO5).
fn model(call: &Call, role: &str, name: &Value) -> Result<DreamChoice, Refusal> {
    let bad = || {
        Refusal::dream(DreamRefusal::BadSetting, |data| {
            data.key = Some(format!("models.{role}"));
        })
    };
    let name = name.as_str().filter(|name| is_valid_model_name(name));
    let name = name.ok_or_else(bad)?.to_owned();
    let choice = match role {
        "dream" => DreamChoice::DreamModel(name.clone()),
        "dreamSkeptic" => DreamChoice::SkepticModel(name.clone()),
        _ => return Err(bad()),
    };
    let board = &call.shared.dreams.board;
    let provider = (board.provider_of)(&name);
    let known = board.known();
    let is_known = if known.settings.agreed.is_empty() {
        board.providers(&board.models(&known)).contains(&provider)
    } else {
        known.settings.agreed.contains(&provider)
    };
    drop(known);
    if is_known {
        return Ok(choice);
    }
    Err(Refusal::dream(DreamRefusal::OtherProvider, |data| {
        data.provider = Some(provider);
    }))
}

fn store(call: &Call, choices: &[DreamChoice]) -> Result<(), Refusal> {
    call.connected()?;
    let stored = call.shared.dreams.choose(choices);
    stored.map(|_| ()).map_err(|error| {
        tracing::warn!(%error, "a choice about dreams couldn't be stored");
        Refusal::Internal
    })
}
