//! M1 PR2 tests (T-M1-NN), written by the test agent from m1-memory-repo-tests.md: memory's paths, file formats and reads, on temp homes with real git, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(dead_code, reason = "the m1_write target uses the rest")]
mod h;
mod nodes;

mod caps;
mod deadlines;
mod faults;
mod format;
mod format_refused;
mod history;
mod layout;
mod live;
mod reads;
mod statics;
mod tombstones;
