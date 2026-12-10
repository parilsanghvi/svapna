//! Perf PR 2C Z6.7 (T-PERF-111 to 115): within one copy-in each clone folder is created once; a failed creation fails as today; a folder removed mid-copy fails the prepare. 111 compares with main's GOLD; the rest need the `test-support` seams.

use crate::gold;
use crate::h::*;
use crate::z6::*;

const README: (&str, &[u8]) = ("README.md", b"readme\n");

/// A checkout with `README` and `tracked` committed.
fn dirs_lab(label: &str, tracked: &[(&str, &[u8])]) -> Lab {
    let lab = Lab::new(label);
    let mut files: Vec<(&str, &[u8])> = vec![README];
    files.extend_from_slice(tracked);
    base_repo(&lab, &files);
    lab
}

/// The checkout of a T-PERF-111 row, changed and ready for `prepare`.
fn dirs_checkout(name: &str) -> Lab {
    match name {
        "a-many-in-one-new-folder" => {
            let lab = dirs_lab("d111a", &[]);
            for i in 0..2000 {
                put(
                    &lab.repo,
                    &format!("new/f{i:04}.txt"),
                    format!("file {i}\n"),
                );
            }
            lab
        }
        "c-nested-new-folders" => {
            let lab = dirs_lab("d111c", &[]);
            for k in 0..100 {
                for j in 0..5 {
                    put(
                        &lab.repo,
                        &format!("d{k:03}/a/b/c/d/e/f{j}.txt"),
                        format!("{k} {j}\n"),
                    );
                }
            }
            lab
        }
        "d-multi-level-and-sibling" => {
            let lab = dirs_lab("d111d", &[]);
            put(&lab.repo, "a/b/c/d/f.txt", "deep\n");
            put(&lab.repo, "a/b/g.txt", "sibling\n");
            lab
        }
        "e-two-in-one-new-folder" => {
            let lab = dirs_lab("d111e", &[]);
            put(&lab.repo, "n/one.txt", "1\n");
            put(&lab.repo, "n/two.txt", "2\n");
            lab
        }
        "f-case-different-folder" => {
            let lab = dirs_lab("d111f", &[("Docs/x.txt", b"x\n")]);
            put(&lab.repo, "docs/y.txt", "y\n");
            put(&lab.repo, "Docs/x.txt", "x changed\n");
            lab
        }
        "g-long-path" => {
            let lab = dirs_lab("d111g", &[]);
            let deep = (0..9)
                .map(|i| format!("long-folder-name-of-thirty-char-{i}"))
                .collect::<Vec<_>>()
                .join("/");
            put(&lab.repo, &format!("{deep}/f.txt"), "long\n");
            put(&lab.repo, &format!("{deep}/g.txt"), "long too\n");
            lab
        }
        "h-empty-file" => {
            let lab = dirs_lab("d111h", &[]);
            put(&lab.repo, "e/empty.txt", "");
            lab
        }
        "i-copies-and-deletes" => {
            let lab = dirs_lab(
                "d111i",
                &[("m/gone.txt", b"gone\n"), ("m/stay.txt", b"stay\n")],
            );
            std::fs::remove_file(lab.repo.join("m/gone.txt")).expect("delete");
            put(&lab.repo, "m/stay.txt", "changed\n");
            put(&lab.repo, "m/new.txt", "new\n");
            put(&lab.repo, "m2/new2.txt", "new two\n");
            lab
        }
        other => panic!("no row {other}"),
    }
}

/// T-PERF-111: the copy-in output of a row equals main's.
fn dirs_row(name: &str) {
    let lab = dirs_checkout(name);
    let rec = prepare_done(&lab, &lab.chat());
    ready_clone(&rec);
    gold::same(&format!("111-{name}"), &copyout(&lab, &rec));
}

rows! {
    dirs_row:
    perf111_a("a-many-in-one-new-folder");
    perf111_c("c-nested-new-folders");
    perf111_d("d-multi-level-and-sibling");
    perf111_e("e-two-in-one-new-folder");
    perf111_f("f-case-different-folder");
    perf111_g("g-long-path");
    perf111_h("h-empty-file");
    perf111_i("i-copies-and-deletes");
}

/// T-PERF-111 (b): 1,000 modified files in one existing folder, the tree of T-PERF-89 h, equals main's.
#[test]
fn perf111_b_many_in_existing_folder() {
    let lab = crate::perf_status::checkout("h-many-in-one-folder");
    let rec = prepare_done(&lab, &lab.chat());
    ready_clone(&rec);
    gold::same("111-b-many-in-existing-folder", &copyout(&lab, &rec));
}

