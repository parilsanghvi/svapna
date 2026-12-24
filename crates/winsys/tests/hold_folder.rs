//! A held folder stays where it is, and work inside it goes on (P2.8 G4, D1 F5).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use svapna_winsys::fswrite::{HeldFolder, hold_folder, hold_folder_here, rename_replace};

const ERROR_SHARING_VIOLATION: i32 = 32;

/// A folder in the system's temp folder, deleted at the end.
struct Lab(PathBuf);

impl Lab {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!("svhold-{}-{label}", std::process::id()));
        fs::create_dir_all(root.join("held")).expect("the lab");
        Self(root)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_in_use(what: &str, got: io::Result<()>) {
    let error = got.expect_err(what);
    assert_eq!(
        error.raw_os_error(),
        Some(ERROR_SHARING_VIOLATION),
        "{what}: {error}"
    );
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the folder");
    let mut names: Vec<_> = entries
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.into_string().expect("a name"))
        .collect();
    names.sort();
    names
}

fn assert_holds(label: &str, hold: fn(&Path) -> io::Result<HeldFolder>) {
    let lab = Lab::new(label);
    let (folder, aside, other) = (lab.at("held"), lab.at("aside"), lab.at("other"));
    fs::create_dir(&other).expect("the other folder");
    let holding = hold(&folder).expect("a hold");
    assert!(holding.info.is_directory());

    assert_in_use("a rename", fs::rename(&folder, &aside));
    assert_in_use("a delete", fs::remove_dir(&folder));
    assert_eq!(names(&lab.0), ["held", "other"], "nothing moved");
    let swap = fs::rename(&other, &folder).expect_err("a swap");
    assert!(
        matches!(swap.raw_os_error(), Some(5 | ERROR_SHARING_VIOLATION)),
        "{swap}"
    );
    assert_eq!(names(&lab.0), ["held", "other"], "nothing was swapped");

    fs::write(folder.join("a"), "one").expect("a new file");
    fs::write(folder.join("b"), "two").expect("another");
    rename_replace(&folder.join("b"), &folder.join("a")).expect("a rename inside");
    assert_eq!(names(&folder), ["a"]);
    assert_eq!(fs::read(folder.join("a")).expect("a"), b"two");
    fs::remove_file(folder.join("a")).expect("a delete inside");
    assert_eq!(names(&folder), Vec::<String>::new());

    let second = hold(&folder).expect("a second hold");
    assert_eq!(second.final_path, holding.final_path);
    drop(holding);
    assert_in_use(
        "a rename under the second hold",
        fs::rename(&folder, &aside),
    );
    drop(second);
    fs::rename(&folder, &aside).expect("a rename after the holds");
    assert_eq!(names(&lab.0), ["aside", "other"]);
}

#[test]
fn hold_folder_here_keeps_the_folder_in_place() {
    assert_holds("here", hold_folder_here);
}

#[test]
fn hold_folder_keeps_the_folder_in_place() {
    assert_holds("follow", hold_folder);
}
