//! P2.8 bring-back library tests (T-P2.8-NN), written by the test agent from p2.8-bring-back-tests.md: real git, a checkout and a clone under `%TEMP%`, never the real profile or home.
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
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_2/h.rs"]
mod h;
#[expect(dead_code, reason = "the fixtures are shared with P2.2")]
#[path = "../p2_2/local.rs"]
mod local;
#[expect(dead_code, reason = "each test module uses part of the harness")]
mod w;

mod a_when;
mod b_checks;
mod c_write;
mod d_repeat;
mod e_diff;
mod f_local;
mod g_head;
