//! Lab folders for the fixture root (P1.0 C24.11): T-P1.0-217 and 218 for `Root`.

use std::path::Path;

use crate::fixture::{Root, lab};

#[path = "lab_cases.rs"]
mod cases;

fn make(candidate: &Path) -> cases::Made {
    let r = Root::in_base(&lab::choose(candidate), "labcase");
    (r.path.clone(), Box::new(r))
}

const ROOT: cases::Maker<'static> = cases::Maker {
    prefix: "svapna-p14-",
    make: &make,
};

#[test]
fn t_p1_0_217_root_no_git_goes_to_target_lab() {
    cases::t217(&ROOT);
}

#[test]
fn t_p1_0_218_root_git_entry_goes_to_system_temp() {
    cases::t218(&ROOT);
}

#[test]
fn t_p1_0_217_root_uses_the_process_lab() {
    cases::uses_base(&ROOT, &|| {
        let r = Root::new("labbase");
        (r.path.clone(), Box::new(r))
    });
}
