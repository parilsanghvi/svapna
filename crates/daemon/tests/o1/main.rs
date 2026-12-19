//! O1 daemon integration tests (T-O1-NN), written by the test agent from o1-project-config-tests.md: the three project config methods, their errors and statuses, the caller check and the diagnostics log, over the pipe with an in-process daemon; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    reason = "test cases favour short local names and plain formatting"
)]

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
#[expect(
    dead_code,
    reason = "the texts and faults are shared with the agent's O1 tests"
)]
#[path = "../../../agent/tests/o1/texts.rs"]
mod texts;

mod a_methods;
mod b_status;
mod c_agent;
mod d_records;
