//! Starts on large repos (T-M1-125, 176); this file's name makes them begin first, beside the rest.

use std::time::Instant;

use svapna_memory::StateName;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

#[test]
fn t125_how_long_the_start_check_takes() {
    let lab = Lab::trusted("many");
    let changes = (0..5_000)
        .map(|n| {
            let id = format!("{n:08}");
            put_file(&format!("user/nodes/{id}.md"), node(&id, "NODE-TEXT-94"))
        })
        .collect();
    let commit = lab.import(&[NewCommit::new(From::At(lab.mem.commit), "many", changes)])[0];
    lab.set_live(commit);
    lab.record(Some(commit), None);
    let times = [(); 3].map(|()| {
        let began = Instant::now();
        let mem = lab.open();
        mem.assert_ok("5,000 nodes", commit);
        began.elapsed()
    });
    println!("starts on 5,000 nodes: {times:?}");
}

#[test]
fn t176_a_trusted_commit_has_no_budget() {
    let lab = Lab::trusted("over-budget");
    let filler = "x".repeat(65_000 - node("00000000", "").len());
    let big = (0..1_050)
        .map(|n| {
            let id = format!("{n:08}");
            put_file(&format!("user/nodes/{id}.md"), node(&id, &filler))
        })
        .collect();
    let new = NewCommit::new(From::At(lab.mem.commit), "big", big);
    let base = lab.import(&[new])[0];
    lab.set_live(base);
    lab.record(Some(base), None);
    let mem = lab.open();
    mem.assert_ok("over the budget", base);
    let checked = mem.hook.take();
    assert_eq!(checked.len(), 1);
    assert!(checked[0].files.len() > 1_050);

    let commit = lab.outside();
    lab.record(Some(base), Some((commit, base)));
    let status = mem.repo.recheck(None);
    assert_eq!((status.state, status.last), (StateName::Ok, Some(commit)));
    lab.assert_recorded("a cut write on it", Some(commit), None);
}
