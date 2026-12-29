//! Perf PR 2C Z6.6 (T-PERF-93 to 103, 105): a file over 8 MiB streams through `.git\svapna-copy-*.tmp` and is renamed over its destination; the destination is untouched on any skip or failure and no temp is left. Hooks need the `test-support` feature; the rest runs on main too and is compared with main's GOLD.

#![expect(
    clippy::cast_possible_truncation,
    clippy::assert_is_empty,
    reason = "the sizes are a few hundred MiB, and the leftover-temp lists are asserted empty"
)]

use std::io::Write as _;
use std::os::windows::fs::MetadataExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::{CopySkipReason, WorkspaceState};

use crate::gold;
use crate::h::*;
use crate::z6::*;

const MIB: u64 = 1024 * 1024;
const IN_MEMORY_MAX: u64 = 8 * MIB;
const KB64: u64 = 64 * 1024;

fn block() -> &'static [u8] {
    static BLOCK: OnceLock<Vec<u8>> = OnceLock::new();
    BLOCK.get_or_init(|| {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut out = vec![0u8; MIB as usize];
        for chunk in out.chunks_mut(8) {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let bytes = state.to_le_bytes();
            let n = chunk.len();
            chunk.copy_from_slice(&bytes[..n]);
        }
        out
    })
}

/// `len` deterministic bytes that differ from `seed` to `seed` and by offset (so a reordered or doubled chunk shows).
fn fill(buf: &mut [u8], offset: u64, seed: u8) {
    buf.copy_from_slice(&block()[..buf.len()]);
    let mut at = 0usize;
    while at + 8 <= buf.len() {
        let stamp = (offset + at as u64).to_le_bytes();
        for (i, b) in stamp.iter().enumerate() {
            buf[at + i] ^= b ^ seed;
        }
        at += 4096;
    }
}

/// Writes a file of `len` bytes, streamed.
fn write_big(path: &Path, len: u64, seed: u8) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).expect("create"));
    let mut done = 0u64;
    let mut chunk = vec![0u8; MIB as usize];
    while done < len {
        let n = (len - done).min(MIB) as usize;
        fill(&mut chunk[..n], done, seed);
        file.write_all(&chunk[..n]).expect("write");
        done += n as u64;
    }
    file.flush().expect("flush");
}

/// The first `len` bytes `write_big` writes.
fn big_prefix(len: u64, seed: u8) -> Vec<u8> {
    let mut out = vec![0u8; len as usize];
    for (i, chunk) in out.chunks_mut(MIB as usize).enumerate() {
        fill(chunk, i as u64 * MIB, seed);
    }
    out
}

#[track_caller]
fn assert_same(src: &Path, dst: &Path, what: &str) {
    let a = std::fs::metadata(src).unwrap_or_else(|e| panic!("{what}: {}: {e}", src.display()));
    let b = std::fs::metadata(dst).unwrap_or_else(|e| panic!("{what}: {}: {e}", dst.display()));
    assert_eq!(a.len(), b.len(), "{what}: size");
    assert_eq!(gold::sha_file(src), gold::sha_file(dst), "{what}: bytes");
}

/// Every temp a copy left in any clone under `svwt`.
fn leftover_temps(lab: &Lab) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for clone in std::fs::read_dir(&lab.svwt).into_iter().flatten().flatten() {
        for e in std::fs::read_dir(clone.path().join(".git"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if e.file_name().to_string_lossy().starts_with("svapna-copy-") {
                out.push(e.path());
            }
        }
    }
    out
}

/// Bytes with CRLF turned into LF (the clone's checkout may convert line endings).
fn lf(bytes: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(bytes)
        .replace("\r\n", "\n")
        .into_bytes()
}

fn attrs(path: &Path) -> u32 {
    std::fs::metadata(path).map_or(u32::MAX, |m| m.file_attributes() & 0x7)
}

fn skipped_reason(rec: &svapna_store::WorkspaceRecord, path: &str) -> Option<CopySkipReason> {
    rec.report
        .as_ref()?
        .skipped
        .iter()
        .find(|s| s.path == path)
        .map(|s| s.reason)
}

/// A PowerShell child that range-locks `path` from `from` to its end, then waits for `release` to appear.
struct RangeLock {
    child: std::process::Child,
    release: PathBuf,
}

