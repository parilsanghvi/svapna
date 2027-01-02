//! M4 tests (T-M4-NN), written by the test agent from m4-memory-daemon-tests.md: memory in the daemon, over the pipe with an in-process daemon on temp homes with real git; never the real profile, home, keychain or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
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

#[expect(dead_code, reason = "the memory crate's M2 tests use the rest")]
#[path = "../../../memory/tests/m2/build.rs"]
mod build;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/h.rs"]
mod h;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/nodes.rs"]
mod nodes;

#[expect(dead_code, reason = "the memory crate's M2 tests use the rest")]
#[path = "../../../memory/tests/m2/co.rs"]
mod co;
#[expect(dead_code, reason = "the memory crate's M2 tests use the rest")]
#[path = "../../../memory/tests/m2/fake.rs"]
mod fake;
/// The paused clock, as the M2 checkouts name it.
mod lab {
    pub struct Paused;

    impl svapna_store::Clock for Paused {
        fn now(&self) -> std::time::SystemTime {
            crate::nodes::t0()
        }

        fn local_offset_seconds(&self, _: std::time::SystemTime) -> i32 {
            0
        }
    }
}

mod client;
mod fixtures;
mod w;

mod a_start;
mod b_tidy;
mod c_serve;
mod d_wire;
mod e_status;
mod f_reads;
mod g_outside;
mod i_errors;
mod j_refs;
mod k_typed;
mod l_actions;
mod m_orphans;
mod n_saves;
mod o_refs;
mod p_outside_writes;
mod q_counts;
mod r_restores;
mod s_static;
mod t_format2;
mod u_again;
mod v_tool_keys;
