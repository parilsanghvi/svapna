//! The caps on files and bytes, the order they are spent in, growth during the copy and the bounded list: T-O2-16 to 19, 68.

use std::cell::Cell;
use std::io::Write as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use svapna_agent::seams;
use svapna_protocol::CopySkipReason;

use crate::w::*;

const KIB: usize = 1024;
const MIB: u64 = 1024 * 1024;

/// Caps for the clones made on this thread, the real ones again when dropped.
struct Caps;

impl Caps {
    fn set(files: u64, bytes: u64) -> Self {
        seams::set_ignored_caps(Some((files, bytes)));
        Self
    }
}

impl Drop for Caps {
    fn drop(&mut self) {
        seams::set_ignored_caps(None);
    }
}

/// The skip for an item a cap left out, with the files and bytes its scan found.
fn capped(done: &Done, path: &str) -> (CopySkipReason, u64, u64) {
    let mut found = done.ignored().skipped.iter().filter(|s| s.path == path);
    let skip = found.next().unwrap_or_else(|| panic!("no skip for {path}"));
    assert!(found.next().is_none(), "two entries for {path}");
    let size = (skip.files.expect("files"), skip.bytes.expect("bytes"));
    (skip.reason, size.0, size.1)
}

/// T-O2-16: both caps at their exact edge and one past it, on small caps; skipped files, folders and empty folders count toward neither (I9, SQ6, N4).
#[test]
fn t16_edges() {
    let w = W::new("t16");
    w.fill("t-six", 60, 1);
    w.fill("t-heavy", 1, 101);
    let kept = put(w.lab.base(), "store/a", "hard\n");
    for i in 0..8 {
        w.lab.put("t-links/real/x", "");
        let link = w.lab.repo.join(format!("t-links/{i}"));
        std::fs::hard_link(&kept, link).expect("hard link");
    }
    std::fs::remove_file(w.lab.repo.join("t-links/real/x")).expect("empty it");
    w.fill("t-five/a/b/c", 2, 20);
    w.fill("t-five/d/e", 2, 20);
    w.fill("t-five", 1, 20);
    std::fs::create_dir_all(w.lab.repo.join("t-five/empty/deeper")).expect("mkdir");
    std::fs::create_dir_all(w.lab.repo.join("t-empty")).expect("mkdir");
    w.fill("t-one", 1, 0);
    let _caps = Caps::set(5, 100);
    let globs = [
        "t-empty/", "t-six/", "t-heavy/", "t-links/", "t-five/", "t-one/",
    ];
    let done = w.copy(&globs);
    assert_eq!(done.items(), ["t-five"]);
    let report = done.ignored();
    assert_eq!((report.copied, report.bytes), (5, 100));
    let (reason, files, _) = capped(&done, "t-six");
    assert_eq!(reason, CopySkipReason::CountCap);
    assert_eq!(files, 6, "the scan went on past the cap");
    assert_eq!(capped(&done, "t-heavy"), (CopySkipReason::SizeCap, 1, 101));
    assert_eq!(capped(&done, "t-one"), (CopySkipReason::CountCap, 1, 0));
    assert_eq!(report.cap_skipped, 3);
    let links = report.skipped.iter();
    let links: Vec<_> = links
        .filter(|s| s.reason == CopySkipReason::HardLink)
        .collect();
    assert_eq!(links.len(), 8);
    assert!(links.iter().all(|s| s.files.is_none() && s.bytes.is_none()));
    assert_eq!(report.skipped.len(), 11);
    let clone = done.clone();
    for name in ["t-six", "t-heavy", "t-links", "t-one", "t-empty"] {
        assert!(!clone.join(name).exists(), "{name}");
    }
    assert!(!clone.join("t-five/empty").exists());
}

