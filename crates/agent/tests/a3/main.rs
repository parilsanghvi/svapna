//! A3 library tests (T-A3-NN), written by the test agent from a3-auto-flow-tests.md: the pure parts of Auto's flow (availability, key, caps, offers, texts, the git flag), the scripts helpers and the hold on real lab files, the task state rebuilt from records, and the static checks; labs in cargo's target, never the real profile or home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting and one case per function"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_2/h.rs"]
mod lab;

mod a_pure;
mod b_scripts;
mod c_order;
mod d_cut_off;
mod d_hash;
mod s_static;
