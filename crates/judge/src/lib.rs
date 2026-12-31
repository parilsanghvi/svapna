//! svapna's judges: Auto mode's (A2), a light stage then a strong one, and the gate's completion judge (O5); every call is metered.

pub mod classes;
pub mod completion;
mod completion_input;
pub mod config;
pub mod input;
pub mod judge;
pub mod measured;
pub mod meter;
pub mod outcome;
pub mod render;

pub use classes::{ClassTable, ClassTableError, ClassVerdict, HarmClass, LightSettings};
pub use completion::{
    CheckLayer, CheckResult, CompletionCall, CompletionCallResult, CompletionCalls,
    CompletionCause, CompletionCheck, CompletionDiff, CompletionFile, CompletionJudge,
    CompletionOutcome, CompletionQuota, CompletionSpan, CompletionTask, CompletionVerdict,
    FileContent, QuotaState, SpanOrigin, render_completion,
};
pub use config::{
    ConfigWarning, DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, JudgeConfig, LIGHT_OFF, is_measured,
};
pub use input::{
    CommandPath, DenialBy, EarlierAction, Evidence, EvidenceRule, JudgeAction, JudgeInput, McpTool,
    MessageSpan, PathUse, Pin, RuleMatch, SimpleCommand, TaskAllow, TaskDenial, UserMessage,
    has_strong_evidence,
};
pub use judge::{Judge, JudgePair, STRONG_THINKING_LEVEL};
pub use meter::{Meter, MeterHandle, MeterRow};
pub use outcome::{
    CallResult, FailureCause, JudgeCall, JudgeOutcome, JudgeRole, LightAnswer, LightAnswers,
    LightResult, Method, Stage, StrongReason, StrongResult, Verdict,
};
pub use render::{InputTooLarge, render_action, render_chat, render_decide};
