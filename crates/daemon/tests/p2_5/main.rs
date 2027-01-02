//! P2.5 daemon integration tests (T-P2.5-NN), written by the test agent from p2.5-tasks-tests.md: in-process daemons with clones outside svapna home, the real Git Bash, closes and discards over the pipe, and crash points made by stopping a daemon and cutting its records back to the point; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::format_push_string,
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

mod h;

mod a_open;
mod b_finish;
mod c_close;
mod d_repair;
mod e_reminder;
mod f_actions;
mod g_p24;
mod h_bring;
#[path = "../p1_5/rewrite.rs"]
mod rewrite;
mod s_static;
mod u_words;
mod v_prompt_v4;
mod w_boundary;
mod x_o0p;
mod y_answer;
mod z_try_again;
