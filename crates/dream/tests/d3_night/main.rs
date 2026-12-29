//! D3 tests of one whole night over a real memory (T-D3-24, 35 to 38, 40 to 43, 47, 48, 50, 52, 53, 58, 59, 65, 86), written by the test agent from d3-memory-changes-tests.md: real git on temp homes, never the real profile, home or global git config, and no model call.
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
mod night_d;
#[path = "../d3/raw.rs"]
#[expect(dead_code, reason = "the d3 target uses the rest")]
mod raw;

mod rig;
mod stop;
mod user;

mod after;
mod cuts;
mod diagnostics;
mod door;
mod fresh;
mod golden;
mod held;
mod ids;
mod meanwhile;
mod random;
mod references;
mod refused;
mod secrets;
mod there;
mod wider;
