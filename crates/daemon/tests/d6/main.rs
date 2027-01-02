//! D6's tests on the whole daemon, written by the test agent from d6-dream-schedule-tests.md: the facts, the dream's thread, consent, `/dream now`, the status, the exit and the start at login, over the pipe with a fake PC, clock, transport and steps on temp homes; never the real home, key or registry, and no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::type_complexity,
    reason = "the shared harness favours plain formatting, and a case's rows stay together"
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
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/h.rs"]
mod h;
#[expect(dead_code, reason = "D1's target uses the rest")]
#[path = "../../../dream/tests/d1/lab.rs"]
mod lab;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/nodes.rs"]
mod nodes;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1_write/own.rs"]
mod own;

#[expect(
    dead_code,
    clippy::type_complexity,
    reason = "D2's target uses the rest, and allows it"
)]
#[path = "../../../dream/tests/d2/rec.rs"]
mod rec;

#[expect(dead_code, reason = "M3's target uses the rest")]
#[path = "../m3_1/c.rs"]
mod c;

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod fc;
mod script;
mod tf;
mod w;

mod alone;
mod claude;
mod claude4;
mod claude8;
mod commits;
mod consent;
mod ends;
mod facts;
mod limits;
mod login;
mod matches;
mod now;
mod reads;
mod starts;
mod steps_aside;
mod trial;
mod trial_child;
mod trial_rules;
mod wire;
