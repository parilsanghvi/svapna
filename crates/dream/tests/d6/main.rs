//! D6 tests, written by the test agent from d6-dream-schedule-tests.md: the budget and its calls (PR1), and when a dream runs, over plain facts and scripted steps (`PR2a`), with no network and no real home.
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

mod facts;
mod rig;
mod sim;
mod tf;

mod budget;
mod by_day;
mod calls;
mod chance;
mod due;
mod errors;
mod going;
mod lines;
mod models;
mod nights;
mod random;
mod runner;
mod statics;
mod tiers;
mod timer;
mod whole;
