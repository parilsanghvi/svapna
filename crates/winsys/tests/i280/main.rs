//! Processes created inside their jobs (issue 280): the cases of docs/specs/i280-process-starts-tests.md.
#![expect(
    unsafe_code,
    reason = "the inheritance case marks handles inheritable on purpose (winsys tests may use unsafe, P1.0 M2)"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "tests start their own processes, and Rust's Command is the reference"
)]

mod child;
mod command;
mod h;
mod jobs;
mod kills;
mod statics;
