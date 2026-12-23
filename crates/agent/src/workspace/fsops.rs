//! File operations that never follow a link: link checks along a path, deletes that remove links as links, lock retries, and temp files (P2.2 C2, C3, M4, X3, Y10).

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_winsys::fsinfo::{self, EntryInfo};

/// How long a sharing or lock violation is retried (P1.2 R6).
pub(crate) const LOCK_RETRY: Duration = Duration::from_secs(2);

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

/// `FILE_ATTRIBUTE_READONLY`.
const READONLY: u32 = 0x1;
/// `FILE_ATTRIBUTE_DIRECTORY`.
const DIRECTORY: u32 = 0x10;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
const REPARSE_POINT: u32 = 0x400;

/// Whether an error is a sharing or lock violation; with `deletes`, access denied too (P1.2 S8).
pub(crate) fn is_locked(e: &io::Error, deletes: bool) -> bool {
    match e.raw_os_error() {
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => true,
        Some(ERROR_ACCESS_DENIED) => deletes,
        _ => false,
    }
}

/// Retries `f` on lock errors for up to [`LOCK_RETRY`].
pub(crate) fn retry<T>(deletes: bool, mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    let mut delay = Duration::from_millis(10);
    loop {
        match f() {
            Err(e) if is_locked(&e, deletes) && start.elapsed() < LOCK_RETRY => {
                std::thread::sleep(delay.min(LOCK_RETRY.saturating_sub(start.elapsed())));
                delay = (delay * 2).min(Duration::from_millis(200));
            }
            other => return other,
        }
    }
}

/// A repo-relative path with forward slashes, as a path under `root`.
pub(crate) fn under(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        out.push(part);
    }
    out
}

/// A link: a junction, symbolic link or other name-surrogate reparse point (P1.4 G7, Y5).
pub(crate) fn is_link(info: EntryInfo) -> bool {
    info.is_name_surrogate()
}

/// The first component of `rel` under `root` that is a link, the last included; a missing component ends the check.
pub(crate) fn first_link(root: &Path, rel: &str) -> io::Result<Option<String>> {
    let mut path = root.to_path_buf();
    let mut prefix = String::new();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        path.push(part);
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        match fsinfo::entry_info(&path) {
            Ok(info) if is_link(info) => return Ok(Some(prefix)),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// The bytes of the file svapna picks by name at `rel` under `root`; one that is a link, or behind one, counts as absent, as does one that can't be read (P2.2 G2).
pub(crate) fn read_named(root: &Path, rel: &str) -> Option<Vec<u8>> {
    match first_link(root, rel) {
        Ok(None) => fs::read(under(root, rel)).ok(),
        _ => None,
    }
}

/// Whether `path` exists, the entry itself, links not followed.
pub(crate) fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn clear_readonly(path: &Path, attributes: u32) {
    if attributes & READONLY != 0
        && let Ok(meta) = fs::symlink_metadata(path)
    {
        let mut perms = meta.permissions();
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "Windows: clears the read-only attribute of a real file svapna deletes (X3)"
        )]
        perms.set_readonly(false);
        let _ = fs::set_permissions(path, perms);
    }
}

/// Removes one entry: a link as a link, a folder with everything in it (links inside as links), a file with its read-only attribute cleared (X3).
pub(crate) fn remove_entry(path: &Path) -> io::Result<()> {
    // Verbatim, so names Windows would otherwise treat as devices or trim (`CON`, `a.`, `b `) are deleted as files.
    let verbatim = fsinfo::verbatim(path)?;
    let path = verbatim.as_path();
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let attributes = meta.file_attributes();
    if meta.file_type().is_symlink() {
        return if attributes & DIRECTORY != 0 {
            retry(true, || fs::remove_dir(path))
        } else {
            retry(true, || fs::remove_file(path))
        };
    }
    if attributes & DIRECTORY != 0 {
        if attributes & REPARSE_POINT == 0 || !fsinfo::entry_info(path).is_ok_and(is_link) {
            for entry in fs::read_dir(path)? {
                remove_entry(&entry?.path())?;
            }
        }
        clear_readonly(path, attributes);
        return match retry(true, || fs::remove_dir(path)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    clear_readonly(path, attributes);
    match retry(true, || fs::remove_file(path)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Removes `rel` under `root` only when no component above it is a link, so a delete never reaches through one.
pub(crate) fn remove_under(root: &Path, rel: &str) -> io::Result<bool> {
    let parent = rel.rsplit_once('/').map_or("", |(p, _)| p);
    if first_link(root, parent)?.is_some() {
        return Ok(false);
    }
    let path = under(root, rel);
    if !exists(&path) {
        return Ok(false);
    }
    remove_entry(&path)?;
    Ok(true)
}

/// Removes the empty real folders above `rel`, up to `root`.
pub(crate) fn prune_empty_parents(root: &Path, rel: &str) {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    parts.pop();
    while !parts.is_empty() {
        let dir = under(root, &parts.join("/"));
        let plain =
            fsinfo::entry_info(&dir).is_ok_and(|i| i.is_directory() && !i.is_reparse_point());
        if !plain || fs::remove_dir(&dir).is_err() {
            return;
        }
        parts.pop();
    }
}

/// Lower-cased components of a final path, for comparing paths on a case-insensitive file system.
fn key(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Prefix(p) => Some(p.as_os_str().to_string_lossy().to_lowercase()),
            Component::Normal(n) => Some(n.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

/// Whether two final paths name the same entry.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    key(a) == key(b)
}

/// Whether `inner` is `outer` or inside it, component by component.
pub(crate) fn is_within(inner: &Path, outer: &Path) -> bool {
    let inner = key(inner);
    let outer = key(outer);
    inner.len() >= outer.len() && inner[..outer.len()] == outer[..]
}

/// A file in `workspaces\tmp\` deleted when dropped.
#[derive(Debug)]
pub(crate) struct TempFile(PathBuf);

impl TempFile {
    /// Writes `bytes` to a fresh file under `dir`.
    pub(crate) fn new(dir: &Path, bytes: &[u8]) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!(
            "{}-{}",
            std::process::id(),
            uuid::Uuid::now_v7().simple()
        ));
        fs::write(&path, bytes)?;
        Ok(Self(path))
    }

    /// A NUL-separated list of strings.
    pub(crate) fn nul_list<S: AsRef<str>>(dir: &Path, items: &[S]) -> io::Result<Self> {
        let mut bytes = Vec::new();
        for item in items {
            bytes.extend_from_slice(item.as_ref().as_bytes());
            bytes.push(0);
        }
        Self::new(dir, &bytes)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// A comparable key for a path in any spelling: its final path when it resolves, else its text with `\\?\` dropped, `/` as `\` and no trailing separator, lower-cased.
pub(crate) fn path_key(path: &Path) -> String {
    let text = fsinfo::final_path(path).map_or_else(
        |_| path.to_string_lossy().into_owned(),
        |p| p.to_string_lossy().into_owned(),
    );
    let text = text.replace('/', "\\");
    let text = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text
        .strip_prefix(r"\\?\")
        .or_else(|| text.strip_prefix(r"\??\"))
    {
        rest.to_owned()
    } else {
        text
    };
    text.trim_end_matches('\\').to_lowercase()
}
