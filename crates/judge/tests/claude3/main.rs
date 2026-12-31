//! Claude C3 and C6 judge tests (T-C3-15, 21, 22; T-C6-01, 03, 05 to 07, 09 to 14), written by the test agent from claude3-agent-tests.md and claude6-checks-tests.md, on the fake provider, Claude's client over CL and the paused clock.

#[expect(dead_code, reason = "the A2 harness serves its own target")]
#[path = "../a2/support.rs"]
mod a2;
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod alone;
mod answers;
mod both;
mod measured;
mod pairs;
