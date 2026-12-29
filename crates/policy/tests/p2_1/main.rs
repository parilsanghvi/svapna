//! P2.1 policy engine tests (T-P2.1-NNN), written by the test agent from p2.1-policy-tests.md against the public API with a fake resolver; the engine sees no real file system, environment or clock (two cases rerun this test binary as a child process to prove it).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting, row tables and one case per function"
)]

#[expect(dead_code, reason = "each test module uses part of the harness")]
mod support;

mod a01_compound;
mod a02_secrets;
mod a03_nfp;
mod a04_loose;
mod a05_lookalike;
mod a06_fstab;
mod a06_paths;
mod a07_cd;
mod a08_files;
mod a09_unblock;
mod a10_always;
mod a11_powershell;
mod a12_scripts;
mod a13_grammar;
mod a14_fuzz;
mod a15_wire;
mod fuzz_gen;
mod other;
