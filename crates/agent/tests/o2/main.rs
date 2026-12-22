//! O2 library tests (T-O2-NN), written by the test agent from o2-install-copy-tests.md: the ignored copy at clone time and the rule that keeps copied files out of every commit; real git on fixture repos in the lab, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture favours plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the P2.2 harness serves its own target too")]
#[path = "../p2_2/h.rs"]
mod h;
mod w;

mod a_config;
mod b_items;
mod c_links;
mod d_caps;
mod e_stops;
mod f_never;
mod g_crash;
mod j_run;
mod k_commit;
mod l_recover;
mod r;
mod s_static;
