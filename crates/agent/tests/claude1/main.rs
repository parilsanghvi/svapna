//! Claude C1 agent tests (T-C1-02, 13, 15 to 18, 21, 22, 24, 28), written by the test agent from claude1-neutral-tests.md: real runs of `run_task` over the fake provider, in a folder without git; no network and no key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared P1.4 fixture builds its text with plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the task-boundary target uses the rest")]
#[path = "../task_boundary/support.rs"]
mod past;

mod rig;

mod endings;
mod old;
mod rows;
mod sizes;
