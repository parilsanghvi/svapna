//! End-look tests of the live sender (EL-T29 to EL-T36), written by the test agent from end-look-tests.md: a fake transport, a made-up key, a list in a temp folder; never the network, a real key or the real list.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harnesses favour plain formatting"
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
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
mod live;
#[expect(
    clippy::duplicate_mod,
    reason = "the stand-in brings its own copy of the live sender, and a child process runs it as built from this tree"
)]
#[path = "../crash_stand_in.rs"]
mod stand_in;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod a_off;
mod b_list;
mod c_stops;
mod d_key;
mod e_saved;
