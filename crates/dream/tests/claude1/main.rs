//! Claude C1 dream tests (T-C1-02, 04, 13, 17, 18, 22, 28) the answer formats of Claude C2 (T-C2-20, 21), and a dream on two providers (T-C8-13 to 30), written by the test agent from claude1-neutral-tests.md, claude2-client-tests.md and claude8-dreams-tests.md: the real caller and reading over scripted transports, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::single_range_in_vec_init,
    clippy::type_complexity,
    reason = "the shared D2 and D4 harnesses favour plain formatting and short declarations"
)]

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
#[path = "../d2/rec.rs"]
#[expect(dead_code, reason = "D2's target uses the rest")]
mod rec;

#[path = "../d4/oracle.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod oracle;
#[path = "../d4/rig.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod reading;
#[path = "../d4/stored.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod stored;
#[path = "../d4/talk.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod talk;

#[path = "../d6/rig.rs"]
#[expect(dead_code, reason = "D6's target uses the rest")]
mod rig;
#[path = "../d6/tf.rs"]
#[expect(dead_code, reason = "D6's target uses the rest")]
mod tf;

mod other;

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod asks;
mod both;
mod c8_ends;
mod c8_price;
mod c8_random;
mod c8_reading;
mod c8_reserve;
mod c8_switch;
mod formats;
mod whole;