#[cfg(feature = "test-support")]
mod seams {
    use std::cell::{Cell, RefCell};
    use std::io;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use svapna_agent::seams;
    use svapna_protocol::WorkspaceState;

    use super::*;

    const MIB: usize = 1024 * 1024;

    /// The marked parents as paths relative to the clone, sorted.
    fn marked_rel(clone: &Path) -> Vec<String> {
        let mut out: Vec<String> = seams::take_marked_dirs()
            .iter()
            .map(|p| {
                p.strip_prefix(clone)
                    .unwrap_or_else(|_| panic!("{} is not under {}", p.display(), clone.display()))
                    .display()
                    .to_string()
                    .replace('\\', "/")
            })
            .collect();
        out.sort();
        out
    }

    fn clone_with(rel: &str, svwt: &Path) -> Option<PathBuf> {
        std::fs::read_dir(svwt)
            .ok()?
            .filter_map(Result::ok)
            .map(|e| e.path().join(rel))
            .find(|p| p.exists())
    }

    /// T-PERF-112: one `create_dir_all` per distinct parent of a copied file.
    #[test]
    fn perf112_one_create_per_distinct_parent() {
        let mut rows: Vec<(&str, Lab, Vec<String>)> = Vec::new();
        rows.push((
            "a",
            dirs_checkout("a-many-in-one-new-folder"),
            vec!["new".into()],
        ));
        rows.push((
            "b",
            crate::perf_status::checkout("h-many-in-one-folder"),
            vec!["big".into()],
        ));
        let mut c: Vec<String> = (0..100).map(|k| format!("d{k:03}/a/b/c/d/e")).collect();
        c.sort();
        rows.push(("c", dirs_checkout("c-nested-new-folders"), c));
        rows.push((
            "d",
            dirs_checkout("d-multi-level-and-sibling"),
            vec!["a/b".into(), "a/b/c/d".into()],
        ));
        rows.push(("e", crate::perf_status::checkout("no-change"), vec![]));
        let root = dirs_lab("d112f", &[]);
        put(&root.repo, "r1.txt", "1\n");
        put(&root.repo, "r2.txt", "2\n");
        rows.push(("f", root, vec![String::new()]));
        for (name, lab, want) in rows {
            let _ = seams::take_copy_counts();
            let _ = seams::take_marked_dirs();
            let rec = prepare_done(&lab, &lab.chat());
            let clone = ready_clone(&rec);
            let counts = seams::take_copy_counts();
            let got = marked_rel(&clone);
            let mut want = want;
            want.sort();
            assert_eq!(got, want, "{name}: the marked parents");
            assert_eq!(
                counts.create_dir_all,
                want.len() as u64,
                "{name}: one call per distinct parent, not per file"
            );
        }
    }

    /// T-PERF-113: a failing `create_dir_all` fails the prepare and the parent stays unmarked.
    #[test]
    fn perf113_failed_create_fails_and_stays_unmarked() {
        let lab = dirs_lab("d113", &[]);
        put(&lab.repo, "a-good/ok.txt", "ok\n");
        put(&lab.repo, "z-bad/x.txt", "x\n");
        put(&lab.repo, "z-bad/y.txt", "y\n");
        let _ = seams::take_copy_counts();
        let _ = seams::take_marked_dirs();
        let seen = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let s = Rc::clone(&seen);
        seams::set_dir_create_fault(Some(Box::new(move |dir| {
            s.borrow_mut().push(dir.to_path_buf());
            dir.ends_with("z-bad")
                .then(|| io::Error::other("injected: cannot create the folder"))
        })));
        let rec = prepare_done(&lab, &lab.chat());
        seams::set_dir_create_fault(None);
        assert_eq!(rec.state, WorkspaceState::Failed, "{rec:?}");
        assert!(
            rec.message
                .as_deref()
                .is_some_and(|m| m.contains("injected: cannot create the folder")),
            "{rec:?}"
        );
        assert!(rec.path.is_none());
        let marked: Vec<String> = seams::take_marked_dirs()
            .iter()
            .map(|p| {
                p.file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            })
            .collect();
        assert_eq!(marked, ["a-good"], "the failed parent is not marked");
        let tried = seen.borrow();
        assert_eq!(tried.len(), 2, "{tried:?}");
        assert!(tried[0].ends_with("a-good") && tried[1].ends_with("z-bad"));
        assert_eq!(seams::take_copy_counts().create_dir_all, 2);
        assert!(std::fs::read_dir(&lab.svwt).map_or(true, |mut d| d.next().is_none()));
    }

