//! Lab folders for the P2.3 lab root (P1.0 C24.11): T-P1.0-217 and 218 for `Lab`.

use std::path::Path;

use crate::h::Lab;
use crate::lab;

#[path = "../p1_4/lab_cases.rs"]
mod cases;

fn make(candidate: &Path) -> cases::Made {
    let l = Lab::in_base(&lab::choose(candidate), "labcase");
    (l.root.clone(), Box::new(l))
}

const LAB: cases::Maker<'static> = cases::Maker {
    prefix: "svp23-",
    make: &make,
};

#[test]
fn t_p1_0_217_lab_no_git_goes_to_target_lab() {
    cases::t217(&LAB);
}

#[test]
fn t_p1_0_218_lab_git_entry_goes_to_system_temp() {
    cases::t218(&LAB);
}

#[test]
fn t_p1_0_217_lab_uses_the_process_lab() {
    cases::uses_base(&LAB, &|| {
        let l = Lab::new("labbase");
        (l.root.clone(), Box::new(l))
    });
}
