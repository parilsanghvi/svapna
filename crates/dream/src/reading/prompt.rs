//! What a dream asks of a chat; the texts are the spec's, byte for byte (D4 "The prompt", OUT1, R5).

/// The version of these texts, of the numbers beside them and of the rules in `check`; an answer stored under another isn't used (CA3).
pub const LOGIC: &str = "1";

/// The instructions for reading a part.
pub const INSTRUCTIONS: &str = include_str!("../../prompts/read.md");

/// Those for the one question about a task that went wrong later (R5).
pub const BLAME: &str = include_str!("../../prompts/blame.md");

/// The form of a part's answer.
pub const ANSWER_SCHEMA: &str = include_str!("../../prompts/read-schema.json");

/// The form of a blame call's answer.
pub const BLAME_SCHEMA: &str = include_str!("../../prompts/blame-schema.json");

/// A part that nobody could refuse, to tell a refused part from a refused form (RD6).
pub const PROBE: &str = include_str!("../../prompts/probe.txt");

/// How long the model thinks (CA1).
pub const THINKING: &str = "low";

/// The most tokens of a part's answer (CA1).
pub const ANSWER_TOKENS: u32 = 16_000;

/// The most tokens of a blame call's answer (R5).
pub const BLAME_TOKENS: u32 = 4_000;
