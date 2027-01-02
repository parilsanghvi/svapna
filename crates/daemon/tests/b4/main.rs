//! B4's changes page over the pipe (T-B4-23 to 29, 35, 40 to 53) and the message its notes become (T-B4-70), written by the test agent from b4-changes-view-tests.md: `task.changes`, `task.diff` and the wider rule of `review.diff` on in-process daemons with real private copies and the scripted provider; never the real profile, home or keychain.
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
    reason = "the O6 harness serves its own target; this one uses part of it"
)]
#[path = "../o6/l.rs"]
mod l;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod x;

mod a_tasks;
mod b_hidden;
mod c_notes;
