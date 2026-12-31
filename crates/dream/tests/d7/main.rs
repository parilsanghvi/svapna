//! D7 tests: scores, fading and stale memories (T-D7-01 to 64), written by the test agent from d7-scores-tests.md; no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../../../memory/tests/m2/build.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod build;
#[path = "../../../memory/tests/d3/gold.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod gold;
#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../../../memory/tests/m2/judge.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod judge;
#[path = "../../../memory/tests/d3/mem.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod mem;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../../../memory/tests/m2/oracle.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod oracle;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;

#[path = "../d3/gen_memory.rs"]
#[expect(dead_code, reason = "the d3 target uses the rest")]
mod gen_memory;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "the d1 target uses the rest")]
mod home;
#[path = "../d3/lab.rs"]
#[expect(dead_code, reason = "the d3 target uses the rest")]
mod lab;
#[path = "../d3/must.rs"]
mod must;
#[path = "../d3/night_d.rs"]
#[expect(dead_code, reason = "the d3 target uses the rest")]
mod night_d;
#[path = "../d3/raw.rs"]
#[expect(dead_code, reason = "the d3 target uses the rest")]
mod raw;
#[path = "../d3_night/rig.rs"]
#[expect(dead_code, reason = "the d3_night target uses the rest")]
mod rig;
#[path = "../d3_night/user.rs"]
#[expect(dead_code, reason = "the d3_night target uses the rest")]
mod user;

mod fold;
mod house;
mod model;
mod real;
mod world;

mod acts;
mod built;
mod decay;
mod fading;
mod golden;
mod looks;
mod nights;
mod order;
mod places;
mod points;
mod random;
mod report;
mod stale;
