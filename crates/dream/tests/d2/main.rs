//! D2 tests (T-D2-01 to 60, 63 to 67, 69 to 76 and 78 to 82), written by the test agent from d2-task-labels-tests.md; T-D2-62 and 68 are in the store's tests, 61 and 77 in the agent's.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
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

mod rec;
mod repo;

mod all_kept;
mod asks;
mod fits;
mod held;
mod kept;
mod ledger;
mod limits;
mod nights;
mod random;
mod reading;
mod real;
mod statics;
mod table;
mod unread;
mod when;
mod window;
mod words;
