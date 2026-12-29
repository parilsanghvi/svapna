//! P2.2 workspace library tests (T-P2.2-NN), written by the test agent from p2.2-workspace-tests.md; real git, fixtures under `%TEMP%`, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the golden-digest module is shared with the P1.4 tests"
)]
#[path = "../p1_4/gold.rs"]
mod gold;
#[macro_use]
mod rows;
#[expect(dead_code, reason = "each test module uses part of the harness")]
mod h;
mod local;

mod a_make;
mod b_copy;
mod c_git;
mod d_readonly;
mod e_commit;
mod f_discard;
mod g_delete;
mod i_life;
mod j_perf;
mod k_local;
mod perf_copy;
mod perf_dirs;
mod perf_status;
mod perf_walk;
mod z6;
