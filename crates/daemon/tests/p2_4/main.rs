//! P2.4 daemon integration tests (T-P2.4-NN), written by the test agent from p2.4-tools-permissions-tests.md: in-process daemons with clones outside svapna home, the real Git Bash and Windows PowerShell, prompts answered over the pipe, seeded rules files, crash images made by copying a home, and a PowerShell pipe probe run as an agent command; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::case_sensitive_file_extension_comparisons,
    clippy::duration_suboptimal_units,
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
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod a_tools;
mod b_reads;
mod c_layer2;
mod d_prompts;
mod e_rules;
mod f_caller;
mod g_modes;
mod h_readonly;
mod i_security;
mod s_static;
