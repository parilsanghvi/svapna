//! B8 agent tests (T-PC-23, 28, 29, 31, 33 to 35, 37 to 39), written by the test agent from b8-pictures-tests.md: which pictures a request holds, the lines for the others, what they count, and what the other readers are told; no network and no real key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared P1.4 fixture favours plain formatting"
)]

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the O7 target uses the rest of the script")]
#[path = "../o7/script.rs"]
mod gm;
#[expect(dead_code, reason = "the C3 target uses the rest of the rig")]
#[path = "../claude3/rig.rs"]
mod rig;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

mod book;

mod memory;
mod random;
mod readers;
mod runs;
mod which;
