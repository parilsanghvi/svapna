//! P2.8 daemon integration tests (T-P2.8-NN), written by the test agent from p2.8-bring-back-tests.md: automatic bring-back after `finish_task` and Mark done, `task.bringBack`, its events, start-up repair and chat deletion, over the pipe with an in-process daemon; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the P2.5 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_5/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod a_daemon;
mod b_repeat;
