//! P1.2 daemon integration tests; each daemon gets its own temp `SVAPNA_HOME`, never the real `~/.svapna`.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../p1_1/support.rs"]
#[expect(dead_code, reason = "the P1.1 harness is shared; P1.2 uses part of it")]
mod support;

mod pipe;
mod startup;
