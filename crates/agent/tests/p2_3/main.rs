//! P2.3 shell execution tests (T-P2.3-NN), written by the test agent from p2.3-shell-tests.md; real Git Bash and Windows PowerShell, the spy shell, fixtures in the lab folder (`p1_4/lab.rs`), never the real profile, home or keychain.
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[path = "../p1_4/lab.rs"]
mod lab;

mod h;

mod a_find;
mod b_run;
mod c_env;
mod d_jobs;
mod f_output;
mod g_result;
mod i_perf;
mod j_labs;
mod k_stop_words;
