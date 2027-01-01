//! What two projects both show of the user becomes one memory of the user's (V2.5 D5 US).

mod both;
mod compare;
mod night;

pub use crate::numbers::LINES;
pub use both::{Half, LOGIC as BOTH_LOGIC, Said, Shared, one_for_both};
pub use compare::{Compared, LOGIC as COMPARE_LOGIC, Trait, compare, shown};
pub use night::Made;
pub(crate) use night::made_of_two;

pub(crate) const SCHEMAS: [&str; 2] = [both::SCHEMA, compare::SCHEMA];
