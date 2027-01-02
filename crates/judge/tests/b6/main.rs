//! Daily limits at the two judges (T-USE-01, 12 to 14, 33 and 34), written by the test agent from usage-and-limits-tests.md: real places of a real store, the fake provider, Claude's client over CL and the paused clock.

#[expect(
    clippy::similar_names,
    dead_code,
    reason = "the A2 harness serves its own target"
)]
#[path = "../a2/support.rs"]
mod a2;
#[expect(dead_code, reason = "Claude C3's tests use the rest")]
#[path = "../claude3/both.rs"]
mod both;
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(
    clippy::similar_names,
    dead_code,
    reason = "the O5 harness serves its own target"
)]
#[path = "../o5/support.rs"]
mod o5;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod checks;
mod day;
mod end;
