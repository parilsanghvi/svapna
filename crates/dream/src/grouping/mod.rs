//! From what a night read to candidates: what says the same thing comes together, and code counts how often the user said it (V2.5 D5 GR, SO, CA).

mod answer;
mod apply;
mod candidate;
mod chats;
mod count;
mod known;
mod lines;
mod night;

pub use apply::{Conflict, Gone, Grouped, Moved};
pub use candidate::{Candidate, Debated, Place, Proof, Quoted, RejectedBefore, Standing, Texts};
pub use chats::{Corrections, Seen};
pub use count::{Counted, Flags, count, is_debatable, is_expired};
pub use known::{Learned, Library, Rejection};
pub use night::{GROUPING, GROUPING_SCHEMA, Grouping, LOGIC, Night, SaidAt};
