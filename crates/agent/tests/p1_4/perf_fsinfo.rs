//! Perf PR 2C Z6.1 (T-PERF-69, 70): one handle-info query, the tag query only for a reparse point, `size` from the same handle.

use std::os::windows::fs::MetadataExt as _;
use std::path::Path;

use serde_json::{Value, json};
use svapna_winsys::fsinfo::{self, EntryInfo};

use crate::fixture::{Root, powershell};
use crate::gold;

const READONLY: u32 = 0x1;
const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const DIRECTORY: u32 = 0x10;
const SPARSE: u32 = 0x200;
const REPARSE: u32 = 0x400;
const OFFLINE: u32 = 0x1000;
/// The bits a row sets itself; the others (archive, not-indexed, compressed) follow the volume and the folder.
const MASK: u32 = READONLY | HIDDEN | SYSTEM | DIRECTORY | SPARSE | REPARSE | OFFLINE;
const MOUNT_POINT: u32 = 0xA000_0003;
const SYMLINK: u32 = 0xA000_000C;

pub fn set_attributes(path: &Path, bits: u32) -> bool {
    let script = format!(
        "[System.IO.File]::SetAttributes('{}', [System.IO.FileAttributes]{bits})",
        path.display().to_string().replace('\'', "''")
    );
    powershell(&script).status.success()
}

fn sparse(path: &Path) -> bool {
    std::process::Command::new(r"C:\Windows\System32\fsutil.exe")
        .args(["sparse", "setflag"])
        .arg(path)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// One row: the entry's path, the link count and tag the test built it with.
struct Row {
    name: &'static str,
    path: std::path::PathBuf,
    links: u32,
    tag: Option<u32>,
}

/// The rows every case here shares, built in `root`; `None` rows that can't be built on this machine are printed and left out.
fn file(root: &Root, rel: &str, len: usize) -> std::path::PathBuf {
    root.write(rel, vec![b'x'; len])
}

/// The rows every case here shares, built in `root`; rows that can't be built on this machine are printed and left out.
fn rows(root: &mut Root) -> Vec<Row> {
    let mut out = Vec::new();
    let mut add = |name: &'static str, path: std::path::PathBuf, links: u32, tag: Option<u32>| {
        out.push(Row {
            name,
            path,
            links,
            tag,
        });
    };
    add("a-empty", file(root, "a.txt", 0), 1, None);
    add("b-one", file(root, "b.txt", 1), 1, None);
    add("c-10mib", file(root, "c.txt", 10 * 1024 * 1024), 1, None);
    add(
        "d-10mib-plus-1",
        file(root, "d.txt", 10 * 1024 * 1024 + 1),
        1,
        None,
    );
    let e = file(root, "e.txt", 5);
    let mut perms = std::fs::metadata(&e).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&e, perms).expect("readonly");
    if set_attributes(&e, READONLY | HIDDEN | SYSTEM) {
        add("e-ro-hidden-system", e, 1, None);
    } else {
        skipped("e", "SetAttributes failed");
    }
    let f = file(root, "f.txt", 7);
    if set_attributes(&f, OFFLINE) {
        add("f-offline", f, 1, None);
    } else {
        skipped("f", "the offline attribute can't be set here");
    }
    let j1 = file(root, "j1.txt", 3);
    std::fs::hard_link(&j1, root.path.join("j2.txt")).expect("hard link");
    add("j-hard-link-2", j1, 2, None);
    let j3 = file(root, "k1.txt", 3);
    std::fs::hard_link(&j3, root.path.join("k2.txt")).expect("hard link");
    std::fs::hard_link(&j3, root.path.join("k3.txt")).expect("hard link");
    add("j-hard-link-3", j3, 3, None);
    let dir = root.dir("folder");
    add("k-folder", dir, 1, None);
    let target = root.dir("junction-target");
    root.write("junction-target/in.txt", "in\n");
    let junction = root.junction("junction", &target.display().to_string());
    add("h-junction", junction, 1, Some(MOUNT_POINT));
    let big = root.dir("target-dir");
    if root.symlink_dir("symlink-dir", &big.display().to_string()) {
        add(
            "i-symlink-dir",
            root.path.join("symlink-dir"),
            1,
            Some(SYMLINK),
        );
    } else {
        skipped("i", "no symlink privilege");
    }
    let file_target = file(root, "symlink-target.txt", 4);
    if root.symlink_file("symlink-file", &file_target.display().to_string()) {
        add(
            "i-symlink-file",
            root.path.join("symlink-file"),
            1,
            Some(SYMLINK),
        );
    }
    let m = file(root, "m.txt", 64 * 1024);
    if sparse(&m) {
        add("m-sparse", m, 1, None);
    } else {
        skipped("m", "no sparse files on this volume");
    }
    let mut long = root.path.clone();
    for i in 0..8 {
        long = long.join(format!("a-folder-name-of-thirty-chars-{i:02}"));
    }
    let verbatim = fsinfo::verbatim(&long).expect("verbatim");
    std::fs::create_dir_all(&verbatim).expect("long folders");
    std::fs::write(verbatim.join("deep.txt"), "deep").expect("deep file");
    add("o-long-path", long.join("deep.txt"), 1, None);
    out
}

