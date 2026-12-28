//! D9 PR1 tests (T-D9-05, 07 to 09, 12 to 21, 35 to 37 and 45 to 50, and N1 to N26), written by the test agent from d9-waiting-list-tests.md: the waiting list and the preferences box on temp homes, never the real home and no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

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
#[path = "../../../memory/tests/m1_outside/tools.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod tools;

mod x;

mod adding;
mod crowd;
mod fresh;
mod listing;
mod picked;
mod saving;
mod statics;
mod study;
