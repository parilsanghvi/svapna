//! O2 daemon tests (T-O2-NN), written by the test agent from o2-install-copy-tests.md: the project config's copy list at clone time, over the pipe with an in-process daemon; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "the shared harnesses favour plain formatting and short local names"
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
    reason = "the P2.5 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_5/h.rs"]
mod h25;
#[expect(
    dead_code,
    reason = "the A3 harness serves its own target; this one uses part of it"
)]
#[path = "../a3/h.rs"]
mod ha3;
mod i;
mod process;

mod a_copy;
mod b_stop;
mod c_install;
mod d_commits;
mod e_killed;
mod f_catch_up;
mod g_opened;
