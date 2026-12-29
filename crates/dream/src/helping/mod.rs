//! Whether dreaming helps: what is written down about tasks and dreams, and the numbers made from it (V2.5 D8).

mod numbers;
mod rates;
mod record;
mod records;
mod text;
mod windows;

pub use rates::Share;
pub(crate) use record::{Recorder, with_records};
pub use record::{Start, StartedOn, short_hash};
pub use records::Records;
pub use text::{Compared, Table, Window};