/// T-O2-15, 16: files the clone doesn't ignore free the room they seemed to take, with one more ignore check for the rest of the folder (I6, I9, the PR1 rulings).
#[test]
fn t16_room_freed_by_not_ignored() {
    let w = W::new("t16n");
    let r = &w.lab.repo;
    w.lab.put(".gitignore", "sub/.gitignore\n");
    w.lab.put("sub/a.txt", "a\n");
    w.lab.hg(r, &["add", "-A", "--", ".gitignore", "sub"]);
    w.lab.hg(r, &["commit", "-q", "-m", "sub"]);
    w.lab.put("sub/.gitignore", "big/\n");
    w.fill("sub/big", 6, 1);
    w.lab.put("sub/big/.gitignore", "keep*\n.gitignore\n");
    for i in 0..4 {
        w.lab.put(&format!("sub/big/keep{i}"), "k\n");
    }
    let spy = w.lab.spy(&serde_json::json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let _caps = Caps::set(5, 1_000);
    let done = w.copy_in(&env, &["sub/big/"]);
    assert_eq!(done.items(), ["sub/big"]);
    assert_eq!(done.ignored().copied, 5);
    let skips = done.skips();
    assert_eq!(skips.len(), 6, "{skips:?}");
    assert!(skips.iter().all(|s| s.1 == CopySkipReason::NotIgnored));
    assert_eq!(calls(&spy, "check-ignore").len(), 2);
}

/// T-O2-17: the list's order decides what fits, an item that doesn't fit is left out whole with one sized entry, and a later smaller one is still copied (I8, I9, I11, K2-5, K2-6).
#[test]
fn t17_order_spends_the_caps() {
    let w = W::new("t17");
    std::fs::remove_dir_all(w.lab.repo.join("node_modules")).expect("clear");
    w.fill("node_modules", 50, KIB / 2);
    w.fill("gen-big", 2, 90 * KIB);
    w.fill("gen-many", 250, 1);
    w.fill("t-small", 3, 300);
    let _caps = Caps::set(200, 200 * KIB as u64);
    let modules = ["node_modules", "packages/a/node_modules"];
    let big = (CopySkipReason::SizeCap, 2, 180 * KIB as u64);
    let done = w.copy(&["node_modules/", "gen-big/"]);
    assert_eq!(done.items(), modules);
    assert_eq!(capped(&done, "gen-big"), big);
    assert_eq!(done.ignored().skipped.len(), 1);
    assert_eq!(done.ignored().cap_skipped, 1);
    let done = w.copy(&["gen-big/", "node_modules/", "t-small/"]);
    assert_eq!(done.items(), ["gen-big", modules[1], "t-small"]);
    assert_eq!(capped(&done, modules[0]).0, CopySkipReason::SizeCap);
    assert_eq!(done.ignored().cap_skipped, 1);
    let done = w.copy(&["gen-many/", "t-small/"]);
    assert_eq!(done.items(), ["t-small"]);
    let (reason, files, _) = capped(&done, "gen-many");
    assert_eq!((reason, files), (CopySkipReason::CountCap, 201));
}

/// T-O2-16: the real size cap is 200 times 2^20 bytes: exactly that is copied, one byte more is not (I9).
#[test]
fn t16_real_size_cap() {
    let w = W::new("t16r");
    for (name, size) in [("t-over/x", 200 * MIB + 1), ("t-edge/x", 200 * MIB)] {
        let path = w.lab.put(name, "");
        let file = std::fs::OpenOptions::new().write(true).open(path);
        file.and_then(|f| f.set_len(size)).expect("size");
    }
    let done = w.copy(&["t-over/", "t-edge/", ".env"]);
    let over = (CopySkipReason::SizeCap, 1, 200 * MIB + 1);
    assert_eq!(capped(&done, "t-over"), over);
    assert_eq!(done.items(), ["t-edge"]);
    assert_eq!(done.ignored().cap_skipped, 3);
}

/// T-O2-18 (a): a file that grows past the cap while it is copied stops there, its item is taken out whole and a later one is copied (I9, L2, SQ13).
#[test]
fn t18_grows_in_bytes() {
    let w = W::new("t18");
    w.fill("t-a", 2, KIB);
    w.lab.put("t-grow/a.txt", "a\n");
    w.lab
        .put("t-grow/big.bin", vec![b'g'; 8 * 1024 * KIB + KIB]);
    w.fill("t-z", 2, 10);
    let room = 10 * MIB;
    let _caps = Caps::set(100, room);
    let most = Rc::new(Cell::new(0));
    let temp: Rc<Cell<Option<PathBuf>>> = Rc::default();
    let (seen, of) = (Rc::clone(&most), Rc::clone(&temp));
    seams::set_copy_temp_hook(Some(Box::new(move |path| {
        of.set(Some(path.to_path_buf()));
    })));
    seams::set_copy_chunk_hook(Some(Box::new(move |src, copied| {
        if src.ends_with("big.bin") {
            if copied == 0 {
                let mut file = std::fs::OpenOptions::new()
                    .append(true)
                    .open(src)
                    .expect("grow");
                file.write_all(&vec![b'h'; 4 * 1024 * KIB]).expect("grow");
            }
            if let Some(path) = temp.take() {
                let size = std::fs::metadata(&path).map_or(0, |m| m.len());
                seen.set(seen.get().max(size));
                temp.set(Some(path));
            }
        }
    })));
    let done = w.copy(&["t-a/", "t-grow/", "t-z/"]);
    seams::set_copy_chunk_hook(None);
    seams::set_copy_temp_hook(None);
    assert_eq!(done.items(), ["t-a", "t-z"]);
    assert_eq!(capped(&done, "t-grow").0, CopySkipReason::SizeCap);
    assert_eq!(done.ignored().cap_skipped, 1);
    assert!(most.get() > 8 * MIB, "the partial copy was never seen");
    assert!(most.get() + 2 * KIB as u64 <= room, "{}", most.get());
    assert!(!done.clone().join("t-grow").exists());
}

/// T-O2-18 (b): an item that grows past the file cap while it is copied is taken out whole with `countCap` (I9).
#[test]
fn t18_grows_in_files() {
    let w = W::new("t18f");
    w.fill("t-a", 5, 1);
    w.fill("t-grow", 3, 1);
    w.fill("t-z", 2, 1);
    let _caps = Caps::set(10, 1_000);
    let grow = w.lab.repo.join("t-grow");
    seams::set_ignored_copy_fault(Some(Box::new(move |src| {
        if src.ends_with("t-grow/00001") {
            for i in 10..20 {
                std::fs::write(grow.join(format!("{i:05}")), "x").expect("grow");
            }
        }
        None
    })));
    let done = w.attempt(&w.lab.env, &listing(&["t-a/", "t-grow/", "t-z/"]));
    seams::set_ignored_copy_fault(None);
    assert_eq!(done.items(), ["t-a", "t-z"]);
    assert_eq!(capped(&done, "t-grow").0, CopySkipReason::CountCap);
    assert_eq!(done.ignored().cap_skipped, 1);
}

/// T-O2-19: the list holds 1,000 entries, the first in copy order, and `more` counts the rest (I11, K2-6).
#[test]
fn t19_bounded_list() {
    let w = W::new("t19");
    let r = &w.lab.repo;
    w.lab.put(".gitignore", "sub/.gitignore\n");
    w.lab.put("sub/a.txt", "a\n");
    w.lab.hg(r, &["add", "-A", "--", ".gitignore", "sub"]);
    w.lab.hg(r, &["commit", "-q", "-m", "sub"]);
    w.lab.put("sub/.gitignore", "full/\nmany/\n");
    w.fill("sub/full", 1_000, 0);
    w.fill("sub/many", 1_300, 0);
    for (folder, more) in [("sub/full", 0), ("sub/many", 300)] {
        let done = w.copy(&[folder]);
        let report = done.ignored();
        assert_eq!((report.skipped.len(), report.more), (1_000, more));
        assert_eq!((report.copied, report.cap_skipped), (0, 0));
        for (i, skip) in report.skipped.iter().enumerate() {
            let want = format!("{folder}/{i:05}");
            assert_eq!(bare(skip), (want.as_str(), CopySkipReason::NotIgnored));
        }
        assert!(read(&w.record_file(&done.chat)).len() < 1_000_000);
    }
}

/// T-O2-16, 19, 71 (HEAVY): the real file cap at 20,000 and one past it, 30,000 skips, one ignore check for a whole folder.
#[test]
#[ignore = "o2_heavy: on demand before the PR, 50,000 files"]
fn o2_heavy_file_cap() {
    let w = W::new("heavy");
    w.fill("t-edge", 20_000, 1);
    w.fill("t-over", 20_001, 1);
    let spy = w.lab.spy(&serde_json::json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = w.copy_in(&env, &["t-over/", "t-edge/"]);
    let over = (CopySkipReason::CountCap, 20_001, 20_001);
    assert_eq!(capped(&done, "t-over"), over);
    assert_eq!(done.items(), ["t-edge"]);
    assert_eq!(done.ignored().copied, 20_000);
    assert_eq!(calls(&spy, "check-ignore").len(), 2);
}

/// While there is only one subscriber, a line first reached on a thread without one is switched off for all; this one hears nothing (#359).
static SECOND: LazyLock<tracing::Dispatch> =
    LazyLock::new(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));

/// When preparation logged that the ignored copy was over, its first line after the copy.
#[derive(Clone, Default)]
struct CopyEnd(Arc<Mutex<Option<Instant>>>);

struct IsCopyLine(bool);

impl tracing::field::Visit for IsCopyLine {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0 |= field.name() == "message"
            && format!("{value:?}") == "the project config was used for a clone";
    }
}

