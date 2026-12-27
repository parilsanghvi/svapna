//! How each finished task turned out, worked out from svapna's own records and with no model call (V2.5 D2).

mod facts;
mod finalize;
mod git;
mod label;
mod numbers;
mod window;

pub use facts::{ChatFacts, End, Facts, Gate, GateRun, Reading, Review, TaskFacts, UserMessage};
pub(crate) use finalize::after_tonight;
pub use finalize::{
    Evidence, Heard, Provisional, Skipped, Words, active_days, finalize, provisional, with_finals,
};
pub use git::{HistoryGit, Looked, Question, Questions, Why, look};
pub use label::{Outcome, label};
pub use window::closes_on;
pub(crate) use window::{after, before, day_number, day_of, end_of, is_over};
