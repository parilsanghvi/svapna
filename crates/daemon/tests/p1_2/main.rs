//! P1.2 daemon integration tests: project identity and config warnings over
//! the pipe, start-up clean-up, and the daemon's git environment, written by
//! the test agent from docs/specs/p1.2-storage-tests.md. Each test names its
//! case id (T-P1.2-NN). Every daemon runs with its own temp `SVAPNA_HOME`;
//! the real `~/.svapna` and any real daemon are never touched.

#[path = "../p1_1/support.rs"]
#[expect(dead_code, reason = "the P1.1 harness is shared; P1.2 uses part of it")]
mod support;

mod pipe;
mod startup;
