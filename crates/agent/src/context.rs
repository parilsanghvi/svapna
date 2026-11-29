//! The context of each model call (P1.4 C1, C4, C5, G9, H9, H10, H12).
//!
//! The system instruction is the system prompt, then the three slots (root
//! profile, pending list, project config) as labelled sections, each left
//! out when empty; all three are empty in this package. The conversation
//! is the task history. Each part's size is estimated as P1.3 V12 does
//! (UTF-8 bytes ÷ 3, rounded up) over exactly what is sent for it; a part
//! over its budget stops the run with `contextLimit` before the call.

use svapna_provider::CallRequest;
use svapna_provider::gemini::estimate_tokens;
use svapna_provider::gemini::request::request_body;
use svapna_store::ContextBudgets;

/// Tokens kept free for the answer when the model's context size is known
/// (C4).
pub const ANSWER_RESERVE_TOKENS: u64 = 8_000;

/// The three slots (C1). Empty in this package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slots {
    /// The root profile.
    pub root_profile: String,
    /// The pending list.
    pub pending_list: String,
    /// The project config summary.
    pub project_config: String,
}

impl Slots {
    fn labelled(&self) -> [(&'static str, &str); 3] {
        [
            ("Root profile", self.root_profile.as_str()),
            ("Pending list", self.pending_list.as_str()),
            ("Project config", self.project_config.as_str()),
        ]
    }
}

/// The system instruction: the prompt text (trailing whitespace trimmed,
/// H12), then each non-empty slot as a labelled section, in C1's order.
#[must_use]
pub fn system_instruction(prompt: &str, slots: &Slots) -> String {
    let mut out = prompt.trim_end().to_owned();
    for (label, text) in slots.labelled() {
        if !text.is_empty() {
            out.push_str("\n\n## ");
            out.push_str(label);
            out.push_str("\n\n");
            out.push_str(text);
        }
    }
    out
}

/// The estimate of a text part (V12).
#[must_use]
pub fn estimate_text(text: &str) -> u64 {
    estimate_tokens(text.len())
}

/// The estimate of a request's history: its JSON `contents` exactly as
/// serialised (H9).
#[must_use]
pub fn estimate_history(request: &CallRequest) -> u64 {
    let body = request_body(request);
    let len = body
        .get("contents")
        .and_then(|c| serde_json::to_vec(c).ok())
        .map_or(0, |b| b.len());
    estimate_tokens(len)
}

/// Which part is over its budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverBudget {
    /// The system prompt (H10).
    System,
    /// A slot (H10).
    Slot,
    /// The history (C5).
    History,
}

/// Checks every part against its budget (C4, C5, H9, H10). The history's
/// budget is capped at the model's context size minus the other parts'
/// estimated sizes and the answer reserve, when the size is known (G9).
///
/// # Errors
///
/// The part that is over.
pub fn check_budgets(
    prompt: &str,
    slots: &Slots,
    request: &CallRequest,
    budgets: &ContextBudgets,
    context_tokens: Option<u64>,
) -> Result<(), OverBudget> {
    let system = estimate_text(prompt.trim_end());
    if system > budgets.system {
        return Err(OverBudget::System);
    }
    let slot_sizes = [
        (estimate_text(&slots.root_profile), budgets.root_profile),
        (estimate_text(&slots.pending_list), budgets.pending_list),
        (estimate_text(&slots.project_config), budgets.project_config),
    ];
    if slot_sizes.iter().any(|(size, budget)| size > budget) {
        return Err(OverBudget::Slot);
    }
    let others = system + slot_sizes.iter().map(|(s, _)| s).sum::<u64>();
    let mut cap = budgets.history;
    if let Some(size) = context_tokens {
        cap = cap.min(
            size.saturating_sub(others)
                .saturating_sub(ANSWER_RESERVE_TOKENS),
        );
    }
    if estimate_history(request) > cap {
        return Err(OverBudget::History);
    }
    Ok(())
}
