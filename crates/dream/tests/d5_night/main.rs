//! D5 tests of what an accepted claim becomes: the bench, promotion, the user's own memories, conflicts and the night's one commit (T-D5-42 to 64, 67 to 73, and the file's rows of 27, 30, 32, 33, 36, 39 and 40), written by the test agent from d5-debate-tests.md: scripted answers, real git on temp homes, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table"
)]

#[path = "../../../memory/tests/m2/build.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod build;
#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "D1's target uses the rest")]
mod lab;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;
#[path = "../d2/rec.rs"]
#[expect(dead_code, reason = "D2's target uses the rest")]
mod rec;

#[path = "../d5/cast.rs"]
#[expect(dead_code, reason = "the d5 target uses the rest")]
mod cast;
#[path = "../d5/rig.rs"]
#[expect(dead_code, reason = "the d5 target uses the rest")]
mod rig;
#[path = "../d5/say.rs"]
#[expect(dead_code, reason = "the d5 target uses the rest")]
mod say;

mod eve;
mod mind;

mod against;
mod conflicts;
mod days;
mod files;
mod late_yes;
mod note_and_undo;
mod one_commit;
mod pages;
mod pairs;
mod ready;
mod remembered;
mod returns;
mod said_again;
mod shared;
mod statics;
mod stories;
mod stuck;
mod taken_back;
mod traps;
mod trial_pages;
mod unreadable;
mod warnings;
