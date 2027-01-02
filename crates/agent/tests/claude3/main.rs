//! Claude C3 agent tests, written by the test agent from claude3-agent-tests.md: real runs of `run_task` with Claude's client over CL and Gemini's over a scripted transport, in a folder without git; no network and no real key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared P1.4 fixture builds its text with plain formatting"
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
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;

#[expect(dead_code, reason = "the B5 target uses the rest of the rig")]
mod rig;
mod turns;

mod declines;
mod errors;
mod forms;
mod long;
mod notes;
mod reasoning;
mod texts;
