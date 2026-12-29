//! Drive letters for the local-data cases: ones that lead nowhere, and ones that stand for a lab folder.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use crate::h::junction;

/// The letters no drive uses, from Windows' own list, which asks no drive.
fn free() -> &'static [char] {
    static FREE: OnceLock<Vec<char>> = OnceLock::new();
    FREE.get_or_init(|| {
        let out = Command::new("fsutil")
            .args(["fsinfo", "drives"])
            .output()
            .expect("fsutil");
        let text = String::from_utf8_lossy(&out.stdout).to_uppercase();
        assert!(text.contains(":\\"), "{out:?}");
        let free: Vec<char> = ('G'..='Z')
            .filter(|c| !text.contains(&format!("{c}:\\")))
            .collect();
        assert!(free.len() > 4, "too few free letters: {free:?}");
        free
    })
}

/// A letter with no drive, never given one by these tests.
pub fn nowhere() -> char {
    free()[0]
}

/// A drive letter that stands for a folder until it is dropped.
pub struct Subst {
    pub letter: char,
}

fn run_subst(letter: char, to: &str) -> bool {
    Command::new("subst")
        .arg(format!("{letter}:"))
        .arg(to)
        .output()
        .expect("subst")
        .status
        .success()
}

impl Drop for Subst {
    fn drop(&mut self) {
        run_subst(self.letter, "/D");
    }
}

pub fn subst(folder: &Path) -> Subst {
    let to = folder.display().to_string();
    let letter = free()[2..]
        .iter()
        .rev()
        .find(|letter| run_subst(**letter, &to))
        .expect("a free letter");
    Subst { letter: *letter }
}

/// Makes junctions to a drive letter that is gone again; one test at a time uses it.
pub struct Gone {
    folder: PathBuf,
    _one: MutexGuard<'static, ()>,
}

impl Gone {
    pub fn new(lab: &Path) -> Self {
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = lab.join("gone");
        std::fs::create_dir_all(folder.join("x")).expect("gone");
        Self { folder, _one: one }
    }

    pub fn junction(&self, link: &Path) {
        let letter = free()[1];
        assert!(run_subst(letter, &self.folder.display().to_string()));
        let while_there = Subst { letter };
        junction(link, Path::new(&format!("{letter}:\\x")));
        drop(while_there);
    }
}