impl RangeLock {
    fn start(lab: &Lab, path: &Path, from: u64, tag: &str) -> Self {
        let ready = lab.base().join(format!("lock-{tag}.ready"));
        let release = lab.base().join(format!("lock-{tag}.release"));
        let script = format!(
            "$fs=[System.IO.File]::Open('{p}','Open','ReadWrite','ReadWrite'); $fs.Lock({from},$fs.Length-{from}); New-Item -ItemType File -Path '{r}' | Out-Null; $end=(Get-Date).AddSeconds(60); while(-not (Test-Path '{e}') -and (Get-Date) -lt $end){{Start-Sleep -Milliseconds 25}}; $fs.Close()",
            p = path.display().to_string().replace('\'', "''"),
            r = ready.display().to_string().replace('\'', "''"),
            e = release.display().to_string().replace('\'', "''"),
        );
        let child = std::process::Command::new(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        )
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("start powershell");
        let deadline = Instant::now() + Duration::from_secs(60);
        while !ready.exists() {
            assert!(Instant::now() < deadline, "the range lock was never taken");
            std::thread::sleep(Duration::from_millis(25));
        }
        Self { child, release }
    }

    fn release(&self) {
        let _ = std::fs::write(&self.release, b"go");
    }

    fn finish(mut self) {
        self.release();
        let _ = self.child.wait();
    }
}

/// A prepare with the source held shut (share mode 0) and a thread that, once the clone's `dst_rel` exists, can mark it read-only and hold it open without write or delete sharing, then lets the source go; the copy-in meets the destination in that state.
fn stalled_prepare(
    lab: &Lab,
    src_rel: &str,
    dst_rel: &str,
    readonly: bool,
    dest_hold: Option<Duration>,
) -> (svapna_store::WorkspaceRecord, Duration) {
    let source = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(lab.repo.join(src_rel))
        .expect("hold the source");
    let svwt = lab.svwt.clone();
    let rel = dst_rel.to_owned();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let worker = std::thread::spawn(move || {
        let dst = loop {
            let found = std::fs::read_dir(&svwt)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path().join(&rel))
                .find(|p| p.exists());
            if let Some(p) = found {
                break p;
            }
            if stop_thread.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        std::thread::sleep(Duration::from_millis(300));
        if readonly {
            let mut perms = std::fs::metadata(&dst).expect("dst").permissions();
            perms.set_readonly(true);
            std::fs::set_permissions(&dst, perms).expect("read-only");
        }
        let held = dest_hold.map(|_| {
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&dst)
                .expect("hold the destination")
        });
        std::thread::sleep(Duration::from_millis(100));
        drop(source);
        if let Some(hold) = dest_hold {
            let end = Instant::now() + hold;
            while Instant::now() < end && !stop_thread.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        drop(held);
        if readonly {
            let mut perms = std::fs::metadata(&dst).map(|m| m.permissions()).ok();
            if let Some(p) = perms.as_mut() {
                p.set_readonly(false);
                let _ = std::fs::set_permissions(&dst, p.clone());
            }
        }
    });
    let start = Instant::now();
    let rec = prepare_done(lab, &lab.chat());
    let took = start.elapsed();
    stop.store(true, Ordering::SeqCst);
    worker.join().expect("worker");
    (rec, took)
}

/// A checkout with `README` committed and the tracked files given as (rel, bytes).
fn lab_with(label: &str, tracked: &[(&str, &[u8])]) -> Lab {
    let lab = Lab::new(label);
    let mut files: Vec<(&str, &[u8])> = vec![("README.md", b"readme\n")];
    files.extend_from_slice(tracked);
    base_repo(&lab, &files);
    lab
}

/// The sizes of T-PERF-93: label and length.
fn sizes() -> Vec<(&'static str, u64)> {
    vec![
        ("s00-empty", 0),
        ("s01-one", 1),
        ("s02-8m-minus-1", IN_MEMORY_MAX - 1),
        ("s03-8m", IN_MEMORY_MAX),
        ("s04-8m-plus-1", IN_MEMORY_MAX + 1),
        ("s05-8m-64k-minus-1", IN_MEMORY_MAX + KB64 - 1),
        ("s06-8m-64k", IN_MEMORY_MAX + KB64),
        ("s07-8m-64k-plus-1", IN_MEMORY_MAX + KB64 + 1),
        ("s08-20m", 20 * MIB),
        ("s09-100m", 100 * MIB),
    ]
}

