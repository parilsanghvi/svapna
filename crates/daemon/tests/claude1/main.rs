//! Claude C1 daemon tests (T-C1-02, 19, 20, 22, 25, 27), written by the test agent from claude1-neutral-tests.md: in-process daemons on scripted transports; no real daemon, Credential Manager, key or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harnesses build their text with plain formatting"
)]

#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target"
)]
#[path = "../p2_4/h.rs"]
mod h;
#[expect(dead_code, reason = "the P1.4 harness serves several targets")]
#[path = "../p1_4/support.rs"]
mod support;

mod keys;
mod totals;
