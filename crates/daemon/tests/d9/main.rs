//! D9 PR1 tests on the whole daemon (T-D9-01 to 07, 10 to 16, 18, 20 to 23, 35 to 38 and 45 to 47 and 50, T-D10b-63, and N5, N6, N12, N19 and N21), written by the test agent from d9-waiting-list-tests.md: the waiting list and the preferences box over the pipe, on temp homes with real git; never the real profile, home, keychain or global git config, and no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harness favours plain formatting"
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
    clippy::type_complexity,
    dead_code,
    reason = "the A3 harness serves its own target; this one uses part of it"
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

#[expect(dead_code, reason = "the memory crate's M2 tests use the rest")]
#[path = "../../../memory/tests/m2/build.rs"]
mod build;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/h.rs"]
mod h;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/nodes.rs"]
mod nodes;

#[path = "../m3_1/c.rs"]
#[expect(dead_code, reason = "M3's target uses the rest")]
mod c;
#[path = "../m3_1/fix.rs"]
#[expect(dead_code, reason = "M3's target uses the rest")]
mod fix;
#[path = "../m3_1/w.rs"]
#[expect(dead_code, reason = "M3's target uses the rest")]
mod w;

mod x;

mod box_saves;
mod remember;
mod running;
mod starts;
mod tool_keys;
mod wire;
