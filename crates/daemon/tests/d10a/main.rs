//! D10a on the whole daemon, written by the test agent from d10a-note-and-undo-tests.md: the methods, consent and settings, the pushes, the stop, reject and undo, a chat's delete with what goes with it, over the pipe on temp homes with a fake PC, clock and transport; never the real home, key or registry, and no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "the shared harness favours plain formatting, and a case's rows stay together, as in its table"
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
mod home;
/// D1's lab, with the names that D10a's fixtures take from D3's.
mod lab {
    pub use crate::d3::{by_user, name};
    pub use crate::home::*;
}
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1/nodes.rs"]
mod nodes;
#[expect(dead_code, reason = "the memory crate's M1 tests use the rest")]
#[path = "../../../memory/tests/m1_write/own.rs"]
mod own;

#[expect(dead_code, reason = "memory's targets use the rest")]
#[path = "../../../memory/tests/m2/build.rs"]
mod build;
#[expect(dead_code, reason = "D10a's target of the dream crate uses the rest")]
#[path = "../../../dream/tests/d10a/cast.rs"]
mod cast;
#[expect(dead_code, reason = "D3's target uses the rest")]
#[path = "../../../dream/tests/d3/lab.rs"]
mod d3;
#[expect(dead_code, reason = "memory's targets use the rest")]
#[path = "../../../memory/tests/d3/gold.rs"]
mod gold;
#[expect(dead_code, reason = "memory's targets use the rest")]
#[path = "../../../memory/tests/m2/judge.rs"]
mod judge;
#[expect(dead_code, reason = "memory's targets use the rest")]
#[path = "../../../memory/tests/d3/mem.rs"]
mod mem;
/// D3's own target checks each night it builds; here the daemon builds it.
mod must {
    pub const fn hold(_: &crate::d3::Night, _: &crate::d3::Out) {}
}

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

#[expect(dead_code, reason = "D6's target uses the rest")]
#[path = "../d6/fc.rs"]
mod fc;
#[expect(dead_code, reason = "D6's target uses the rest")]
#[path = "../d6/script.rs"]
mod script;
#[expect(dead_code, reason = "D6's target uses the rest")]
#[path = "../d6/tf.rs"]
mod tf;
#[expect(dead_code, reason = "D6's target uses the rest")]
#[path = "../d6/w.rs"]
mod w;

#[expect(dead_code, reason = "D8's target uses the rest")]
#[path = "../../../dream/tests/d8/led.rs"]
mod led;
#[expect(
    dead_code,
    clippy::type_complexity,
    reason = "D8's target uses the rest, and allows it"
)]
#[path = "../../../dream/tests/d8/model.rs"]
mod model;

mod n;
mod page;
mod x;

mod card;
mod chat;
mod cuts;
mod folders;
mod helps;
mod notes;
mod reads;
mod real;
mod reject;
mod settings;
mod switched;
mod tool_key;
mod undo;
mod withheld;
