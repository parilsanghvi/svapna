//! Polish packages 3 to 6, part B, over the pipe (T-POL3-NN), written by the test agent from pol3-6-endings-keys-rename-tests.md: the nested repositories a finished task left out, what a chat waits for, and `chat.rename`, with an in-process daemon; never the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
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
    reason = "the O3 harness serves its own target; this one uses part of it"
)]
#[path = "../o3/h.rs"]
mod h;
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
    reason = "the A3 harness serves its own target; this one uses its fake judge"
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

#[expect(
    dead_code,
    reason = "the O6 harness serves its own target; this one uses part of it"
)]
#[path = "../o6/l.rs"]
mod l;

mod x;

mod a_nested;
mod b_held;
mod c_failed;
mod d_rename;
mod e_race;
