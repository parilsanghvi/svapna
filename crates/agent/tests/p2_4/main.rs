//! P2.4 library tests (T-P2.4-NN), written by the test agent from p2.4-tools-permissions-tests.md: the edit matcher, `edit_file` and `write_file` on their judged paths, leftover temporary files, and the rules book; fixtures under `%TEMP%`, never the real profile or home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::assert_is_empty,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::type_complexity,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
mod h;

mod a_edit;
mod b_files;
mod c_rules;
