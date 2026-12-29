//! What a drive letter stands for (M1 G8, T-M1-188, 193).
#![expect(clippy::disallowed_methods, reason = "tests start `subst`")]

use std::path::{Path, PathBuf};
use std::process::Command;

use svapna_winsys::fsinfo::{Drive, drive, final_path};

/// The letters no drive uses, from Windows' own list, which asks no drive.
fn free() -> Vec<char> {
    let out = Command::new("fsutil")
        .args(["fsinfo", "drives"])
        .output()
        .expect("fsutil");
    let text = String::from_utf8_lossy(&out.stdout).to_uppercase();
    assert!(text.contains(":\\"), "{out:?}");
    ('G'..='Z')
        .filter(|c| !text.contains(&format!("{c}:\\")))
        .collect()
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

/// A drive letter that stands for a folder until it is dropped.
struct Subst(char);

impl Subst {
    fn new(letter: char, folder: &Path) -> Self {
        assert!(run_subst(letter, &folder.display().to_string()));
        Self(letter)
    }
}

impl Drop for Subst {
    fn drop(&mut self) {
        run_subst(self.0, "/D");
    }
}

/// T-M1-188, 193: a disk, a letter for a folder, and everything else are told apart, in either case.
#[test]
fn each_kind_of_letter() {
    let system = std::env::var("SystemDrive").expect("SystemDrive");
    let letter = system.chars().next().expect("a letter");
    assert_eq!(drive(letter.to_ascii_uppercase()), Drive::Disk);
    assert_eq!(drive(letter.to_ascii_lowercase()), Drive::Disk);
    for none in ['1', ':', '\\', ' ', '\0', '\u{e9}', '\u{212a}'] {
        assert_eq!(drive(none), Drive::Other, "{none:?}");
    }
    let free = free();
    let [a, b, c] = free[free.len() - 3..] else {
        panic!("too few free letters: {free:?}")
    };
    assert_eq!(drive(a), Drive::Other);
    let folder = std::env::temp_dir().join(format!("svdrive {}", std::process::id()));
    std::fs::create_dir_all(folder.join("in")).expect("folder");
    let folder = final_path(&folder).expect("its long name");
    let first = Subst::new(a, &folder);
    assert_eq!(drive(a), Drive::Folder(folder.clone()));
    assert_eq!(drive(a.to_ascii_lowercase()), Drive::Folder(folder.clone()));
    let inside = PathBuf::from(format!("{a}:\\in"));
    let second = Subst::new(b, &inside);
    assert!(
        [Drive::Folder(inside), Drive::Folder(folder.join("in"))].contains(&drive(b)),
        "{:?}",
        drive(b)
    );
    let root = PathBuf::from(format!("{letter}:\\"));
    let third = Subst::new(c, &root);
    assert_eq!(drive(c), Drive::Folder(root));
    drop((first, second, third));
    for letter in [a, b, c] {
        assert_eq!(drive(letter), Drive::Other, "{letter} is gone");
    }
    std::fs::remove_dir_all(&folder).expect("remove");
}
