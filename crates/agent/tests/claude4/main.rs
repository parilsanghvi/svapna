//! Claude C4 agent tests, written by the test agent from claude4-switching-tests.md: real runs of `run_task` whose chat changes its model, with Claude's client over CL and Gemini's over a scripted transport whose requests are held against Gemini's rules; no network and no real key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::similar_names,
    clippy::type_complexity,
    reason = "the cases favour short names and rows kept together, the shared P1.4 fixture plain formatting"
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
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/turns.rs"]
mod turns;

mod gemini;
mod play;
mod sound;

mod days;
mod limits;
mod past;
mod resumes;
mod running;
mod steps;
