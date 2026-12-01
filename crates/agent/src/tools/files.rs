//! Writing a whole file on the path the permission engine judged (P2.4 T2, T3, T6, T7, L8): a temporary file in the same folder, then one rename over the target.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use svapna_winsys::fsinfo::{self, EntryInfo};
use svapna_winsys::fswrite;

use super::read_file::ONLINE_ONLY;
use super::{Stop, ToolRun};

/// The largest file `edit_file` edits and the most `write_file` writes: 10 MiB (T2, T3).
pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// `FILE_ATTRIBUTE_READONLY`.
const READONLY: u32 = 0x1;

/// Stores the `started` record for a temporary file before it exists (L8, Q51); false stops the write.
pub type Started<'a> = &'a (dyn Fn(&str, &Path) -> bool + Sync);

/// The judged path a file tool writes, and how to show it.
pub struct Target<'a> {
    /// The final normalised path the engine judged (T6).
    pub final_path: PathBuf,
    /// The path as the tool line shows it.
    pub display: String,
    /// Stores the `started` record (L8).
    pub started: Started<'a>,
    /// The run's Stop signal (P1.5 S2).
    pub stop: Stop<'a>,
}

/// A file tool's result and the fields its `toolCall` log record adds (T7).
#[derive(Debug, Clone)]
pub struct FileRun {
    /// The result.
    pub run: ToolRun,
    /// `path`, `bytesWritten`, `sha256Before` and `sha256After`; empty when nothing was written.
    pub log: Map<String, Value>,
}

impl FileRun {
    /// A failure, nothing written.
    #[must_use]
    pub fn error(text: String, display: String) -> Self {
        Self {
            run: ToolRun::error(text, display),
            log: Map::new(),
        }
    }
}

/// Why a write did not happen, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// Nothing was written.
    Message(String),
}

impl From<String> for WriteError {
    fn from(m: String) -> Self {
        Self::Message(m)
    }
}

/// The SHA-256 of `bytes` in lowercase hex.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    crate::rules::sha256_hex(bytes)
}

/// The SHA-256 of a file's content, streamed.
fn file_sha256(file: &mut File) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(crate::rules::hex(&hasher.finalize()))
}

/// The log fields of a write (T7).
#[must_use]
pub fn log_fields(
    target: &Target<'_>,
    written: usize,
    before: Option<&String>,
    after: &[u8],
) -> Map<String, Value> {
    let Value::Object(map) = json!({
        "path": target.final_path.to_string_lossy(),
        "bytesWritten": written,
        "sha256Before": before,
        "sha256After": sha256_hex(after),
    }) else {
        return Map::new();
    };
    map
}

/// Two final paths compared case-insensitively, component by component.
#[must_use]
pub fn same_path(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| {
                c.as_os_str()
                    .to_string_lossy()
                    .trim_end_matches([' ', '.'])
                    .to_lowercase()
            })
            .collect()
    };
    key(a) == key(b)
}

const CHANGED: &str =
    "the target changed after it was checked (a link or a moved folder); nothing was written";

/// The facts that make a target writable.
fn check_writable(info: EntryInfo) -> Result<(), String> {
    if info.is_directory() {
        return Err("this is a folder, not a file".to_owned());
    }
    if info.is_online_only() {
        return Err(ONLINE_ONLY.to_owned());
    }
    if info.attributes & READONLY != 0 {
        return Err("the file is read-only, so it was not changed".to_owned());
    }
    if info.links > 1 {
        return Err("refused: hard-linked file".to_owned());
    }
    Ok(())
}

/// An existing target opened for reading, checked to be the judged final path with one link (T2, T6).
pub struct OpenedTarget {
    /// The opened file.
    pub file: File,
}

/// Opens the judged target, which must exist, and checks it (T2, T6).
/// # Errors
/// The text the model gets.
pub fn open_existing(target: &Target<'_>) -> Result<OpenedTarget, String> {
    let opened = fsinfo::open(&target.final_path, true).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "not found: nothing exists at this path".to_owned(),
        _ => super::read_error(&e),
    })?;
    if !same_path(&opened.final_path, &target.final_path) {
        return Err(CHANGED.to_owned());
    }
    check_writable(opened.info)?;
    Ok(OpenedTarget { file: opened.file })
}

/// `.<target>.svapna-<random>.tmp` (L8).
fn temp_name(target: &Path) -> io::Result<String> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|_| io::Error::other("the random source failed"))?;
    let name = target
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok(format!(".{name}.svapna-{}.tmp", crate::rules::hex(&random)))
}

/// The held parent folder of the target, checked to be the judged one (T6).
fn hold_parent(target: &Path) -> Result<(fswrite::HeldFolder, PathBuf), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "the path has no parent folder".to_owned())?;
    let held = fswrite::hold_folder(parent).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "the folder for this file does not exist".to_owned(),
        _ => format!(
            "the folder for this file could not be opened ({})",
            e.kind()
        ),
    })?;
    if !same_path(&held.final_path, parent) || !held.info.is_directory() {
        return Err(CHANGED.to_owned());
    }
    Ok((held, parent.to_path_buf()))
}