impl tracing::Subscriber for CopyEnd {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let now = Instant::now();
        let mut line = IsCopyLine(false);
        event.record(&mut line);
        if line.0 {
            *self.0.lock().expect("the end") = Some(now);
        }
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// T-O2-70 (HEAVY): the copy step, scan and copy together, stays under three times K2's median for each tree on the lab's drive, best of five (O2-A6).
#[test]
#[ignore = "o2_heavy: on demand on the dev PC, 32,000 files"]
fn o2_heavy_times() {
    let w = W::new("times");
    w.fill("t-deps", 7_000, 6_890);
    w.fill("t-npm", 4_500, 9_018);
    w.fill("t-tiny", 20_000, 1);
    let system = w.lab.base().starts_with("C:\\");
    let mut slow = Vec::new();
    for (folder, medians) in [
        ("t-deps", [5.9, 10.1]),
        ("t-npm", [4.0, 5.9]),
        ("t-tiny", [12.6, 24.4]),
    ] {
        let time = |_| {
            let from = Cell::new(None);
            LazyLock::force(&SECOND);
            let end = CopyEnd::default();
            let done = tracing::subscriber::with_default(end.clone(), || {
                w.attempt_for(&w.lab.env, &w.lab.chat(), 0, &|| {
                    from.set(Some(Instant::now()));
                    listing(&[folder])
                })
            });
            assert_eq!(done.items(), [folder]);
            let end = end.0.lock().expect("the end").expect("the copy's log line");
            (end - from.get().expect("the config was read")).as_secs_f64()
        };
        let times: Vec<f64> = (0..5).map(time).collect();
        let best = times.iter().copied().fold(f64::MAX, f64::min);
        println!("{folder}: best {best:.1} s of {times:.1?}");
        if best >= 3.0 * medians[usize::from(system)] {
            slow.push((folder, best));
        }
    }
    assert_eq!(slow.len(), 0, "{slow:?}");
}
