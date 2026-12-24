//! D2 PR1 tests (T-D2-01 to 23, 55 to 58, 63, 64 and 69 to 73, as far as they need no look into git), written by the test agent from d2-task-labels-tests.md; T-D2-68 is in the store's tests.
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

mod rec;

mod held;
mod ledger;
mod reading;
mod statics;
mod table;
mod unread;
mod window;
mod words;
