//! Reading a day's chats: the text a model gets of one, and the checks that make its answer worth keeping (V2.5 D4).

mod after;
mod answer;
mod ask;
mod chat;
mod check;
mod commands;
mod excerpt;
mod lines;
mod night;
mod part;
mod paths;
mod prompt;
pub(crate) mod quote;
mod render;
mod reply;

pub use after::UNGROUPED;
pub(crate) use after::item_id;
pub(crate) use answer::parse;
pub use answer::{Cause, Kind, Relation, Unusable};
pub use chat::{Chat, Message, Outline, Said, Span, Task, request};
pub(crate) use chat::{add_said, opened};
pub use check::{
    Answered, Checked, Citation, Heard, Observation, Reason, Related, Short, Suspect, check,
    check_blame,
};
pub use commands::{Advice, reads_as_rule, signs_outside, stands_in, ticked};
pub(crate) use excerpt::mark;
pub use excerpt::{Excerpt, Piece};
pub(crate) use lines::in_word;
pub(crate) use night::Redact as Hide;
pub use night::{Night, Read};
pub use part::{PART_TOKENS, reach};
pub use prompt::{
    ANSWER_SCHEMA, ANSWER_TOKENS, BLAME, BLAME_SCHEMA, BLAME_TOKENS, INSTRUCTIONS, LOGIC, PROBE,
    THINKING,
};
pub use render::{Form, Input, Known, Memories, OtherProject, Reading, Redact};
pub(crate) use render::{is_facts_line, put, redacted};
