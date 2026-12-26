//! Three roles argue whether a candidate becomes a memory, and code decides from the last answer (V2.5 D5 DB, AF).

mod answer;
mod case;
mod night;
mod prompt;
mod text;
mod verdict;

pub use crate::numbers::MOST;
pub(crate) use answer::LEFT_OUT;
pub use answer::{
    Advocated, Doubted, Judged, Quotation, Reach, ReasonCode, Speaker, Verdict, Written,
};
pub use case::{Case, Cited, Facing, Given, Rejected};
pub(crate) use case::{block, put_source, put_texts, stands_in};
pub use night::{Debated, Debating, Turn, reserves};
pub(crate) use night::{Line, read_line};
pub use prompt::{LOGIC, form, instructions, request};
pub use text::{
    Alone, holds_secret, is_about_one_project, is_typed, is_well_formed, lets_act_alone,
    names_an_action, only_says_what_failed, pointer_texts,
};
pub use verdict::{Came, Judging, Outcome, Ready, decide};
