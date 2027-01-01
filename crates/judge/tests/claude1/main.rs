//! Claude C1 judge tests (T-C1-13, 17, 18, 22, 28), written by the test agent from claude1-neutral-tests.md, on the fake provider and the paused clock.

#[expect(
    clippy::similar_names,
    dead_code,
    reason = "the A2 harness serves its own target"
)]
#[path = "../a2/support.rs"]
mod a2;
#[expect(
    clippy::similar_names,
    dead_code,
    reason = "the O5 harness serves its own target"
)]
#[path = "../o5/support.rs"]
mod o5;

mod endings;
mod sizes;