    /// Runs `prepare` with a chunk hook that removes the clone's `remove` folder when `when` is about to be read.
    fn removed_mid_copy(
        lab: &Lab,
        when: &'static str,
        remove: &'static str,
    ) -> svapna_store::WorkspaceRecord {
        let svwt = lab.svwt.clone();
        let done = Rc::new(Cell::new(false));
        let d = Rc::clone(&done);
        seams::set_copy_chunk_hook(Some(Box::new(move |src, copied| {
            if !d.get() && copied == 0 && src.ends_with(when) {
                let dir = clone_with(remove, &svwt).expect("the clone's folder");
                std::fs::remove_dir_all(dir).expect("remove the folder");
                d.set(true);
            }
        })));
        let rec = prepare_done(lab, &lab.chat());
        seams::set_copy_chunk_hook(None);
        assert!(done.get(), "the folder was never removed");
        rec
    }

    /// T-PERF-114: a parent removed after it was made fails the prepare (W7) and is not recreated.
    #[test]
    fn perf114_parent_removed_mid_copy() {
        for (tag, tracked, when, remove) in [
            ("a-new-folder", false, "b.txt", "n"),
            ("b-existing-folder", true, "b.txt", "src"),
        ] {
            let lab = if tracked {
                dirs_lab("d114b", &[("src/a.txt", b"a\n"), ("src/b.txt", b"b\n")])
            } else {
                dirs_lab("d114a", &[])
            };
            let folder = if tracked { "src" } else { "n" };
            put(&lab.repo, &format!("{folder}/a.txt"), "a changed\n");
            put(&lab.repo, &format!("{folder}/b.txt"), "b changed\n");
            let _ = seams::take_copy_counts();
            let rec = removed_mid_copy(&lab, when, remove);
            assert_eq!(rec.state, WorkspaceState::Failed, "{tag}: {rec:?}");
            assert!(rec.path.is_none(), "{tag}");
            assert!(rec.message.is_some(), "{tag}");
            assert_eq!(
                seams::take_copy_counts().create_dir_all,
                1,
                "{tag}: the folder was not made again"
            );
            assert!(
                std::fs::read_dir(&lab.svwt).map_or(true, |mut d| d.next().is_none()),
                "{tag}: the partial clone is deleted"
            );
        }
    }

    /// T-PERF-114 (d): removing a folder no later file needs does not fail the prepare.
    #[test]
    fn perf114_unrelated_parent_removed() {
        let lab = dirs_lab("d114d", &[]);
        put(&lab.repo, "p/a.txt", "a\n");
        put(&lab.repo, "q/b.txt", "b\n");
        let rec = removed_mid_copy(&lab, "b.txt", "p");
        let clone = ready_clone(&rec);
        assert!(!clone.join("p").exists());
        assert_eq!(read(&clone.join("q/b.txt")), b"b\n".to_vec());
    }

    /// T-PERF-114 (e): a streamed file whose parent was removed fails at the rename, and the temp is gone.
    #[test]
    fn perf114_streamed_file_parent_removed() {
        let lab = dirs_lab("d114e", &[]);
        put(&lab.repo, "n/a.txt", "a\n");
        std::fs::write(lab.repo.join("n/big.bin"), vec![7u8; 10 * MIB]).expect("big");
        let rec = removed_mid_copy(&lab, "big.bin", "n");
        assert_eq!(rec.state, WorkspaceState::Failed, "{rec:?}");
        let leftovers: Vec<_> = std::fs::read_dir(&lab.svwt)
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    /// T-PERF-115: the set does not outlive the call; later prepares make their folders again.
    #[test]
    fn perf115_set_does_not_outlive_the_call() {
        let lab = dirs_lab("d115", &[]);
        put(&lab.repo, "n/a.txt", "a\n");
        let calls = || seams::take_copy_counts().create_dir_all;
        let _ = calls();
        let first = prepare_done(&lab, &lab.chat());
        let c1 = ready_clone(&first);
        assert_eq!(calls(), 1);
        let second = prepare_done(&lab, &lab.chat());
        let c2 = ready_clone(&second);
        assert_eq!(calls(), 1);
        assert_eq!(read(&c2.join("n/a.txt")), b"a\n".to_vec());
        std::fs::remove_dir_all(&c1).expect("remove chat 1's clone from outside");
        put(&lab.repo, "n/c.txt", "c\n");
        let third = prepare_done(&lab, &lab.chat());
        let c3 = ready_clone(&third);
        assert_eq!(calls(), 1);
        assert_eq!(read(&c3.join("n/c.txt")), b"c\n".to_vec());
    }
}
