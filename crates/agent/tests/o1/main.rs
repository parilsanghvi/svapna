//! O1 library tests (T-O1-NN), written by the test agent from o1-project-config-tests.md: the config file's reader, change list, editor and the project config book on a temporary svapna home; a fresh book stands in for a daemon restart, and the pipe is in the daemon's O1 tests.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test cases favour plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
mod h;
mod private;
#[expect(
    dead_code,
    reason = "the texts and faults are shared with the daemon's O1 tests"
)]
mod texts;

mod a_read;
mod b_problems;
mod c_state;
mod d_changes;
mod e_edit;
mod f_set;
mod g_faults;
mod h_readers;
mod p_props;
