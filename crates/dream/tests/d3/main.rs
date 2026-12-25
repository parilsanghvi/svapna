//! D3 tests of the step that turns one night into changes of memory (T-D3-16 to 34, 39, 44, 45, 46, 49, 51, 60, 64, 65, 68 to 81, 84), written by the test agent from d3-memory-changes-tests.md: trees in memory, with no git, no daemon and no model call.
#![expect(
    clippy::disallowed_methods,
    reason = "one test starts this program again"
)]

#[path = "../../../memory/tests/m2/build.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod build;
#[path = "../../../memory/tests/d3/gold.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod gold;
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

/// What the borrowed modules need of memory's own lab.
mod h {
    use svapna_memory::Hash;

    pub fn hash_of(hex: &str) -> Hash {
        Hash::parse(hex).unwrap_or_else(|| panic!("not an id: {hex}"))
    }
}

mod lab;
mod must;
mod night_d;
mod raw;

mod approved;
mod changed;
mod children;
mod earlier;
mod evidence;
mod fresh;
mod gen_memory;
mod golden;
mod index;
mod never;
mod pure;
mod random;
mod refused;
mod room;
mod root;
mod size;
mod stale;
mod users;
mod waiting;
