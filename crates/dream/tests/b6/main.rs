//! Daily limits in a dream, written by the test agent from usage-and-limits-tests.md: T-USE-37 to 46, 68 and 69 over the real caller and both providers' clients, with scripted answers, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "D1's target uses the rest")]
mod lab;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;

#[path = "../d6/facts.rs"]
#[expect(dead_code, reason = "D6's target uses the rest")]
mod facts;
#[path = "../d6/rig.rs"]
#[expect(dead_code, reason = "D6's target uses the rest")]
mod rig;
#[path = "../d6/tf.rs"]
#[expect(dead_code, reason = "D6's target uses the rest")]
mod tf;

#[path = "../claude1/both.rs"]
#[expect(dead_code, reason = "Claude C8's tests use the rest")]
mod both;
#[path = "../../../provider/tests/claude2/cl.rs"]
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
mod cl;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod pc;

mod night;
mod now;
mod share;
mod skeptic;
mod small;
mod under_way;
mod wait;
