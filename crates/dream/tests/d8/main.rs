//! D8 tests of what is recorded of tasks and dreams, and of the numbers made from it (T-D8-01 to 28), written by the test agent from d8-is-it-helping-tests.md: a model of its own for every number, real git on temp homes, no network and no paid call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table, and are built from plain text"
)]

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
#[expect(dead_code, reason = "D3's target uses the rest")]
mod gen_memory;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "D1's target uses the rest")]
mod home;
#[path = "../d3/must.rs"]
#[expect(dead_code, reason = "D3's target uses the rest")]
mod must;
#[path = "../d3/night_d.rs"]
mod night_d;
#[path = "../d3/lab.rs"]
#[expect(dead_code, reason = "D3's target uses the rest")]
mod night_lab;
#[path = "../d3/raw.rs"]
#[expect(dead_code, reason = "D3's target uses the rest")]
mod raw;
#[path = "../d2/rec.rs"]
#[expect(dead_code, reason = "D2's target uses the rest")]
mod rec;
#[path = "../d3_night/rig.rs"]
#[expect(dead_code, reason = "D3's target uses the rest")]
mod rig;
#[path = "../d3_night/user.rs"]
#[expect(dead_code, reason = "D3's target uses the rest")]
mod user;

/// D1's lab and D3's as one, since the helpers of both ask for `crate::lab`.
mod lab {
    pub use crate::home::*;
    pub use crate::night_lab::*;

    pub use crate::build::full;
    pub use crate::home::{CH1, TK1};
    pub use crate::night_lab::{NEW, bench, day, score, strike};
}

mod led;
mod model;
mod night;
mod pc;

mod calls;
mod eight;
mod events;
mod kept;
mod lists;
mod quiet;
mod random;
mod rates;
mod starts;
mod statics;
mod table;
mod tasks;
mod users;
mod whole;
mod windows;
