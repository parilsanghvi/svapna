//! Daily limits in the agent's loop, written by the test agent from usage-and-limits-tests.md (T-USE-01 to 03, 10, 12 to 15, 25 to 28, 30 and 32): real runs of `run_task` with Claude's client over CL and Gemini's over a scripted transport; no network and no real key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::type_complexity,
    reason = "the cases keep their rows together, the shared P1.4 fixture plain formatting"
)]

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[path = "../claude4/gemini.rs"]
mod gemini;
#[expect(dead_code, reason = "the O7 target uses the rest of the script")]
#[path = "../o7/script.rs"]
mod gm;
#[expect(dead_code, reason = "the C4 target uses the rest of the play")]
#[path = "../claude4/play.rs"]
mod play;
#[expect(dead_code, reason = "the C3 target uses the rest of the rig")]
#[path = "../claude3/rig.rs"]
mod rig;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[path = "../claude4/sound.rs"]
mod sound;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/turns.rs"]
mod turns;

mod limited;

mod ends;
mod on;
mod stop;
mod words;
