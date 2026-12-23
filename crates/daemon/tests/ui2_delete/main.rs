//! UI-2 daemon tests of the order of a delete (U2-67, 70, 96), written by the test agent from ui2-stage1-daemon-tests.md: the daemon stopped or held at each step of `chat.delete`, over the pipe with an in-process daemon; never the network, the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "the shared harnesses favour plain formatting, short local names and one case per function"
)]

mod a_order;
mod b_old_entry;
mod c_held;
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
