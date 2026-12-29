//! The press: T-i304-14 and 15.

use serde_json::json;
use svapna_agent::workspace::BringOutcome;

use crate::m::*;

/// T-i304-14: a clash without a choice holds the whole change again and nothing is done for the others (P1, P5).
#[test]
fn t14_every_clash_needs_a_choice() {
    let (w, tip, h) = mix("i14");
    let (files, git) = (w.work_snap(), w.git_snap());
    let three: Vec<BringBackChoice> = all(&h, Svapna).into_iter().take(3).collect();
    let ordinary = vec![BringBackChoice {
        path: "src/a.txt".to_owned(),
        keep: Mine,
        mine: w.mine("src/a.txt"),
        theirs: w.in_copy(&tip, "src/a.txt"),
    }];
    for choices in [Vec::new(), three, ordinary] {
        let h = w.is_clash(&w.press(&choices), &[T1], &FOUR, 7, 1);
        assert!(h.repeat, "{choices:?}: stored again");
        assert_eq!(w.work_snap(), files, "NOWRITE");
        w.no_backup_folder("14");
        w.copy_at(&tip, "14");
    }
    assert_eq!(w.recs("bringBackHeld").len(), 1);
    same_snap(&git, &w.git_snap(), "14");
}

/// The clash list with `extra` in its place, in path order.
fn with(extra: &[(&'static str, K)]) -> Vec<(&'static str, K)> {
    let mut list: Vec<(&str, K)> = FOUR
        .into_iter()
        .filter(|(p, _)| extra.iter().all(|(e, _)| e != p))
        .chain(extra.iter().copied())
        .collect();
    list.sort_by_key(|(p, _)| *p);
    list
}

/// T-i304-15 a to e, h: a version that changed after the look is never used, nor is any other choice of that press (P2, V4).
fn t15_stale(row: &str, keep: BringBackKeep, now: &[(&'static str, K)], change: impl FnOnce(&W)) {
    let (w, _, h) = mix(&format!("i15{row}"));
    change(&w);
    let ids: &[&str] = if row == "c" { &[T1, T2] } else { &[T1] };
    let tip = w.newest(ids[ids.len() - 1]);
    let files = w.work_snap();
    let list = with(now);
    let others = u32::from(!list.iter().any(|(p, _)| *p == "src/a.txt"));
    let stale = w.press(&all(&h, keep));
    let fresh = w.is_clash(&stale, ids, &list, 7, others);
    assert_eq!(w.work_snap(), files, "{row}: NOWRITE");
    w.no_backup_folder(row);
    w.copy_at(&tip, row);
    assert!(w.recs("bringBackStarted").is_empty(), "{row}");
    is_brought(&w.press(&all(&fresh, keep)));
    for (path, _) in &list {
        if keep == Mine {
            assert_eq!(files.get(*path), w.work_snap().get(*path), "{row}: {path}");
        } else {
            assert_eq!(w.mine(path), w.in_copy(&tip, path), "{row}: {path}");
        }
    }
    w.agree(&MIX, row);
}

rows! { t15_stale:
    t15_a_edited_mine("a1", Mine, &[], |w| {
        put(&w.lab.repo, "src/b.txt", b_user() + "again\n");
    });
    t15_a_edited_svapna("a2", Svapna, &[], |w| {
        put(&w.lab.repo, "src/b.txt", b_user() + "again\n");
    });
    t15_b_deleted("b", Svapna, &[("src/b.txt", K::Deleted)], |w| rm(&w.co("src/b.txt")));
    t15_c_second_task("c", Svapna, &[], |w| {
        w.next(T2, "done", |c| {
            put(c, "src/b.txt", b_task() + "task two\n");
        });
    });
    t15_d_new_clash("d", Svapna, &[("src/a.txt", K::Changed)], |w| {
        put(&w.lab.repo, "src/a.txt", "user\n");
    });
    t15_e_created("e", Svapna, &[("sub/d.txt", K::Changed)], |w| {
        put(&w.lab.repo, "sub/d.txt", "d by the user\n");
    });
    t15_h_back_to_the_start_mine("h1", Mine, &[], |w| {
        put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    });
    t15_h_back_to_the_start_svapna("h2", Svapna, &[], |w| {
        put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    });
    t15_h2_removed("h3", Svapna, &[("src/new.txt", K::Deleted)], |w| {
        rm(&w.co("src/new.txt"));
    });
}

/// T-i304-15 h: a chosen file put back as it was is still a row when it was the only clash.
#[test]
fn t15_h_only_clash() {
    let w = world("i15h");
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    let h = held(w.press(&[]));
    put(&w.lab.repo, "src/b.txt", numbered("b", 10));
    let stale = w.press(&all(&h, Mine));
    let fresh = w.is_clash(&stale, &[T1], &[("src/b.txt", K::Changed)], 1, 0);
    is_brought(&w.press(&all(&fresh, Mine)));
    assert_eq!(read(&w.co("src/b.txt")), numbered("b", 10).as_bytes());
}

/// T-i304-15 f: a chosen file that is the same by now is done and its choice ignored.
#[test]
fn t15_f_same_by_now() {
    for (row, keep) in [("f1", Mine), ("f2", Svapna)] {
        let (w, _, h) = mix(&format!("i15{row}"));
        put(&w.lab.repo, "src/b.txt", b_task());
        let before = modified(&w.co("src/b.txt"));
        is_brought(&w.press(&all(&h, keep)));
        assert_eq!(modified(&w.co("src/b.txt")), before, "{row}");
        let rec = w.last("broughtBack");
        for field in ["kept", "replaced"] {
            let has = rec
                .get(field)
                .and_then(|v| v.as_array())
                .is_some_and(|v| v.contains(&json!("src/b.txt")));
            assert!(!has, "{row}: {field} {rec:?}");
        }
        assert!(w.backed_up("src/b.txt").is_none(), "{row}");
        w.agree(&MIX, row);
    }
}

/// T-i304-15 g: a new last-write time alone changes nothing.
#[test]
fn t15_g_only_the_time() {
    let (w, _, h) = mix("i15g");
    put(&w.lab.repo, "src/b.txt", b_user());
    is_brought(&w.press(&all(&h, Svapna)));
    assert_eq!(read(&w.co("src/b.txt")), b_task().as_bytes());
}

/// T-i304-15 i: a choice whose own hashes are wrong is never used.
#[test]
fn t15_i_wrong_hashes() {
    let (w, tip, h) = mix("i15i");
    let files = w.work_snap();
    let good = all(&h, Svapna);
    let zero = Some("0".repeat(40));
    for (mine, theirs) in [
        (zero.clone(), good[0].theirs.clone()),
        (good[0].mine.clone(), zero),
        (None, good[0].theirs.clone()),
        (good[0].mine.clone(), None),
    ] {
        let mut choices = good.clone();
        choices[0] = BringBackChoice {
            mine,
            theirs,
            ..good[0].clone()
        };
        w.is_clash(&w.press(&choices), &[T1], &FOUR, 7, 1);
        assert_eq!(w.work_snap(), files, "NOWRITE");
        w.copy_at(&tip, "i");
    }
    is_brought(&w.press(&good));
}

/// T-i304-15 j, k: a choice that fits a file with no clash is followed; one that doesn't fit asks for it too (P2).
#[test]
fn t15_j_choice_without_a_clash() {
    for (row, keep, right) in [
        ("j1", Mine, true),
        ("j2", Svapna, true),
        ("k", Svapna, false),
    ] {
        let (w, tip, h) = mix(&format!("i15{row}"));
        let mut choices = all(&h, Svapna);
        choices.push(BringBackChoice {
            path: "src/a.txt".to_owned(),
            keep,
            mine: if right { w.mine("src/a.txt") } else { None },
            theirs: w.in_copy(&tip, "src/a.txt"),
        });
        let o = w.press(&choices);
        if !right {
            let list = with(&[("src/a.txt", K::Changed)]);
            w.is_clash(&o, &[T1], &list, 7, 0);
            continue;
        }
        let BringOutcome::Brought { chosen, paths, .. } = &o else {
            panic!("{row}: {o:?}")
        };
        if keep == Mine {
            assert_eq!(chosen.kept, s(&["src/a.txt"]));
            assert!(!paths.contains(&"src/a.txt".to_owned()));
            assert_eq!(read(&w.co("src/a.txt")), numbered("a", 10).as_bytes());
            w.is_kept(&tip, &[("src/a.txt", w.mine("src/a.txt"))]);
        } else {
            assert!(chosen.kept.is_empty());
            assert!(!chosen.replaced.contains(&"src/a.txt".to_owned()));
            assert_eq!(read(&w.co("src/a.txt")), a_task().as_bytes());
        }
    }
}
