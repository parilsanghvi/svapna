//! `propose_plan { plan }` (b7 PL1): ends the run in Plan mode; the loop stores the plan, never the tool runner.

use serde::Deserialize;
use serde_json::{Map, Value};

/// The longest plan, in characters.
pub const MAX_PLAN_CHARS: usize = 20_000;

/// The arguments of `propose_plan`; its limits are checked apart, so that a wrong length fails this call alone (PL2).
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "Only in Plan mode: shows the user your plan and ends your turn. Nothing else of the same turn runs. The user then accepts the plan or writes what should be different."
)]
pub struct ProposePlanArgs {
    /// The whole plan in Markdown, 1 to 20,000 characters: what you will change and where, in which order, and how you will check it. Say what you are not sure of.
    pub plan: String,
}

/// The plan's text.
/// # Errors
/// What the model gets back for an empty or too long one.
pub fn plan_text(args: &Map<String, Value>) -> Result<&str, String> {
    let plan = args.get("plan").and_then(Value::as_str).unwrap_or_default();
    if plan.trim().is_empty() {
        return Err("The plan is empty. Call propose_plan again with the whole plan.".to_owned());
    }
    let length = plan.chars().count();
    if length > MAX_PLAN_CHARS {
        return Err(format!(
            "The plan has {length} characters, and {MAX_PLAN_CHARS} is the most. Call propose_plan again with a shorter one."
        ));
    }
    Ok(plan)
}
