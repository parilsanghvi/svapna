//! What other programs do to a file, and copies of a folder as a crash would leave it.

use std::fs::{File, OpenOptions};
use std::io::{Seek as _, SeekFrom, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

const FILE_SHARE_READ: u32 = 1;

/// Holds a file so that nobody else can open it, until the result is dropped.
pub fn locked(path: &Path) -> File {
    held(path, 0)
}

/// Holds a file open for writing: others can read it, and can't write, replace or delete it.
pub fn held_open(path: &Path) -> File {
    held(path, FILE_SHARE_READ)
}

fn held(path: &Path, share: u32) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(share)
        .open(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Copies every file and folder below `from` into `to`.
pub fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("the folder to copy") {
        let entry = entry.expect("a folder entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a file type").is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy a file");
        }
    }
}

/// Writes through an open file, as an editor does that keeps it open.
pub fn rewrite(file: &mut File, text: &str) {
    file.set_len(0).expect("empty the file");
    file.seek(SeekFrom::Start(0)).expect("seek");
    file.write_all(text.as_bytes()).expect("write");
    file.flush().expect("flush");
}