/// T-PERF-93: every size around 8 MiB, content kinds, a sparse file and a read-only source copy byte for byte; the digest equals main's; a temp is used only above 8 MiB.
#[test]
fn perf93_sizes_around_8_mib() {
    let lab = lab_with("c93", &[]);
    let mut expect: Vec<(String, PathBuf, u64)> = Vec::new();
    for (i, (label, len)) in sizes().into_iter().enumerate() {
        let rel = format!("f/{label}.bin");
        write_big(
            &lab.repo.join(&rel),
            len,
            u8::try_from(i).expect("small index"),
        );
        expect.push((rel.clone(), lab.repo.join(&rel), len));
    }
    let mixed =
        b"\xEF\xBB\xBFline one\r\nline two\r\n\0nul\0\rlone cr\nlast line, no newline".to_vec();
    put(&lab.repo, "f/k-content.txt", &mixed);
    expect.push((
        "f/k-content.txt".into(),
        lab.repo.join("f/k-content.txt"),
        mixed.len() as u64,
    ));
    let sparse = lab.repo.join("f/l-sparse.bin");
    put(&lab.repo, "f/l-sparse.bin", b"head");
    let sparse_ok = std::process::Command::new(r"C:\Windows\System32\fsutil.exe")
        .args(["sparse", "setflag"])
        .arg(&sparse)
        .output()
        .is_ok_and(|o| o.status.success());
    if sparse_ok {
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(&sparse)
            .expect("open sparse");
        f.set_len(100 * MIB).expect("grow");
        drop(f);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(&sparse)
            .expect("open sparse");
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(100 * MIB - 8)).expect("seek");
        f.write_all(b"tailtail").expect("tail");
        drop(f);
        expect.push(("f/l-sparse.bin".into(), sparse, 100 * MIB));
    } else {
        skip("perf93 row l", "no sparse files on this volume");
        std::fs::remove_file(&sparse).expect("remove");
    }
    let ro = put(&lab.repo, "f/m-readonly.bin", b"read only source");
    let mut perms = std::fs::metadata(&ro).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro, perms).expect("readonly source");
    expect.push(("f/m-readonly.bin".into(), ro.clone(), 16));
    #[cfg(feature = "test-support")]
    let streamed = hooks::watch_streamed();
    let rec = prepare_done(&lab, &lab.chat());
    let clone = ready_clone(&rec);
    let mut attr_digest = serde_json::Map::new();
    for (rel, src, len) in &expect {
        let dst = clone.join(rel);
        assert_same(src, &dst, rel);
        assert_eq!(std::fs::metadata(&dst).expect("dst").len(), *len, "{rel}");
        attr_digest.insert(rel.clone(), json!(attrs(&dst)));
    }
    let mut digest = copyout(&lab, &rec);
    digest["attrs"] = Value::Object(attr_digest);
    gold::same("93-sizes", &digest);
    #[cfg(feature = "test-support")]
    {
        let mut got = streamed.names();
        got.sort();
        let mut want: Vec<String> = expect
            .iter()
            .filter(|(_, _, len)| *len > IN_MEMORY_MAX)
            .map(|(rel, _, _)| rel.rsplit('/').next().unwrap_or(rel).to_owned())
            .collect();
        want.sort();
        assert_eq!(
            got, want,
            "files streamed through a temp: those over 8 MiB, no others"
        );
        assert_eq!(
            got.len(),
            got.iter().collect::<std::collections::BTreeSet<_>>().len()
        );
    }
    assert!(leftover_temps(&lab).is_empty());
}

/// T-PERF-96 (a, b, c): a source locked from the start, or from 1 MiB on, is skipped as locked after about 2 seconds; the digest equals main's.
#[test]
fn perf96_locked_sources_equal_main() {
    let lab = lab_with("c96", &[("tracked.bin", b"tracked original\n")]);
    write_big(&lab.repo.join("a-small.bin"), MIB, 1);
    write_big(&lab.repo.join("b-large.bin"), 20 * MIB, 2);
    write_big(&lab.repo.join("tracked.bin"), 20 * MIB, 3);
    let a = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(lab.repo.join("a-small.bin"))
        .expect("lock a");
    let b = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(lab.repo.join("b-large.bin"))
        .expect("lock b");
    let range = RangeLock::start(&lab, &lab.repo.join("tracked.bin"), MIB, "c96");
    let start = Instant::now();
    let rec = prepare_done(&lab, &lab.chat());
    let took = start.elapsed();
    drop((a, b));
    range.finish();
    ready_clone(&rec);
    assert!(
        took >= Duration::from_secs(5),
        "three locks are retried for 2 s each: {took:?}"
    );
    for name in ["a-small.bin", "b-large.bin", "tracked.bin"] {
        assert_eq!(
            skipped_reason(&rec, name),
            Some(CopySkipReason::Locked),
            "{name}"
        );
    }
    let clone = clone_of(&rec);
    assert!(!clone.join("a-small.bin").exists() && !clone.join("b-large.bin").exists());
    assert_eq!(
        lf(&read(&clone.join("tracked.bin"))),
        b"tracked original\n",
        "the destination is untouched"
    );
    assert!(leftover_temps(&lab).is_empty());
    gold::same("96-locked", &copyout(&lab, &rec));
}

