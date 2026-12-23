//! M3 tests (T-M3-NN), written by the test agent from m3-memory-wake-tests.md: what a new task is told of memory, the two memory tools and the task's record of them, over the pipe with an in-process daemon on temp homes with real git, and the section's text over a real reader; never the real profile, home, keychain or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting"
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
    reason = "the P2.5 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_5/h.rs"]
mod h25;
#[expect(
    clippy::type_complexity,
    dead_code,
    reason = "the A3 harness serves its own target; this one uses part of it"
)]
#[path = "../a3/h.rs"]
mod h3;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

#[expect(dead_code, reason = "the memory crate's M2 tests use the rest")]
#[path = "../../../memory/tests/m2/build.rs"]
mod build;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/h.rs"]
mod h;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/nodes.rs"]
mod nodes;

mod c;
mod fix;
mod r;
mod t;
mod w;

mod a_open;
mod b_faults;
mod c_runs;
mod d_text;
mod e_cut;
mod f_sent;
mod g_wait;
mod h_queue;
mod i_pending;
mod j_tools;
mod k_open;
mod l_applied;
mod m_lost;
mod n_judges;
mod o_records;
mod p_pure;
mod q_pin;
mod s_static;
mod u_divider;
