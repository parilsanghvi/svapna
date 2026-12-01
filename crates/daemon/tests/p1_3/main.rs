//! P1.3 daemon integration tests: in-process daemons with an in-memory key store (D2), never Credential Manager.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(
    dead_code,
    reason = "the harness is shared with the p1_3_log binary, which uses the leak-sweep helpers"
)]
mod support;

mod keys;
