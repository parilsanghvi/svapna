//! P1.3 daemon integration tests (the key through the daemon), written by
//! the test agent from p1.3-provider-tests.md. Each test names its case id
//! (T-P1.3-NN). Every daemon runs in this process through the test-only
//! constructor with its own temp `SVAPNA_HOME`, an in-memory key store (D2)
//! and the fake transport; nothing spawns the real daemon binary or touches
//! the Windows Credential Manager.

#[expect(
    dead_code,
    reason = "the harness is shared with the p1_3_log binary, which uses the leak-sweep helpers"
)]
mod support;

mod keys;
