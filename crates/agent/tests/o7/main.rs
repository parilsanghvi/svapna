//! O7 loop tests (T-O7-NN), written by the test agent from o7-onboarding-run-tests.md: the onboarding run driven through `run_task` on the real provider over a scripted transport; no network and no key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting and one case per function"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;

mod fix;
mod scan;
mod script;
mod world;

mod d_reads;
mod limits;
mod n_meta;
mod r_end;
mod r_run;
mod t_chars;
mod t_proposal;
mod x_listing;
