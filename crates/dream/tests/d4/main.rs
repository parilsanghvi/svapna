//! D4 tests of what a dream reads of a chat, of the checks on the answer, and of a whole night's questions (T-D4-01 to 76), written by the test agent from d4-reading-chats-tests.md: scripted answers, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::single_range_in_vec_init,
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table, and are built from plain text"
)]

#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "D1's target uses the rest")]
mod lab;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;
#[path = "../d2/rec.rs"]
#[expect(dead_code, reason = "D2's target uses the rest")]
mod rec;

mod oracle;
mod rig;
mod stored;
mod talk;

mod asking;
mod blames;
mod causes;
mod commands;
mod failing;
mod golden;
mod gone;
mod kept;
mod limits;
mod origins;
mod outside;
mod places;
mod plans;
mod prompts;
mod quotes;
mod random;
mod reach;
mod review;
mod shape;
mod shown;
mod statics;
mod unheard;
mod whole_night;
