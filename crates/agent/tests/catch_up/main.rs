//! The private copy taking in what changed in the user's folder, and the branch a chat belongs to (T-CU-NN), written by the test agent from catch-up-tests.md: real git, a folder and a private copy under `%TEMP%`, never the real profile or home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test cases favour plain formatting and row tables"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[macro_use]
#[path = "../p2_2/rows.rs"]
mod rows;
#[expect(
    dead_code,
    reason = "the seams' log serves the i304 target; this one uses part of it"
)]
#[path = "../i304/flog.rs"]
mod flog;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_2/h.rs"]
mod h;
#[expect(dead_code, reason = "the fixtures are shared with P2.2")]
#[path = "../p2_2/local.rs"]
mod local;
#[expect(
    dead_code,
    reason = "the i304 harness serves its own target; this one uses part of it"
)]
#[path = "../i304/m.rs"]
mod m;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.8 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_8/w.rs"]
mod w;

mod c;

mod a_when;
mod b_branch;
mod c_move;
mod d_changed;
mod e_left_out;
mod f_moving;
mod g_take;
mod h_repair;
mod i_base;
mod j_note;
mod k_random;
mod l_held;
mod m_store;
mod n_flush;
