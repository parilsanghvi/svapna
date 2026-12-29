//! What happens to a memory once it is live: its score goes up with use and down with time and harm (V2.5 D7).

mod acts;
mod confidence;
mod days;
mod facts;
mod history;
mod looks;
mod night;
mod numbers;
mod read;

pub(crate) use acts::{is_users, live, moved, scopes_changed};
pub use acts::{pinned_in, user_acts};
pub use confidence::{Level, Rests, confidence};
pub use days::{Again, Step, Tonight, Worked, days};
pub use facts::{Act, Did, Facts, Final, Memory, Said, TaskUse, Used};
pub(crate) use history::gave;
pub use history::{Moment, Moved};
pub use looks::is_gone;
pub(crate) use looks::{Answers, to_look_at};
pub use night::Labelling;
pub(crate) use numbers::{FIRST_SCORE, LAST_DAYS, LINE, LOOKS};
pub use read::{Had, Wanted, read};
