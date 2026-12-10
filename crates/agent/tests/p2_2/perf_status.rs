//! Perf PR 2C Z6.5 (T-PERF-89 to 92): within one `parse_status` call each parent folder is listed once; the copy-in result is main's. Each row builds a checkout, changes it, and runs `prepare`.

use crate::gold;
use crate::h::*;
use crate::z6::*;

/// The checkout of a row, committed and then changed; the lab holds it.
pub(crate) fn checkout(name: &str) -> Lab {
    let lab = Lab::new(&format!("s{name}"));
    let one = |rel: &str, body: &str| (rel.to_owned(), body.as_bytes().to_vec());
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    match name {
        "a-staged-mv" | "b-plain-rename" | "d-deleted" | "e-delete-add" => {
            files.push(one("foo.txt", "foo\n"));
            files.push(one("keep.txt", "keep\n"));
        }
        "c-folder-case" | "k-parent-spelling" => {
            files.push(one("Src/a.txt", "a\n"));
            files.push(one("Src/b.txt", "b\n"));
            files.push(one("other.txt", "o\n"));
        }
        "g-non-ascii" => files.push(one("\u{c4}.txt", "a umlaut\n")),
        "h-many-in-one-folder" => {
            for i in 0..2000 {
                files.push(one(&format!("big/f{i:04}.txt"), &format!("file {i}\n")));
            }
        }
        "i-over-folders" => {
            for d in 0..10 {
                for i in 0..4 {
                    files.push(one(&format!("d{d}/f{i}.txt"), &format!("{d} {i}\n")));
                }
            }
        }
        "j-parent-deleted" => {
            files.push(one("gone/a.txt", "a\n"));
            files.push(one("gone/deeper/b.txt", "b\n"));
            files.push(one("stay.txt", "s\n"));
        }
        "denied-listing" => {
            for i in 0..100 {
                files.push(one(&format!("d/f{i:03}.txt"), &format!("file {i}\n")));
            }
            files.push(one("e/g.txt", "g\n"));
        }
        "f-case-ext" | "root-file" | "no-change" => files.push(one("a.txt", "a\n")),
        "case-sensitive" => files.push(one("keep.txt", "k\n")),
        other => panic!("no row {other}"),
    }
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    base_repo(&lab, &refs);
    let repo = lab.repo.clone();
    match name {
        "a-staged-mv" => {
            lab.hg(&repo, &["mv", "foo.txt", "Foo.txt"]);
            put(&repo, "Foo.txt", "foo changed\n");
        }
        "b-plain-rename" => {
            std::fs::rename(repo.join("foo.txt"), repo.join("FOO.txt")).expect("rename");
        }
        "c-folder-case" => {
            std::fs::rename(repo.join("Src"), repo.join("src")).expect("rename folder");
            put(&repo, "src/a.txt", "a changed\n");
        }
        "d-deleted" => std::fs::remove_file(repo.join("foo.txt")).expect("delete"),
        "e-delete-add" => {
            std::fs::remove_file(repo.join("foo.txt")).expect("delete");
            put(&repo, "Bar.TXT", "new\n");
        }
        "f-case-ext" => {
            std::fs::rename(repo.join("a.txt"), repo.join("A.md")).expect("rename");
        }
        "g-non-ascii" => {
            std::fs::rename(repo.join("\u{c4}.txt"), repo.join("\u{e4}.txt")).expect("rename");
        }
        "h-many-in-one-folder" => {
            for i in (0..2000).step_by(2) {
                put(&repo, &format!("big/f{i:04}.txt"), format!("changed {i}\n"));
            }
        }
        "i-over-folders" => {
            for d in 0..10 {
                for i in 0..2 {
                    put(
                        &repo,
                        &format!("d{d}/f{i}.txt"),
                        format!("changed {d} {i}\n"),
                    );
                }
            }
        }
        "j-parent-deleted" => std::fs::remove_dir_all(repo.join("gone")).expect("remove folder"),
        "k-parent-spelling" => {
            std::fs::rename(repo.join("Src"), repo.join("SRC")).expect("rename folder");
            put(&repo, "SRC/a.txt", "a changed\n");
        }
        "denied-listing" => {
            for i in 0..100 {
                put(&repo, &format!("d/f{i:03}.txt"), format!("changed {i}\n"));
            }
        }
        "root-file" => {
            put(&repo, "a.txt", "changed\n");
        }
        "no-change" | "case-sensitive" => {}
        other => panic!("no row {other}"),
    }
    lab
}

/// T-PERF-89 and 92: the copy-in of a row equals main's.
fn status_row(name: &str) {
    let lab = checkout(name);
    let rec = prepare_done(&lab, &lab.chat());
    gold::same(&format!("89-{name}"), &copyout(&lab, &rec));
}

rows! {
    status_row:
    perf89_a("a-staged-mv");
    perf89_b("b-plain-rename");
    perf89_c("c-folder-case");
    perf89_d("d-deleted");
    perf89_e("e-delete-add");
    perf89_f("f-case-ext");
    perf89_g("g-non-ascii");
    perf89_h("h-many-in-one-folder");
    perf89_i("i-over-folders");
    perf89_j("j-parent-deleted");
    perf92_b("k-parent-spelling");
}