/// T-PERF-99 (a): a read-only destination and an in-memory (4 MiB) source: the outcome is main's (the result is recorded on main).
#[test]
fn perf99_readonly_destination_in_memory() {
    let lab = lab_with("c99a", &[("ro.bin", b"tracked original\n")]);
    write_big(&lab.repo.join("ro.bin"), 4 * MIB, 7);
    let (rec, _) = stalled_prepare(&lab, "ro.bin", "ro.bin", true, None);
    let mut digest = copyout(&lab, &rec);
    digest["attempts"] = json!(rec.attempts);
    gold::same("99-readonly-in-memory", &digest);
}

/// T-PERF-101 (b): the in-memory write onto a destination held open without write sharing fails as a write fails (recorded on main).
#[test]
fn perf101_in_memory_write_failure() {
    let lab = lab_with("c101b", &[("held.bin", b"tracked original\n")]);
    write_big(&lab.repo.join("held.bin"), 100 * 1024, 5);
    let (rec, _) = stalled_prepare(
        &lab,
        "held.bin",
        "held.bin",
        false,
        Some(Duration::from_secs(8)),
    );
    gold::same("101-in-memory-write-failure", &copyout(&lab, &rec));
}

/// T-PERF-105: R1 plus large changed, tracked and untracked files: the digest equals main's, each blob equals `git hash-object` of its source, and the clone passes `fsck`.
#[test]
fn perf105_prepare_with_large_files() {
    let lab = lab_with(
        "c105",
        &[
            ("t12.bin", b"one\n"),
            ("t8.bin", b"two\n"),
            ("t8p1.bin", b"three\n"),
            (".gitignore", b"*.log\n"),
        ],
    );
    write_big(&lab.repo.join("t12.bin"), 12 * MIB, 1);
    write_big(&lab.repo.join("t8.bin"), IN_MEMORY_MAX, 2);
    write_big(&lab.repo.join("t8p1.bin"), IN_MEMORY_MAX + 1, 3);
    write_big(&lab.repo.join("u20.bin"), 20 * MIB, 4);
    write_big(&lab.repo.join("u9.bin"), 9 * MIB, 5);
    put(&lab.repo, "ign.log", b"ignored sibling");
    let rec = prepare_done(&lab, &lab.chat());
    let clone = ready_clone(&rec);
    let listing = lab.hg(&clone, &["ls-tree", "-r", "HEAD"]);
    for name in ["t12.bin", "t8.bin", "t8p1.bin", "u20.bin", "u9.bin"] {
        let want = lab.hg(&lab.repo, &["hash-object", name]);
        let line = listing
            .lines()
            .find(|l| l.ends_with(&format!("\t{name}")))
            .unwrap_or_else(|| panic!("{name} not in the baseline: {listing}"));
        assert!(line.contains(&want), "{name}: {line} vs {want}");
        assert_same(&lab.repo.join(name), &clone.join(name), name);
    }
    assert!(!clone.join("ign.log").exists());
    let fsck = lab.hg_out(&clone, &["fsck", "--no-dangling"]);
    assert!(
        fsck.status.success(),
        "{}",
        String::from_utf8_lossy(&fsck.stderr)
    );
    assert!(leftover_temps(&lab).is_empty());
    gold::same("105-large-files", &copyout(&lab, &rec));
}

#[cfg(feature = "test-support")]
mod hooks {
    use std::cell::RefCell;
    use std::io;
    use std::rc::Rc;

    use svapna_agent::seams;

    /// The names of the files that got a temp, found by pairing each temp with the file whose chunk was read last.
    pub struct Streamed {
        names: Rc<RefCell<Vec<String>>>,
    }

    impl Streamed {
        pub fn names(&self) -> Vec<String> {
            self.names.borrow().clone()
        }
    }

    pub fn watch_streamed() -> Streamed {
        let last = Rc::new(RefCell::new(String::new()));
        let names = Rc::new(RefCell::new(Vec::new()));
        let l = Rc::clone(&last);
        seams::set_copy_chunk_hook(Some(Box::new(move |src, _| {
            *l.borrow_mut() = src
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        })));
        let n = Rc::clone(&names);
        seams::set_copy_temp_hook(Some(Box::new(move |_| {
            n.borrow_mut().push(last.borrow().clone());
        })));
        Streamed { names }
    }

    pub fn clear() {
        seams::set_copy_chunk_hook(None);
        seams::set_copy_temp_hook(None);
        seams::set_copy_write_fault(None);
        seams::set_copy_rename_fault(None);
        seams::set_copy_timeout(None);
    }

    pub fn os_error(code: i32) -> io::Error {
        io::Error::from_raw_os_error(code)
    }
}

#[cfg(feature = "test-support")]
mod seams {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use svapna_agent::CancelToken;
    use svapna_agent::seams;
    use svapna_agent::workspace::Prepared;

    use super::hooks::{clear, os_error};
    use super::*;

    fn temps_in(clone: &Path) -> Vec<String> {
        temps(clone)
    }

