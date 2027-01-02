//! Daily limits in the store (T-USE-04 to 11, 13, 16, 19 to 24, 36, 37, 48, 49, 60, 70), written by the test agent from usage-and-limits-tests.md; every store is rooted at its own temp folder.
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

mod rig;

mod any;
mod days;
mod dreams;
mod file;
mod limit;
mod meter;
mod places;
mod source;
mod year;