pub fn skipped(case: &str, why: &str) {
    eprintln!("SKIPPED T-PERF-69/70 row {case}: {why}");
}

fn oracle(row: &Row, info: EntryInfo) {
    let meta = std::fs::symlink_metadata(&row.path)
        .or_else(|_| std::fs::symlink_metadata(fsinfo::verbatim(&row.path).expect("verbatim")))
        .unwrap_or_else(|e| panic!("{}: {e}", row.name));
    assert_eq!(
        info.attributes & MASK,
        meta.file_attributes() & MASK,
        "{}: attributes",
        row.name
    );
    assert_eq!(info.links, row.links, "{}: link count", row.name);
    assert_eq!(info.reparse_tag, row.tag, "{}: reparse tag", row.name);
    if info.attributes & (DIRECTORY | REPARSE) == 0 {
        #[cfg(feature = "test-support")]
        assert_eq!(info.size, meta.file_size(), "{}: size", row.name);
    }
}

/// T-PERF-69: attributes, link count, reparse tag (and `size`) equal what the test built and what the OS reports, and the old fields equal main's.
#[test]
fn perf69_entry_info_equals_oracle() {
    let mut root = Root::new("perf69");
    let rows = rows(&mut root);
    let mut digest = serde_json::Map::new();
    for row in &rows {
        let info = fsinfo::entry_info(&row.path).unwrap_or_else(|e| panic!("{}: {e}", row.name));
        oracle(row, info);
        digest.insert(
            row.name.to_owned(),
            json!({
                "attributes": info.attributes & MASK,
                "reparseTag": info.reparse_tag,
                "links": info.links,
            }),
        );
        if info.attributes & (DIRECTORY | REPARSE) == 0 {
            let opened =
                fsinfo::open(&row.path, true).unwrap_or_else(|e| panic!("{}: {e}", row.name));
            assert_eq!(opened.info, info, "{}: open and entry_info agree", row.name);
        }
    }
    if let Some(size) = rows.iter().find(|r| r.name == "c-10mib") {
        #[cfg(feature = "test-support")]
        assert_eq!(
            fsinfo::entry_info(&size.path).expect("info").size,
            10 * 1024 * 1024
        );
        #[cfg(not(feature = "test-support"))]
        let _ = size;
    }
    gold::same("69-entry-info", &Value::Object(digest));
}

/// T-PERF-70: one basic query per open, the tag query only for a reparse point.
#[cfg(feature = "test-support")]
#[test]
fn perf70_tag_query_only_for_reparse_points() {
    let mut root = Root::new("perf70");
    let rows = rows(&mut root);
    let _ = fsinfo::take_query_counts();
    for row in &rows {
        let reparse = row.tag.is_some();
        for call in 0..2 {
            let info = if call == 0 {
                fsinfo::entry_info(&row.path)
            } else {
                fsinfo::open(&row.path, false).map(|o| o.info)
            }
            .unwrap_or_else(|e| panic!("{}: {e}", row.name));
            let counts = fsinfo::take_query_counts();
            let tagged = call == 0 && reparse;
            let followed_reparse = call == 1 && info.is_reparse_point();
            let want_tag = u64::from(tagged || followed_reparse);
            assert_eq!(counts.by_handle, 1, "{}: basic queries", row.name);
            assert_eq!(counts.attribute_tag, want_tag, "{}: tag queries", row.name);
        }
    }
    let plain = rows.iter().find(|r| r.name == "b-one").expect("plain row");
    for _ in 0..1000 {
        fsinfo::entry_info(&plain.path).expect("info");
    }
    let counts = fsinfo::take_query_counts();
    assert_eq!((counts.by_handle, counts.attribute_tag), (1000, 0));
}
