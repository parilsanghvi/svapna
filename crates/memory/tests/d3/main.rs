//! D3 tests of memory (T-D3-01 to 15, 62, 63, 66, 82, 83), written by the test agent from d3-memory-changes-tests.md: memory file format 2 and the checks on a dream's write, on trees in memory, and with real git on temp homes.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "the cases name their files by letter and number"
)]

#[path = "../m2/build.rs"]
#[expect(dead_code, reason = "the m2 target uses the rest")]
mod build;
#[path = "../m1/h.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod h;
#[path = "../m2/judge.rs"]
#[expect(dead_code, reason = "the m2 target uses the rest")]
mod judge;
#[path = "../m2/lab.rs"]
#[expect(dead_code, reason = "the m2 target uses the rest")]
mod lab;
#[path = "../m1/nodes.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod nodes;
#[path = "../m2/oracle.rs"]
#[expect(dead_code, reason = "the m2 target uses the rest")]
mod oracle;

mod gold;
mod mem;

mod content;
mod dream;
mod format;
mod hashes;
mod heading;
mod kept;
mod limits;
mod random;
mod wake;
mod writes;
