//! The P2.4 library harness: temp folders in long form (so an 8.3 `%TEMP%` doesn't matter), file-tool targets with a recording `started` hook, attributes and access lists.

use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use sha2::{Digest as _, Sha256};
use svapna_agent::tools::edit::{self, EditFileArgs};
use svapna_agent::tools::files::{FileRun, Target};
use svapna_agent::tools::write::{self, WriteFileArgs};

pub use crate::fixture::{Root, powershell, unique};

/// `p` with any `\\?\` prefix removed and 8.3 names expanded.
pub fn long(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .filter(|r| !r.starts_with("UNC"))
        .map_or_else(|| c.clone(), PathBuf::from)
}

/// A temp folder for one case.
pub struct Lab {
    pub root: Root,
    pub base: PathBuf,
}

impl Lab {
    pub fn new(label: &str) -> Self {
        let root = Root::new(&format!("p24-{label}"));
        let base = long(&root.path);
        Self { root, base }
    }

    /// Writes a file under the lab, folders included.
    pub fn put(&self, rel: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let p = self.base.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("mkdir");
        }
        std::fs::write(&p, bytes).expect("write");
        p
    }

    pub fn at(&self, rel: &str) -> PathBuf {
        self.base.join(rel)
    }
}

/// A file's SHA-256, attributes and last-write time: "unchanged" in the cases.
pub fn state(p: &Path) -> (String, u32, u64) {
    let bytes = std::fs::read(p).unwrap_or_default();
    let m = std::fs::metadata(p).expect("meta");
    (
        hex(&Sha256::digest(&bytes)),
        m.file_attributes(),
        m.last_write_time(),
    )
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Every entry's name in a folder, sorted.
pub fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir).map_or_default(|r| {
        r.filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    });
    out.sort();
    out
}

/// The `started` records a file tool asked for: temporary name and folder (L8).
#[derive(Default)]
pub struct Started(pub Mutex<Vec<(String, PathBuf)>>);

impl Started {
    pub fn list(&self) -> Vec<(String, PathBuf)> {
        self.0.lock().expect("lock").clone()
    }
}

/// Runs `edit_file` on `path` as the judged final path.
pub fn edit_at(path: &Path, old: &str, new: &str, all: bool) -> (FileRun, Vec<(String, PathBuf)>) {
    edit_with(path, old, new, all, false)
}

/// As [`edit_at`], with the Stop flag set or not.
pub fn edit_with(
    path: &Path,
    old: &str,
    new: &str,
    all: bool,
    stopped: bool,
) -> (FileRun, Vec<(String, PathBuf)>) {
    let rec = Started::default();
    let started = |t: &str, f: &Path| {
        rec.0
            .lock()
            .expect("lock")
            .push((t.to_owned(), f.to_path_buf()));
        true
    };
    let stop = move || stopped;
    let target = Target {
        final_path: path.to_path_buf(),
        display: "f".to_owned(),
        started: &started,
        stop: &stop,
    };
    let args = EditFileArgs {
        path: "f".to_owned(),
        old_string: old.to_owned(),
        new_string: new.to_owned(),
        replace_all: Some(all),
        description: None,
    };
    let run = edit::run(&target, &args);
    let list = rec.list();
    (run, list)
}

/// Runs `write_file` on `path` as the judged final path, shown as `shown`.
pub fn write_at(path: &Path, shown: &str, content: &str) -> (FileRun, Vec<(String, PathBuf)>) {
    let rec = Started::default();
    let started = |t: &str, f: &Path| {
        rec.0
            .lock()
            .expect("lock")
            .push((t.to_owned(), f.to_path_buf()));
        true
    };
    let stop = || false;
    let target = Target {
        final_path: path.to_path_buf(),
        display: shown.to_owned(),
        started: &started,
        stop: &stop,
    };
    let args = WriteFileArgs {
        path: shown.to_owned(),
        content: content.to_owned(),
        description: None,
    };
    let run = write::run(&target, &args);
    let list = rec.list();
    (run, list)
}

/// Runs a system tool from `System32` and asserts it worked.
pub fn sys(exe: &str, args: &[&str]) {
    let out = Command::new(format!(r"C:\Windows\System32\{exe}"))
        .args(args)
        .output()
        .expect(exe);
    assert!(
        out.status.success(),
        "{exe} {args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The file's access list in SDDL (owner, group and DACL).
pub fn sddl(p: &Path) -> String {
    let out = powershell(&format!(
        "(Get-Acl -LiteralPath '{}').Sddl",
        p.display().to_string().replace('\'', "''")
    ));
    assert!(out.status.success(), "Get-Acl");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Whether a symbolic link can be made here (Developer Mode or elevation, P1.4 G10).
pub fn can_symlink(dir: &Path) -> bool {
    let probe = dir.join(format!("probe-{}", unique()));
    let ok = std::os::windows::fs::symlink_file("nowhere", &probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Prints why a row was skipped.
pub fn skip(case: &str, why: &str) {
    println!("SKIPPED {case}: {why}");
}

/// Whether a temp name has L8's form `.<target>.svapna-<random>.tmp`.
pub fn temp_form(name: &str, target: &str) -> bool {
    name.strip_prefix(&format!(".{target}.svapna-"))
        .and_then(|r| r.strip_suffix(".tmp"))
        .is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `n` lines `line 1` .. `line n`, each ending with `eol`.
pub fn numbered(n: usize, eol: &str) -> String {
    (1..=n).map(|i| format!("line {i}{eol}")).collect()
}
