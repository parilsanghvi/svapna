//! B5 daemon tests (T-B5-05, 30), written by the test agent from b5-long-chats-tests.md: two windows that pick a chat's thinking level, and a chat long enough for a summary, in-process with both providers' stand-ins; no real daemon, Credential Manager, key or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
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
#[expect(dead_code, reason = "the C4 target uses the rest")]
#[path = "../claude4/pick.rs"]
mod pick;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod levels;
mod long;