    /// T-PERF-94 (a, b, d): a file that grows past 8 MiB mid-read, one that grows by a byte at the limit, and one that shrinks: the destination holds what the reader saw up to EOF.
    #[test]
    fn perf94_growing_and_shrinking() {
        for (name, start_len, seed) in [
            ("grow-past", IN_MEMORY_MAX - 1, 1u8),
            ("grow-at-limit", IN_MEMORY_MAX, 2),
            ("shrink", 12 * MIB, 3),
        ] {
            let lab = lab_with(&format!("c94{seed}"), &[]);
            let rel = format!("{name}.bin");
            write_big(&lab.repo.join(&rel), start_len, seed);
            let done = Rc::new(Cell::new(false));
            let at = Rc::new(Cell::new(0u64));
            let d = Rc::clone(&done);
            let a = Rc::clone(&at);
            let kind = name;
            seams::set_copy_chunk_hook(Some(Box::new(move |src, copied| {
                if d.get() {
                    return;
                }
                match kind {
                    "grow-past" if copied >= MIB => {
                        let mut f = std::fs::OpenOptions::new()
                            .append(true)
                            .open(src)
                            .expect("append");
                        f.write_all(&big_prefix(4 * MIB, 9)).expect("grow");
                    }
                    "grow-at-limit" if copied >= IN_MEMORY_MAX => {
                        let mut f = std::fs::OpenOptions::new()
                            .append(true)
                            .open(src)
                            .expect("append");
                        f.write_all(b"+").expect("grow");
                    }
                    "shrink" if copied >= 2 * MIB => {
                        let f = std::fs::OpenOptions::new()
                            .write(true)
                            .open(src)
                            .expect("open");
                        f.set_len(MIB).expect("shrink");
                    }
                    _ => return,
                }
                a.set(copied);
                d.set(true);
            })));
            let rec = prepare_done(&lab, &lab.chat());
            clear();
            let clone = ready_clone(&rec);
            assert!(done.get(), "{name}: the hook never ran");
            let dst = clone.join(&rel);
            if name == "shrink" {
                let want = big_prefix(at.get(), seed);
                assert_eq!(
                    read(&dst),
                    want,
                    "{name}: the bytes read before the file shrank"
                );
            } else {
                assert_same(&lab.repo.join(&rel), &dst, name);
            }
            assert!(temps_in(&clone).is_empty(), "{name}");
        }
    }

    /// T-PERF-94 (c): a file that never stops growing ends by the deadline, not in a loop; no temp survives.
    #[test]
    fn perf94_endless_growth_hits_the_deadline() {
        let lab = lab_with("c94c", &[]);
        write_big(&lab.repo.join("endless.bin"), 2 * MIB, 4);
        seams::set_copy_timeout(Some(Duration::from_secs(3)));
        seams::set_copy_chunk_hook(Some(Box::new(|src, copied| {
            if copied >= MIB {
                let mut f = std::fs::OpenOptions::new()
                    .append(true)
                    .open(src)
                    .expect("append");
                f.write_all(&vec![7u8; MIB as usize]).expect("grow");
            }
        })));
        let start = Instant::now();
        let rec = prepare_done(&lab, &lab.chat());
        let took = start.elapsed();
        clear();
        assert_eq!(rec.state, WorkspaceState::Failed, "{rec:?}");
        assert!(
            rec.message
                .as_deref()
                .is_some_and(|m| m.contains("took more than")),
            "{rec:?}"
        );
        assert!(took < Duration::from_secs(30), "{took:?}");
        assert!(leftover_temps(&lab).is_empty());
    }

    /// T-PERF-95: each temp is directly in the clone's `.git`, named `svapna-copy-<pid>-<id>.tmp`, never repeated.
    #[test]
    fn perf95_temp_name_place_and_uniqueness() {
        let lab = lab_with("c95", &[]);
        for i in 0..3u8 {
            write_big(&lab.repo.join(format!("f{i}.bin")), 10 * MIB, i);
        }
        let seen = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let s = Rc::clone(&seen);
        seams::set_copy_temp_hook(Some(Box::new(move |p| {
            assert!(p.exists(), "the temp exists when the hook runs");
            s.borrow_mut().push(p.to_path_buf());
        })));
        let rec = prepare_done(&lab, &lab.chat());
        clear();
        let clone = ready_clone(&rec);
        let seen = seen.borrow();
        assert_eq!(seen.len(), 3);
        let names: std::collections::BTreeSet<String> = seen
            .iter()
            .map(|p| p.file_name().expect("name").to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 3, "unique names: {names:?}");
        for p in seen.iter() {
            assert_eq!(
                p.parent().map(Path::to_path_buf),
                Some(clone.join(".git")),
                "{p:?}"
            );
            let name = p.file_name().expect("name").to_string_lossy().into_owned();
            let middle = name
                .strip_prefix("svapna-copy-")
                .and_then(|n| n.strip_suffix(".tmp"))
                .unwrap_or_else(|| panic!("{name}"));
            let (pid, id) = middle.split_once('-').expect("pid-id");
            assert!(
                pid.chars().all(|c| c.is_ascii_digit()) && !pid.is_empty(),
                "{name}"
            );
            assert!(
                id.len() >= 16 && id.chars().all(|c| c.is_ascii_hexdigit()),
                "{name}"
            );
            assert!(!p.exists(), "{name} survived");
        }
        assert_eq!(lab.hg(&clone, &["status", "--porcelain"]), "");
    }

