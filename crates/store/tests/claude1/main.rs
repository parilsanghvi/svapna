//! Claude C1 and C4 store tests (T-C1-18 to 20 and 25, T-C4-27, 28 and 34), written by the test agent from claude1-neutral-tests.md and claude4-switching-tests.md; every store is rooted at its own temp folder.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../p1_2/support.rs"]
#[expect(dead_code, reason = "P1.2's target uses the rest")]
mod support;

/// `support` names the crash helper; nothing here starts it.
mod crash {
    pub fn run_role(role: &str, _: &std::path::Path, _: &str) {
        panic!("no helper here: {role}");
    }
}

mod meter;
mod names;
