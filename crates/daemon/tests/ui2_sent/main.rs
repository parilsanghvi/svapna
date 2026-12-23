//! UI-2 daemon test U2-59, written by the test agent from ui2-stage1-daemon-tests.md: what the models are sent, against a recording from before UI-2; the target uses only what a checkout from before it has too.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

mod even;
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
    reason = "the O5 harness serves its own target; this one uses part of it"
)]
#[path = "../o5/j.rs"]
mod j;
mod script;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;
