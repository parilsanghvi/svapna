//! Reading a day's chats: the text a model gets of one, and the checks that make its answer worth keeping (V2.5 D4).

mod answer;
mod chat;
mod check;
mod commands;
mod excerpt;
mod lines;
mod part;
mod paths;
mod quote;
mod render;
mod reply;

pub use answer::{Cause, Kind, Relation, Unusable};
pub use chat::{Chat, Message, Outline, Said, Span, Task, request};
pub use check::{
    Answered, Checked, Citation, Heard, Observation, Reason, Related, Short, Suspect, check,
};
pub use commands::{Advice, reads_as_rule, signs_outside, stands_in, ticked};
pub use excerpt::{Excerpt, Piece};
pub use part::{PART_TOKENS, reach};
pub use render::{Form, Input, Known, Memories, OtherProject, Reading, Redact};
