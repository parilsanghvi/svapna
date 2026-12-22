//! Starts on large repos (T-M1-125, 176); this file's name makes them begin first, beside the rest.

use std::time::Instant;

use svapna_memory::{CommitId, StateName};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

/// A scope's root and this many nodes, each opened by the root or by a node before it.
fn scope(folder: &str, root: &str, first: usize, count: usize) -> Vec<Change> {
    const OPENS: usize = 8;
    let opened = |by: usize| -> Vec<String> {
        let all = by * OPENS..((by + 1) * OPENS).min(count);
        all.map(|n| format!("{:08}", first + n)).collect()
    };
    let with_links = |text: &str, by: usize| {
        let to = opened(by);
        let to: Vec<&str> = to.iter().map(String::as_str).collect();
        links(text, &to)
    };
    let mut files = vec![put_file(&format!("{folder}/root.md"), with_links(root, 0))];
    for n in 0..count {
        let id = format!("{:08}", first + n);
        let mut text = with_links(&node(&id, "NODE-TEXT-94"), n + 1);
        if folder != "user" {
            text = with_line(&text, "scope", "scope = \"project\"\n");
            text = with_line(&text, "kind", "kind = \"projectPointer\"\n");
        }
        files.push(put_file(&format!("{folder}/nodes/{id}.md"), text));
    }
    files
}

/// MR-5000: 10 projects of 480 nodes and 200 user nodes.
fn mr_5000(lab: &Lab) -> CommitId {
    let mut files = scope("user", ROOT_USER, 0, 200);
    for n in 0..10 {
        let folder = format!("projects/{n:08x}{}", &PA[8..]);
        files.extend(scope(&folder, ROOT_PROJECT, 200 + n * 480, 480));
    }
    lab.import(&[NewCommit::new(From::Nothing, "many", files)])[0]
}

#[test]
fn t125_how_long_the_start_check_takes() {
    let lab = Lab::trusted("many");
    let commit = mr_5000(&lab);
    lab.set_live(commit);
    lab.record(Some(commit), None);
    let times = [(); 3].map(|()| {
        let began = Instant::now();
        let mem = lab.open();
        mem.assert_ok("5,000 nodes", commit);
        let took = began.elapsed();
        assert_eq!(mem.hook.take()[0].files.len(), 5_011);
        took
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
    let mem = lab.opening().stub().open();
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
