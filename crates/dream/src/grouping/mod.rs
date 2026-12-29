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
pub use candidate::{
    Accepted, Against, Candidate, Debated, OnBench, Place, Proof, Quoted, Rejected, RejectedBefore,
    Side, Standing, Texts,
};
pub(crate) use candidate::{is_ungrouped, observed};
pub use chats::{Corrections, Seen};
pub use count::{Counted, Flags, count, is_debatable, is_expired};
pub(crate) use known::pointer_title;
pub use known::{Learned, Library, Rejection};
pub(crate) use lines::word;
pub use night::{GROUPING, GROUPING_SCHEMA, Grouping, LOGIC, Night, SaidAt};
pub(crate) use night::{digest, hex, source};