/// Writes `bytes` to a new temporary file in `folder`, its `started` record stored first (L8, Q51).
fn write_temp(target: &Target<'_>, folder: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let name = temp_name(&target.final_path)
        .map_err(|e| format!("could not name a temporary file ({e})"))?;
    if !(target.started)(&name, folder) {
        return Err("svapna could not record the write, so nothing was written".to_owned());
    }
    let temp = folder.join(&name);
    let written = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(fsinfo::verbatim(&temp)?)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "the temporary file could not be written ({})",
            e.kind()
        ));
    }
    Ok(temp)
}

/// Writes `bytes` in place of the existing judged target, keeping its attributes and access list (T2, T6).
/// # Errors
/// Nothing was written.
pub fn replace(target: &Target<'_>, bytes: &[u8]) -> Result<(), WriteError> {
    if (target.stop)() {
        return Err(super::INTERRUPTED.to_owned().into());
    }
    let (_held, folder) = hold_parent(&target.final_path)?;
    let temp = write_temp(target, &folder, bytes)?;
    let checked = fsinfo::open(&target.final_path, false)
        .map_err(|_| CHANGED.to_owned())
        .and_then(|o| {
            if same_path(&o.final_path, &target.final_path) {
                check_writable(o.info)
            } else {
                Err(CHANGED.to_owned())
            }
        });
    if let Err(e) = checked {
        let _ = fs::remove_file(&temp);
        return Err(e.into());
    }
    if let Err(e) = fswrite::replace_file(&target.final_path, &temp) {
        let _ = fs::remove_file(&temp);
        return Err(format!("the file could not be replaced ({})", e.kind()).into());
    }
    Ok(())
}

/// Creates the missing folders above a new target, refusing any that turns out to be a link (T3).
fn create_parents(target: &Path) -> Result<(), String> {
    let Some(parent) = target.parent() else {
        return Ok(());
    };
    let mut missing = Vec::new();
    let mut at = parent.to_path_buf();
    while fs::symlink_metadata(fsinfo::verbatim(&at).unwrap_or_else(|_| at.clone())).is_err() {
        missing.push(at.clone());
        if !at.pop() {
            break;
        }
    }
    for dir in missing.into_iter().rev() {
        let long = fsinfo::verbatim(&dir).unwrap_or_else(|_| dir.clone());
        match fs::create_dir(&long) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(format!(
                    "the folder {} could not be created ({})",
                    dir.display(),
                    e.kind()
                ));
            }
        }
        let info = fsinfo::entry_info(&dir).map_err(|_| CHANGED.to_owned())?;
        if !info.is_directory() || info.is_name_surrogate() {
            return Err(CHANGED.to_owned());
        }
    }
    Ok(())
}

/// How `write_file` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrote {
    /// The target existed and was replaced.
    pub replaced: bool,
    /// The SHA-256 of what it replaced.
    pub before: Option<String>,
}

/// Creates the judged target or replaces it whole (T3, T6).
/// # Errors
/// Nothing was written (folders made on the way may stay).
pub fn write_whole(target: &Target<'_>, bytes: &[u8]) -> Result<Wrote, WriteError> {
    if (target.stop)() {
        return Err(super::INTERRUPTED.to_owned().into());
    }
    create_parents(&target.final_path)?;
    let (_held, folder) = hold_parent(&target.final_path)?;
    let existing = match fsinfo::entry_info(&target.final_path) {
        Ok(info) => Some(info),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("the file could not be checked ({})", e.kind()).into()),
    };
    let before = match existing {
        None => None,
        Some(info) if info.is_name_surrogate() => return Err(CHANGED.to_owned().into()),
        Some(_) => {
            let mut opened = open_existing(target)?;
            Some(file_sha256(&mut opened.file).map_err(|e| super::read_error(&e))?)
        }
    };
    let temp = write_temp(target, &folder, bytes)?;
    let result = if before.is_some() {
        let checked = fsinfo::open(&target.final_path, false)
            .map_err(|_| CHANGED.to_owned())
            .and_then(|o| {
                if same_path(&o.final_path, &target.final_path) {
                    check_writable(o.info)
                } else {
                    Err(CHANGED.to_owned())
                }
            });
        checked.and_then(|()| {
            fswrite::replace_file(&target.final_path, &temp)
                .map_err(|e| format!("the file could not be replaced ({})", e.kind()))
        })
    } else {
        fswrite::rename_no_replace(&temp, &target.final_path).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                CHANGED.to_owned()
            } else {
                format!("the file could not be written ({})", e.kind())
            }
        })
    };
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e.into());
    }
    Ok(Wrote {
        replaced: before.is_some(),
        before,
    })
}

/// Deletes a file tool's temporary file left by a restart, only while it is a regular file with one link (Q44, Q45). Blocking.
pub fn remove_leftover(folder: &Path, name: &str) {
    if name.is_empty() || name.contains(['\\', '/', ':']) || name == "." || name == ".." {
        return;
    }
    let path = folder.join(name);
    let Ok(info) = fsinfo::entry_info(&path) else {
        return;
    };
    if info.is_directory() || info.is_reparse_point() || info.links > 1 {
        return;
    }
    if let Err(e) = fs::remove_file(fsinfo::verbatim(&path).unwrap_or(path)) {
        tracing::warn!(error = %e, "a leftover temporary file could not be deleted");
    }
}
