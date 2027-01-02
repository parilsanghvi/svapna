//! B8 store tests (T-PC-NN), written by the test agent from b8-pictures-tests.md: a picture's file and record, a cut at any moment, links, held files and deletes.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(
    dead_code,
    reason = "the P1.2 support serves its own target; this one uses part of it"
)]
#[path = "../p1_2/support.rs"]
mod support;

mod crash;
mod p;

mod a_files;
mod b_deletes;
