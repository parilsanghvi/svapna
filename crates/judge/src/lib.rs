//! svapna's Auto mode judge (A2): a light stage on a decision model, a strong stage on a chat model, every call metered.

pub mod classes;
pub mod config;
pub mod input;
pub mod judge;
pub mod meter;
pub mod outcome;
pub mod render;

pub use classes::{ClassTable, ClassTableError, ClassVerdict, HarmClass, LightSettings};
pub use config::{ConfigWarning, DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, JudgeConfig};
pub use input::{
    CommandPath, DenialBy, EarlierAction, Evidence, EvidenceRule, JudgeAction, JudgeInput, McpTool,
    MessageSpan, PathUse, Pin, RuleMatch, SimpleCommand, TaskAllow, TaskDenial, UserMessage,
    has_strong_evidence,
};
pub use judge::{Judge, STRONG_THINKING_LEVEL};
pub use meter::{Meter, MeterHandle, MeterRow};
pub use outcome::{
    CallResult, FailureCause, JudgeCall, JudgeOutcome, JudgeRole, LightAnswer, LightAnswers,
    LightResult, Method, Stage, StrongReason, StrongResult, Verdict,
};
pub use render::{InputTooLarge, render_action, render_chat, render_decide};
