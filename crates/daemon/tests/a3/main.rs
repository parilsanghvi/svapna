//! A3 daemon integration tests (T-A3-NN), written by the test agent from a3-auto-flow-tests.md: in-process daemons with the fake judge FJ at A3's judge seam (or A2's judge over the fake provider), Auto's test inputs (elevation, notice version, availability), clones outside svapna home and the real Git Bash; never the network, a key or the real profile.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "each case module uses part of the harness")]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses its pipe probe"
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

mod a_mode;
mod b_degraded;
mod book;
mod c_flow;
mod d_input;
mod e_caps;
mod f_prompts;
mod g_scripts;
mod h_git;
mod i_misc;
mod j_judge;
mod k_kills;
mod l_races;
mod m_rest;
mod n_shell;
