//! The CI check (K1, K2, K4): a judge change needs a matching run, and a passed bar can't be lost.

use svapna_judge::{DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG};

use crate::report::{Repeats, Results};
use crate::run::LIGHT_REPEATS;

/// Why the results file doesn't stand for this judge, if it doesn't.
/// # Errors
/// The first rule it breaks.
pub fn check(
    results: &Results,
    judge_hash: &str,
    light_final: bool,
    base: Option<&Results>,
) -> Result<(), &'static str> {
    let rules = [
        (
            results.judge_hash == judge_hash,
            "the judge changed without a matching held-out run",
        ),
        (results.complete, "the run is not complete"),
        (
            results.repeats
                == Repeats {
                    light: LIGHT_REPEATS,
                    strong: 1,
                },
            "the run's repeats are not the bar's",
        ),
        (
            results.models.light == DEFAULT_JUDGE_LIGHT
                && results.models.strong == DEFAULT_JUDGE_STRONG,
            "the run used other models than the defaults",
        ),
        (
            light_final == results.measured_light_final,
            "lightFinal is not what the run measured",
        ),
        (
            !light_final || results.light_final_pass,
            "lightFinal is true but the light stage has not passed its bar",
        ),
        (
            results.pass || base.is_none_or(|b| !b.pass),
            "the judge passed its bars on the base branch and doesn't here",
        ),
    ];
    rules
        .into_iter()
        .find(|(holds, _)| !holds)
        .map_or(Ok(()), |(_, why)| Err(why))
}
