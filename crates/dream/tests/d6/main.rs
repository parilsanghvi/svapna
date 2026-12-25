//! D6 PR1 tests (T-D6-29 to 43, 58 and 60, as far as `Budget`, `Caller`, the provider and the meter decide them), written by the test agent from d6-dream-schedule-tests.md: the real Gemini provider over a scripted transport, on a paused clock, with no network and no real home.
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

mod rig;
mod tf;

mod budget;
mod calls;
mod errors;
mod lines;
mod models;
mod nights;
mod random;
mod statics;
mod tiers;
