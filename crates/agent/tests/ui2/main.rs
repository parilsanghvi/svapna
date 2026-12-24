//! UI-2 library tests (U2-NN), written by the test agent from ui2-stage1-daemon-tests.md: a running tool line's label and the sums of a task's usage; how both reach a window is tested in the daemon's UI-2 tests.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test cases favour plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;

mod a_label;
mod b_usage;
