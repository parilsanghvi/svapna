//! Which thinking level a request of a chat is sent with (TH4, TH7, b5 TL1).

use crate::claude;
use crate::gemini;
use crate::providers::{OFFERED_MODELS, provider_of};
use crate::types::ModelCapabilities;
use svapna_protocol::{ModelThinking, ProviderId};

/// Every level svapna knows, lowest first.
const ORDER: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

fn capabilities(model: &str) -> ModelCapabilities {
    match provider_of(model) {
        ProviderId::Gemini => gemini::model::capabilities(model),
        ProviderId::Claude => claude::model::capabilities(model),
    }
}

/// The level of `model`'s next request in a chat where the user picked `pick`: the pick, else the highest level below it, else the model's default; `None` when it has no levels.
#[must_use]
pub fn level_of(model: &str, pick: Option<&str>) -> Option<&'static str> {
    let can = capabilities(model);
    let place = |level: &str| ORDER.iter().position(|known| *known == level);
    let picked = pick.and_then(place);
    let fits = |level: &&&'static str| place(level).is_some_and(|at| Some(at) <= picked);
    let highest = can.thinking_levels.iter().rev().find(fits);
    highest.copied().or(can.default_thinking_level)
}

/// Whether `model` has this level.
#[must_use]
pub fn has_level(model: &str, level: &str) -> bool {
    capabilities(model).thinking_levels.contains(&level)
}

/// The levels of the offered models and of `others`, each once; a model without levels is left out.
#[must_use]
pub fn thinking_of<'a>(others: impl IntoIterator<Item = &'a str>) -> Vec<ModelThinking> {
    let mut out: Vec<ModelThinking> = Vec::new();
    for model in OFFERED_MODELS.into_iter().chain(others) {
        let can = capabilities(model);
        let Some(default) = can.default_thinking_level else {
            continue;
        };
        if out.iter().any(|known| known.model == model) {
            continue;
        }
        out.push(ModelThinking {
            model: model.to_owned(),
            levels: can
                .thinking_levels
                .iter()
                .map(|l| (*l).to_owned())
                .collect(),
            default_level: default.to_owned(),
        });
    }
    out
}