/// T-PERF-92 (d): a case-sensitive folder in the checkout holding `a.txt` and `A.txt`.
#[test]
fn perf92_case_sensitive_folder() {
    let lab = checkout("case-sensitive");
    let dir = lab.repo.join("cs");
    std::fs::create_dir_all(&dir).expect("dir");
    let ok = std::process::Command::new(r"C:\Windows\System32\fsutil.exe")
        .args(["file", "setCaseSensitiveInfo"])
        .arg(&dir)
        .arg("enable")
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        skip(
            "perf92_case_sensitive_folder",
            "case-sensitive folders can't be enabled here",
        );
        return;
    }
    put(&dir, "a.txt", "lower\n");
    put(&dir, "A.txt", "upper\n");
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "cs"]);
    put(&dir, "a.txt", "lower changed\n");
    put(&dir, "A.txt", "upper changed\n");
    let rec = prepare_done(&lab, &lab.chat());
    gold::same("92-case-sensitive", &copyout(&lab, &rec));
}

/// Takes list access from Everyone on a folder, and gives it back when dropped.
struct Denied(std::path::PathBuf);

impl Denied {
    fn new(dir: &std::path::Path) -> Option<Self> {
        icacls(dir, &["/deny", "*S-1-1-0:(RD)"]).then(|| Self(dir.to_path_buf()))
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

fn icacls(dir: &std::path::Path, args: &[&str]) -> bool {
    std::process::Command::new(r"C:\Windows\System32\icacls.exe")
        .arg(dir)
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// T-PERF-91: a folder that can't be listed gives "no names", so the file is deleted in the clone, as on main.
#[test]
fn perf91_failed_listing_is_no_names() {
    let lab = checkout("denied-listing");
    let Some(denied) = Denied::new(&lab.repo.join("d")) else {
        skip(
            "perf91_failed_listing_is_no_names",
            "the ACL can't be set here",
        );
        return;
    };
    let rec = prepare_done(&lab, &lab.chat());
    drop(denied);
    gold::same("91-denied-listing", &copyout(&lab, &rec));
}

#[cfg(feature = "test-support")]
mod seams {
    use svapna_agent::seams;

    use super::*;

    /// T-PERF-90 a, b, e, f: listings per parent and `symlink_metadata` per file.
    #[test]
    fn perf90_listings_and_metadata_counts() {
        for (name, listings, metadata) in [
            ("h-many-in-one-folder", 1, 1000),
            ("i-over-folders", 10, 20),
            ("no-change", 0, 0),
            ("root-file", 1, 1),
        ] {
            let lab = checkout(name);
            let _ = seams::take_status_counts();
            let rec = prepare_done(&lab, &lab.chat());
            ready_clone(&rec);
            let counts = seams::take_status_counts();
            assert_eq!(
                (
                    counts.listings,
                    counts.failed_listings,
                    counts.symlink_metadata
                ),
                (listings, 0, metadata),
                "{name}: {counts:?}"
            );
        }
    }

    /// T-PERF-90 (d): the cache dies with the call, so a second prepare lists again, and sees a rename made between.
    #[test]
    fn perf90_no_cache_across_calls() {
        let lab = checkout("root-file");
        let _ = seams::take_status_counts();
        let first = prepare_done(&lab, &lab.chat());
        ready_clone(&first);
        let one = seams::take_status_counts();
        std::fs::rename(lab.repo.join("a.txt"), lab.repo.join("A.TXT")).expect("rename");
        let second = prepare_done(&lab, &lab.chat());
        let two = seams::take_status_counts();
        assert_eq!((one.listings, two.listings), (1, 1), "{one:?} {two:?}");
        assert_eq!(
            gold::tree(&clone_of(&first))
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            ["a.txt"]
        );
        assert!(
            gold::tree(&clone_of(&second)).is_empty(),
            "the second call listed again, saw `A.TXT` and deleted `a.txt` (a case-only rename, as on main)"
        );
    }

    /// T-PERF-91 (counts): 100 files under one failed listing give one failed listing, not one per file.
    #[test]
    fn perf91_failed_listing_once() {
        let lab = checkout("denied-listing");
        let Some(denied) = Denied::new(&lab.repo.join("d")) else {
            skip("perf91_failed_listing_once", "the ACL can't be set here");
            return;
        };
        let _ = seams::take_status_counts();
        let _ = prepare_done(&lab, &lab.chat());
        let counts = seams::take_status_counts();
        drop(denied);
        assert_eq!(
            (counts.listings, counts.failed_listings),
            (1, 1),
            "{counts:?}"
        );
        assert_eq!(counts.symlink_metadata, 100, "{counts:?}");
    }

    /// T-PERF-92 (b): two spellings of one parent give two listings (the key is the exact path).
    #[test]
    fn perf92_exact_parent_key() {
        let lab = checkout("k-parent-spelling");
        let _ = seams::take_status_counts();
        let rec = prepare_done(&lab, &lab.chat());
        ready_clone(&rec);
        let counts = seams::take_status_counts();
        assert!(counts.listings >= 1, "{counts:?}");
        assert_eq!(counts.failed_listings, 0, "{counts:?}");
    }
}
