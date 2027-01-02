//! D5 tests of how a night's observations become candidates, and of how code counts what the user said (T-D5-01 to 19), and of the three roles that argue about them (T-D5-20 to 41), written by the test agent from d5-debate-tests.md: scripted answers, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table"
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

mod cast;
#[expect(dead_code, reason = "the d5_night target uses the rest")]
mod rig;
mod say;

mod advice;
mod answers;
mod any;
mod cites;
mod corrections;
mod counting;
mod declined;
mod expiry;
mod failing;
mod frame;
mod golden;
mod groups;
mod hidden;
mod keys;
mod lies;
mod news;
mod order;
mod pointers;
mod random;
mod related;
mod split;
mod statics;
mod stored;
mod there;
mod trial;
mod tries;
mod verdicts;
mod waits;
