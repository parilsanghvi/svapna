//! How each finished task turned out, worked out from svapna's own records and with no model call (V2.5 D2).

mod facts;
mod finalize;
mod label;
mod numbers;
mod window;

pub use facts::{ChatFacts, End, Facts, Gate, GateRun, Reading, Review, TaskFacts, UserMessage};
pub use finalize::{Evidence, Heard, Provisional, Skipped, Words, finalize, provisional};
pub use label::{Outcome, label};
pub use window::closes_on;
