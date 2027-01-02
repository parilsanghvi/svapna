//! B8 daemon tests (T-PC-NN), written by the test agent from b8-pictures-tests.md: pictures over the pipe, on the disk, in the queue and in both providers' requests, with in-process daemons, Claude's client over CL and Gemini's over a scripted transport; no real daemon, key or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "the shared harnesses build their text with plain formatting"
)]

#[expect(
    clippy::type_complexity,
    dead_code,
    reason = "the A3 harness serves its own target"
)]
#[path = "../a3/h.rs"]
mod a3;
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the C4 target uses the rest")]
#[path = "../../../agent/tests/claude4/gemini.rs"]
mod gemini;
#[expect(dead_code, reason = "the O7 target uses the rest of the script")]
#[path = "../../../agent/tests/o7/script.rs"]
mod gm;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/looks.rs"]
mod looks;
#[expect(dead_code, reason = "the cleaner's tests use the rest")]
#[path = "../../../pictures/tests/b8/make.rs"]
mod make;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[expect(dead_code, reason = "the P1.4 harness serves several targets")]
#[path = "../p1_4/support.rs"]
mod support;
#[expect(dead_code, reason = "the agent's C3 tests use the rest")]
#[path = "../../../agent/tests/claude3/turns.rs"]
mod turns;

mod b;
mod sweep;

mod a_take;
mod b_disk;
mod c_queue;
mod d_delete;
mod e_model;
mod f_checks;
