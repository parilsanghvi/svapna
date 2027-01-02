//! Daily limits over the pipe, written by the test agent from usage-and-limits-tests.md: in-process daemons on a clock that only the test moves, with Claude's client over CL and Gemini's over a scripted transport; no real home, key or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::type_complexity,
    reason = "the shared harnesses build their text with plain formatting, and a case's rows stay together"
)]

#[expect(dead_code, reason = "the A3 harness serves its own target")]
#[path = "../a3/h.rs"]
mod a3;
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/looks.rs"]
mod looks;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[expect(dead_code, reason = "the P1.4 harness serves several targets")]
#[path = "../p1_4/support.rs"]
mod support;

mod day;

mod chats;
mod file;
mod judges;
mod page;
mod rights;
mod save;
mod stays;
mod totals;
