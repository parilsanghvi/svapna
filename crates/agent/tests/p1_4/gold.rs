//! GOLD digests for perf PR 2C (T-PERF-69 on): recorded on main fed839f with `SVAPNA_PERF_RECORD=1` into `tests/fixtures/perf/z6-<name>.json`, then compared exactly. Used by the P1.4 and P2.2 targets.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest as _, Sha256};

/// Whether this run records the digests instead of comparing them.
pub fn recording() -> bool {
    std::env::var("SVAPNA_PERF_RECORD").is_ok_and(|v| v == "1")
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("perf")
        .join(format!("z6-{name}.json"))
}

/// Records the digest, or compares it with the recorded one.
#[track_caller]
pub fn same(name: &str, digest: &Value) {
    let text = serde_json::to_string_pretty(digest).expect("digest") + "\n";
    let path = fixture_path(name);
    if recording() {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("fixtures");
        std::fs::write(&path, text).expect("record");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name}: no recorded digest at {}: {e}", path.display()))
        .replace("\r\n", "\n");
    if want != text {
        let mut diff = String::new();
        for (i, (w, g)) in want.lines().zip(text.lines()).enumerate() {
            if w != g {
                let _ = writeln!(diff, "line {}: recorded {w}\n          now      {g}", i + 1);
            }
        }
        panic!("{name}: the digest differs from main's\n{diff}\nnow:\n{text}");
    }
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    let mut out = String::new();
    for b in bytes.as_ref() {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// SHA-256 of bytes, hex.
pub fn sha(bytes: &[u8]) -> String {
    hex(Sha256::digest(bytes))
}

/// SHA-256 of a file's bytes, streamed.
pub fn sha_file(path: &Path) -> String {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).expect("read");
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    hex(hasher.finalize())
}

/// Every file under `dir` (the top `.git` left out): relative path with `/` to its size and SHA-256.
pub fn tree(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if rel.is_empty() && name.eq_ignore_ascii_case(".git") {
            continue;
        }
        let child = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let reparse = entry
            .metadata()
            .is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0);
        if kind.is_symlink() || reparse {
            out.insert(child, "link".to_owned());
        } else if kind.is_dir() {
            walk(&entry.path(), &child, out);
        } else {
            let size = entry.metadata().map_or(0, |m| m.len());
            out.insert(child, format!("{size} {}", sha_file(&entry.path())));
        }
    }
}
