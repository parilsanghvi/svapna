//! Claude C3 daemon tests, written by the test agent from claude3-agent-tests.md: in-process daemons with Claude's client over CL and Gemini's over a scripted transport, clones outside svapna home and the real Git Bash; no real daemon, Credential Manager, key or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harnesses build their text with plain formatting"
)]

#[expect(
    clippy::type_complexity,
    dead_code,
    reason = "the A3 harness serves its own target"
)]
#[path = "../a3/h.rs"]
mod a3;
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[expect(dead_code, reason = "the P1.4 harness serves several targets")]
#[path = "../p1_4/support.rs"]
mod support;
#[expect(dead_code, reason = "the agent's C3 tests use the rest")]
#[path = "../../../agent/tests/claude3/turns.rs"]
mod turns;

mod h;
mod looks;

mod alone;
#[expect(clippy::many_single_char_names, reason = "two windows of one daemon")]
mod births;
mod checks;
mod crossing;
mod declines;
mod failing;
mod keys;
mod nokey;
mod restarts;
mod shells;