    /// T-PERF-96 (d, f): a lock from 1 MiB on that goes after 0.5 s lets the copy finish; one that goes after 2.5 s is too late. The destination is untouched on the skip (T-PERF-103).
    #[test]
    fn perf96_lock_released_in_time_and_too_late() {
        for (tag, release_after_ms) in [("d", 500u64), ("f", 2500)] {
            let lab = lab_with(
                &format!("c96{tag}"),
                &[("tracked.bin", b"tracked original\n")],
            );
            write_big(&lab.repo.join("tracked.bin"), 20 * MIB, 3);
            let lock = Arc::new(RangeLock::start(
                &lab,
                &lab.repo.join("tracked.bin"),
                MIB,
                tag,
            ));
            let hit = Rc::new(Cell::new(false));
            let h = Rc::clone(&hit);
            let l = Arc::clone(&lock);
            seams::set_copy_chunk_hook(Some(Box::new(move |_, copied| {
                if copied >= MIB && !h.get() {
                    h.set(true);
                    let l = Arc::clone(&l);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(release_after_ms));
                        l.release();
                    });
                }
            })));
            let rec = prepare_done(&lab, &lab.chat());
            clear();
            let clone = ready_clone(&rec);
            assert!(hit.get());
            if tag == "d" {
                assert_same(
                    &lab.repo.join("tracked.bin"),
                    &clone.join("tracked.bin"),
                    "released in time",
                );
                assert_eq!(skipped_reason(&rec, "tracked.bin"), None);
            } else {
                assert_eq!(
                    skipped_reason(&rec, "tracked.bin"),
                    Some(CopySkipReason::Locked)
                );
                assert_eq!(
                    lf(&read(&clone.join("tracked.bin"))),
                    b"tracked original\n",
                    "the destination is untouched"
                );
            }
            assert!(temps_in(&clone).is_empty());
            if let Ok(lock) = Arc::try_unwrap(lock) {
                lock.finish();
            }
        }
    }

    /// Cancels a copy at one point and returns how long it took to end; it leaves no temp and no source handle open.
    fn cancelled_copy(tag: &str, len: u64, when: &'static str) -> Duration {
        let lab = lab_with(&format!("c97{tag}"), &[]);
        write_big(&lab.repo.join("c.bin"), len, 1);
        let token = Arc::new(CancelToken::new());
        let cancelled_at = Rc::new(Cell::new(None::<Instant>));
        let temp_path = Rc::new(RefCell::new(None::<PathBuf>));
        {
            let (t, c) = (Arc::clone(&token), Rc::clone(&cancelled_at));
            if when == "temp" {
                let tp = Rc::clone(&temp_path);
                seams::set_copy_temp_hook(Some(Box::new(move |p| {
                    *tp.borrow_mut() = Some(p.to_path_buf());
                    c.set(Some(Instant::now()));
                    t.cancel();
                })));
            } else {
                seams::set_copy_chunk_hook(Some(Box::new(move |_, copied| {
                    if c.get().is_none()
                        && ((when == "first" && copied == 0) || (when == "mid" && copied >= MIB))
                    {
                        c.set(Some(Instant::now()));
                        t.cancel();
                    }
                })));
            }
        }
        let out = prepare_with(&lab, &lab.chat(), &token);
        let back = Instant::now();
        clear();
        assert!(matches!(out, Prepared::Cancelled), "{tag}");
        let at = cancelled_at.get().expect("the cancel ran");
        if let Some(p) = temp_path.borrow().as_ref() {
            assert!(!p.exists(), "{tag}: the temp survived");
        }
        assert!(leftover_temps(&lab).is_empty(), "{tag}");
        std::fs::remove_file(lab.repo.join("c.bin")).expect("the source has no open handle left");
        back - at
    }

    /// T-PERF-97: a cancel at any point returns `Cancelled` within a second, the best of up to three runs, leaves no temp and no source handle open.
    #[test]
    fn perf97_cancel_mid_copy() {
        for (tag, len, when) in [
            ("temp-made", 20 * MIB, "temp"),
            ("before-first-chunk", 20 * MIB, "first"),
            ("in-memory", 4 * MIB, "mid"),
        ] {
            let second = Duration::from_secs(1);
            let mut runs = Vec::new();
            while runs.len() < 3 && runs.iter().all(|took| *took >= second) {
                runs.push(cancelled_copy(tag, len, when));
            }
            assert!(runs.iter().any(|took| *took < second), "{tag}: {runs:?}");
        }
    }

    /// T-PERF-98: the copy's deadline passing mid-copy fails the prepare (W7), within a second of the next chunk, with no temp left.
    #[test]
    fn perf98_deadline_mid_copy() {
        for (tag, len) in [("streamed", 20 * MIB), ("in-memory", 4 * MIB)] {
            let lab = lab_with(&format!("c98{tag}"), &[]);
            write_big(&lab.repo.join("d.bin"), len, 1);
            seams::set_copy_timeout(Some(Duration::from_secs(4)));
            let slept = Rc::new(Cell::new(false));
            let s = Rc::clone(&slept);
            seams::set_copy_chunk_hook(Some(Box::new(move |_, copied| {
                if copied >= MIB && !s.get() {
                    s.set(true);
                    std::thread::sleep(Duration::from_millis(4300));
                }
            })));
            let rec = prepare_done(&lab, &lab.chat());
            clear();
            assert!(slept.get());
            assert_eq!(rec.state, WorkspaceState::Failed, "{tag}: {rec:?}");
            assert!(
                rec.message
                    .as_deref()
                    .is_some_and(|m| m.contains("took more than")),
                "{tag}: {rec:?}"
            );
            assert!(rec.path.is_none());
            assert!(leftover_temps(&lab).is_empty(), "{tag}");
        }
    }

    /// T-PERF-99 (b): a read-only destination under a streamed copy has its attribute cleared and is replaced (today's spec as written).
    #[test]
    fn perf99_readonly_destination_streamed() {
        let lab = lab_with("c99b", &[("ro.bin", b"tracked original\n")]);
        write_big(&lab.repo.join("ro.bin"), 20 * MIB, 7);
        let (rec, _) = stalled_prepare(&lab, "ro.bin", "ro.bin", true, None);
        let clone = ready_clone(&rec);
        assert_same(&lab.repo.join("ro.bin"), &clone.join("ro.bin"), "ro.bin");
        assert_eq!(
            attrs(&clone.join("ro.bin")) & 1,
            0,
            "the replaced file is not read-only"
        );
        assert!(temps_in(&clone).is_empty());
    }

    /// T-PERF-100: a rename that fails for a while and then works, with a real lock and with injected sharing violations.
    #[test]
    fn perf100_rename_fails_then_succeeds() {
        let lab = lab_with("c100a", &[("held.bin", b"tracked original\n")]);
        write_big(&lab.repo.join("held.bin"), 20 * MIB, 5);
        let attempts = Rc::new(Cell::new(0u32));
        let a = Rc::clone(&attempts);
        seams::set_copy_rename_fault(Some(Box::new(move |n| {
            a.set(n);
            None
        })));
        let (rec, _) = stalled_prepare(
            &lab,
            "held.bin",
            "held.bin",
            false,
            Some(Duration::from_millis(1200)),
        );
        clear();
        let clone = ready_clone(&rec);
        assert_same(
            &lab.repo.join("held.bin"),
            &clone.join("held.bin"),
            "after the lock went",
        );
        assert!(
            attempts.get() >= 2,
            "the rename was retried: {} attempts",
            attempts.get()
        );
        assert!(temps_in(&clone).is_empty());

        let lab = lab_with("c100e", &[("f.bin", b"tracked original\n")]);
        write_big(&lab.repo.join("f.bin"), 20 * MIB, 6);
        let tries = Rc::new(Cell::new(0u32));
        let t = Rc::clone(&tries);
        seams::set_copy_rename_fault(Some(Box::new(move |n| {
            t.set(n);
            (n <= 2).then(|| os_error(32))
        })));
        let rec = prepare_done(&lab, &lab.chat());
        clear();
        let clone = ready_clone(&rec);
        assert_eq!(tries.get(), 3, "failed twice, worked the third time");
        assert_same(
            &lab.repo.join("f.bin"),
            &clone.join("f.bin"),
            "after two injected failures",
        );
        assert!(temps_in(&clone).is_empty());
    }

    /// T-PERF-101 (a): a rename that never works gives up as a write failure does, the destination keeps its bytes, no temp stays.
    #[test]
    fn perf101_rename_keeps_failing() {
        let lab = lab_with("c101a", &[("held.bin", b"tracked original\n")]);
        write_big(&lab.repo.join("held.bin"), 20 * MIB, 5);
        let start = Instant::now();
        let (rec, _) = stalled_prepare(
            &lab,
            "held.bin",
            "held.bin",
            false,
            Some(Duration::from_secs(8)),
        );
        let took = start.elapsed();
        assert_eq!(rec.state, WorkspaceState::Failed, "{rec:?}");
        assert!(took < Duration::from_secs(10), "{took:?}");
        assert!(leftover_temps(&lab).is_empty());
        let message = norm(&lab, rec.message.as_deref().unwrap_or_default());
        let in_memory = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/perf/z6-101-in-memory-write-failure.json"),
        )
        .expect("main's recorded in-memory failure");
        let want: Value = serde_json::from_str(&in_memory).expect("json");
        assert_eq!(want["state"], "Failed");
        let main_message = want["message"].as_str().unwrap_or_default();
        let code = |m: &str| {
            m.rsplit_once("(os error ")
                .and_then(|(_, t)| t.trim_end_matches(')').parse::<i32>().ok())
        };
        assert!(
            matches!(code(&message), Some(5 | 32)),
            "an OS lock error: {message}"
        );
        assert!(matches!(code(main_message), Some(5 | 32)), "{main_message}");
    }

    /// T-PERF-102: no temp is left when a write fails or a panic unwinds through the copy.
    #[test]
    fn perf102_write_fault_and_panic_leave_no_temp() {
        let lab = lab_with("c102a", &[]);
        write_big(&lab.repo.join("w.bin"), 20 * MIB, 1);
        let seen = Rc::new(RefCell::new(None::<PathBuf>));
        let s = Rc::clone(&seen);
        seams::set_copy_temp_hook(Some(Box::new(move |p| {
            *s.borrow_mut() = Some(p.to_path_buf());
        })));
        seams::set_copy_write_fault(Some(Box::new(|written| {
            (written >= 9 * MIB).then(|| std::io::Error::other("injected: disk full"))
        })));
        let rec = prepare_done(&lab, &lab.chat());
        clear();
        assert_eq!(rec.state, WorkspaceState::Failed, "{rec:?}");
        let temp = seen.borrow().clone().expect("a temp was made");
        assert!(!temp.exists());
        assert!(leftover_temps(&lab).is_empty());

        let lab = lab_with("c102b", &[]);
        write_big(&lab.repo.join("p.bin"), 20 * MIB, 2);
        let seen = Rc::new(RefCell::new(None::<PathBuf>));
        let s = Rc::clone(&seen);
        seams::set_copy_temp_hook(Some(Box::new(move |p| {
            *s.borrow_mut() = Some(p.to_path_buf());
        })));
        seams::set_copy_chunk_hook(Some(Box::new(|_, copied| {
            assert!(copied < 10 * MIB, "injected panic in the chunk loop");
        })));
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            prepare_done(&lab, &lab.chat())
        }));
        clear();
        assert!(out.is_err(), "the panic went through");
        let temp = seen.borrow().clone().expect("a temp was made");
        assert!(!temp.exists(), "the drop guard removed the temp");
        assert!(leftover_temps(&lab).is_empty());
    }

    /// T-PERF-103: on a skip the destination keeps its bytes, size, attributes and modification time.
    #[test]
    fn perf103_destination_untouched_on_skip() {
        let lab = lab_with("c103", &[("tracked.bin", b"tracked original\n")]);
        write_big(&lab.repo.join("tracked.bin"), 20 * MIB, 3);
        let before = Rc::new(RefCell::new(None::<(u64, std::time::SystemTime, u32)>));
        let b = Rc::clone(&before);
        let svwt = lab.svwt.clone();
        seams::set_copy_chunk_hook(Some(Box::new(move |_, copied| {
            if copied == 0 && b.borrow().is_none() {
                let dst = std::fs::read_dir(&svwt)
                    .expect("svwt")
                    .flatten()
                    .map(|e| e.path().join("tracked.bin"))
                    .find(|p| p.exists())
                    .expect("the clone's file");
                let m = std::fs::metadata(&dst).expect("meta");
                *b.borrow_mut() =
                    Some((m.len(), m.modified().expect("mtime"), m.file_attributes()));
            }
        })));
        let lock = RangeLock::start(&lab, &lab.repo.join("tracked.bin"), MIB, "c103");
        let rec = prepare_done(&lab, &lab.chat());
        clear();
        lock.finish();
        let clone = ready_clone(&rec);
        assert_eq!(
            skipped_reason(&rec, "tracked.bin"),
            Some(CopySkipReason::Locked)
        );
        let m = std::fs::metadata(clone.join("tracked.bin")).expect("meta");
        let after = (m.len(), m.modified().expect("mtime"), m.file_attributes());
        assert_eq!((*before.borrow()).expect("the hook ran"), after);
        assert_eq!(lf(&read(&clone.join("tracked.bin"))), b"tracked original\n");
    }
}
