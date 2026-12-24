//! The fingerprint of the instructions sent to the model (docs/specs/end-look.md EL15); the live run saves it and a test compares it.

use serde_json::json;
use sha2::{Digest as _, Sha256};
use svapna_provider::ToolDeclaration;

/// SHA-256 over the model, the system prompt and the tools in their order, with every line end made `\n`.
pub fn fingerprint(model: &str, system: &str, tools: &[ToolDeclaration]) -> String {
    let tools: Vec<_> = tools
        .iter()
        .map(|t| json!([t.name, t.description.replace("\r\n", "\n"), t.parameters]))
        .collect();
    let all = json!([model, system.replace("\r\n", "\n"), tools]).to_string();
    Sha256::digest(all.as_bytes())
        .iter()
        .fold(String::new(), |hex, b| hex + &format!("{b:02x}"))
}

/// Today's: the default model, the compiled-in prompt and the tools every task gets.
pub fn todays() -> String {
    fingerprint(
        svapna_store::DEFAULT_WAKE_MODEL,
        svapna_agent::system_prompt().expect("the prompt").text,
        &svapna_agent::tools::declarations(),
    )
}
