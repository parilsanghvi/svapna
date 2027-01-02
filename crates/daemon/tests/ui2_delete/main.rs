//! UI-2 daemon tests of the order of a delete (U2-67, 70, 96), written by the test agent from ui2-stage1-daemon-tests.md: the daemon stopped or held at each step of `chat.delete`, over the pipe with an in-process daemon; never the network, the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harnesses favour plain formatting"
)]

mod a_order;
mod b_old_entry;
#[expect(dead_code, reason = "the memory daemon tests use the rest")]
#[path = "../m3_1/c.rs"]
mod c;
mod c_held;
mod d_beside;
mod e_asked;
#[expect(
    dead_code,
    reason = "the proposals and repositories are shared with the agent's O7 tests"
)]
#[path = "../../../agent/tests/o7/fix.rs"]
mod fix;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    unused_imports,
    reason = "the O7 harness serves its own target; this one uses part of it"
)]
#[path = "../o7/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
mod s;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;
#[expect(
    dead_code,
    unused_imports,
    reason = "the harness is shared with the target for unused chats"
)]
#[path = "../ui2_unused/u.rs"]
mod u;
/// What the pipe client takes from its own target.
mod w {
    pub const HANG: std::time::Duration = std::time::Duration::from_secs(60);
}
