//! #304 choosing in place when a bring-back clashes (T-i304-NN), written by the test agent from i304-bring-back-choices-tests.md: real git, a checkout and a private copy under `%TEMP%`, never the real profile or home.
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
mod m;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.8 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_8/w.rs"]
mod w;

mod a_same;
mod b_clash;
mod c_press;
mod d_svapna;
mod e_keep;
mod f_secret;
mod g_order;
mod i_crash;
mod j_random;
mod k_head;
mod n_flush;
mod o_not_started;
