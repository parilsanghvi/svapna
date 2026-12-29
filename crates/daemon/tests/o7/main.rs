//! O7 daemon tests (T-O7-NN, PR2), written by the test agent from o7-onboarding-run-tests.md: `onboarding.start`, the onboarding chat's slot, its refusals, its launch and its restart rule, over the pipe with an in-process daemon; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    reason = "the shared harnesses favour plain formatting and short local names"
)]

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

mod a_start;
mod b_slot;
mod c_chat;
mod d_restart;
mod e_agent;
