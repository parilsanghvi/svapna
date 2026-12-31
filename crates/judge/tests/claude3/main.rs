//! Claude C3 judge tests (T-C3-15, 21 and 22), written by the test agent from claude3-agent-tests.md, on the fake provider and the paused clock.

#[expect(dead_code, reason = "the A2 harness serves its own target")]
#[path = "../a2/support.rs"]
mod a2;

mod pairs;
