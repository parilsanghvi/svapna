//! Claude C2 provider tests (T-C2-01 to 45), written by the test agent from claude2-client-tests.md: the client over CL, a stand-in for Claude's API, on a paused clock; no network and no paid call.
#![expect(
    clippy::too_many_lines,
    reason = "a case's rows stay together, as in its table"
)]

#[expect(dead_code, reason = "the P1.3 harness serves its own target")]
#[path = "../p1_3/support.rs"]
mod p13;

mod cl;
mod rig;
mod schema;

mod answers;
mod broken;
mod counts;
mod errors;
mod formats;
mod history;
mod marks;
mod private;
mod recorded;
mod requests;
mod statics;
