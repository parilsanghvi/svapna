//! Perf probe for PR 2C (Z6.0): the tools and the clone side on trees seeded in %TEMP%, ignored, prints, asserts nothing. Run alone: `cargo test --release -p svapna-agent --test perf_tools -- --ignored --nocapture --test-threads=1`; env `SVAPNA_PROBE_RUNS` (5), `SVAPNA_PROBE_TREE` (a real folder, only read), `SVAPNA_PROBE_BIG_MB` (1024).
#![expect(
    clippy::disallowed_methods,
    reason = "a probe runs git, PowerShell and its own binary"
)]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture builds its text with plain formatting"
)]
#![expect(
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "a probe turns byte and millisecond counts into floats and prints rows; one function per phase"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "p1_4/fixture.rs"]
mod fixture;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{BufWriter, Read as _, Write as _};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value, json};
use svapna_agent::CancelToken;
use svapna_agent::rules::RulesBook;
use svapna_agent::tools::walk::{EntryKind, compare_names, walk};
use svapna_agent::tools::{self, Sandbox, ToolContext, ToolRun, WalkSettings};
use svapna_agent::workspace::{self, Prepared, WorkspaceEnv};
use svapna_policy::RuleSet;
use svapna_store::{
    ChatId, GitLocatorInputs, ProjectId, Store, WorkspaceRecord, layout, locate_git,
};
use svapna_winsys::fsinfo;

const MIB: u64 = 1024 * 1024;
const MAX_FILE_BYTES: u64 = 10 * MIB;
const SNIFF: usize = 8 * 1024;
const NO_MATCH: &str = "zqxjvwpk";
const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
const TASK: &str = "0193a1b2-0000-7000-8000-0000000000c2";
const NEED_FREE_GB: f64 = 3.0;

const WORDS: [&str; 40] = [
    "let", "fn", "value", "count", "return", "self", "match", "struct", "impl", "string", "index",
    "buffer", "result", "error", "option", "some", "none", "path", "file", "folder", "name",
    "data", "item", "list", "map", "vec", "push", "into", "from", "parse", "read", "write", "line",
    "text", "size", "total", "check", "build", "open", "close",
];

fn never() -> bool {
    false
}

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn runs() -> usize {
    env_num("SVAPNA_PROBE_RUNS", 5).max(1)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / MIB as f64
}

fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n.max(1)).unwrap_or(1);
        usize::try_from(self.next() % n).unwrap_or(0)
    }
}

/// The numbers PowerShell reads for a process: peak working set, peak commit (`PeakPagefileUsage`), commit now, CPU.
#[derive(Clone, Copy, Default)]
struct Mem {
    peak_ws: f64,
    peak_commit: f64,
    commit: f64,
    cpu_ms: f64,
}

fn mem_of(pid: u32) -> Mem {
    let out = fixture::powershell(&format!(
        "$p=Get-Process -Id {pid}; \"$($p.PeakWorkingSet64) $($p.PeakPagedMemorySize64) $($p.PagedMemorySize64) $($p.TotalProcessorTime.TotalMilliseconds)\""
    ));
    let n: Vec<f64> = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(|t| t.replace(',', ".").parse().unwrap_or(0.0))
        .collect();
    let at = |i: usize| n.get(i).copied().unwrap_or(0.0);
    let m = MIB as f64;
    Mem {
        peak_ws: at(0) / m,
        peak_commit: at(1) / m,
        commit: at(2) / m,
        cpu_ms: at(3),
    }
}

fn own_cpu_ms() -> f64 {
    mem_of(std::process::id()).cpu_ms
}

/// Free GB on the drive holding `path`, or `None` if PowerShell could not say.
fn free_gb(path: &Path) -> Option<f64> {
    let drive = path.to_string_lossy().chars().next()?;
    let out = fixture::powershell(&format!("(Get-PSDrive {drive}).Free"));
    let bytes: f64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .replace(',', ".")
        .parse()
        .ok()?;
    Some(bytes / 1024.0 / 1024.0 / 1024.0)
}

/// A probe folder under %TEMP%, removed on drop (also on panic).
struct Guard(PathBuf);

impl Guard {
    /// A new folder under %TEMP%, or `None` (with a message) when its drive has under 3 GB free.
    fn new(label: &str) -> Option<Self> {
        let temp = std::env::temp_dir();
        match free_gb(&temp) {
            Some(free) if free < NEED_FREE_GB => {
                println!(
                    "probe tools: skipped {label}: {free:.1} GB free on {}, need {NEED_FREE_GB} GB",
                    temp.display()
                );
                return None;
            }
            Some(free) => println!(
                "probe tools: {label}: {free:.1} GB free on {}",
                temp.display()
            ),
            None => println!("probe tools: {label}: free space unknown, going on"),
        }
        let path = temp.join(format!("svapna-probe-2c-{label}-{}", fixture::unique()));
        fs::create_dir_all(&path).expect("probe folder");
        let path = fsinfo::final_path(&path).unwrap_or(path);
        Some(Self(path))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        for _ in 0..30 {
            if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                println!("probe tools: removed {}", self.0.display());
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        println!(
            "probe tools: COULD NOT REMOVE {}: delete it by hand",
            self.0.display()
        );
    }
}

fn git(dir: &Path, args: &[&str]) {
    fixture::git(dir, args);
}

/// Pool lines that hold none of the planted words.
fn line_pool(rng: &mut Rng) -> Vec<String> {
    (0..4096)
        .map(|i| {
            let indent = "    ".repeat(rng.below(3));
            let n = 3 + rng.below(8);
            let words: Vec<&str> = (0..n).map(|_| WORDS[rng.below(WORDS.len())]).collect();
            let end = [";", " {", "", ","][i % 4];
            format!("{indent}{}{end}", words.join(" "))
        })
        .collect()
}

fn text(rng: &mut Rng, pool: &[String], bytes: usize, eol: &str, planted: Option<&str>) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut len = 0;
    while len < bytes {
        let l = &pool[rng.below(pool.len())];
        len += l.len() + eol.len();
        lines.push(l);
    }
    if let Some(p) = planted {
        lines.insert(lines.len() / 2, p);
    }
    let mut out = lines.join(eol);
    out.push_str(eol);
    out
}

#[derive(Default)]
struct Seeded {
    folders: usize,
    files: usize,
    bytes: u64,
    text_files: usize,
    crlf: usize,
    binaries: usize,
    utf16: usize,
    invalid: usize,
    large: usize,
    ignored: usize,
    needles: usize,
    anchors: usize,
}

/// Seeds `files` files in `files / 10` folders (two levels), git-initialised and committed: half CRLF, 5 UTF-16, 5 invalid UTF-8, 50 binaries, 3 files of 10.5 MiB, `.gitignore` in 1 folder in 10.
fn seed_tree(root: &Path, files: usize, text_bytes: u64, seed: u64) -> Seeded {
    let mut rng = Rng(seed);
    let pool = line_pool(&mut rng);
    let tops = (files / 10 / 50).max(1);
    let mut folders = Vec::new();
    for t in 0..tops {
        folders.push(format!("m{t:02}"));
        for s in 0..49 {
            folders.push(format!("m{t:02}/s{s:02}"));
        }
    }
    let mut s = Seeded {
        folders: folders.len(),
        ..Seeded::default()
    };
    for (k, f) in folders.iter().enumerate() {
        fs::create_dir_all(root.join(f)).expect("folder");
        if k % 10 == 0 {
            fs::write(root.join(f).join(".gitignore"), "*.log\nbuild/\n").expect("gitignore");
            let log = text(&mut rng, &pool, 2048, "\n", None);
            fs::write(root.join(f).join("debug.log"), &log).expect("log");
            s.ignored += 1;
            s.bytes += u64::try_from(log.len()).unwrap_or(0) + 13;
        }
    }
    let specials = 63;
    let n_text = files.saturating_sub(specials).max(1);
    let avg = usize::try_from(text_bytes).unwrap_or(0) / n_text;
    let step = (n_text / 50).max(1);
    let exts = ["rs", "txt", "md", "ts", "py"];
    let mut crlf_seen = 0;
    for i in 0..files {
        let folder = &folders[(i * 37) % folders.len()];
        let ext = exts[i % exts.len()];
        let rel = format!("{folder}/f{i:05}.{ext}");
        let bytes: Vec<u8> = if i < 50 {
            s.binaries += 1;
            (0..16 * 1024)
                .map(|j: usize| u8::try_from((j * 31) % 256).unwrap_or(0))
                .collect()
        } else if i < 55 {
            s.utf16 += 1;
            let t = text(&mut rng, &pool, 4096, "\r\n", None);
            let mut b = vec![0xFF, 0xFE];
            for u in t.encode_utf16() {
                b.extend_from_slice(&u.to_le_bytes());
            }
            b
        } else if i < 60 {
            s.invalid += 1;
            let t = text(&mut rng, &pool, avg, "\n", Some("broken \u{1}MARK"));
            t.into_bytes()
                .into_iter()
                .map(|b| if b == 1 { 0xFF } else { b })
                .collect()
        } else if i < specials {
            s.large += 1;
            let size = usize::try_from(MAX_FILE_BYTES + MIB / 2).unwrap_or(0);
            text(&mut rng, &pool, size, "\n", None).into_bytes()
        } else {
            let k = i - specials;
            let crlf = i % 2 == 0;
            let eol = if crlf { "\r\n" } else { "\n" };
            let planted = if k % step == 7 && s.needles < 50 {
                s.needles += 1;
                Some("    Needle_Fifty found here;")
            } else if crlf && crlf_seen % step == step / 2 && s.anchors < 50 {
                s.anchors += 1;
                Some("ANCHOR 4711")
            } else {
                None
            };
            if crlf {
                crlf_seen += 1;
                s.crlf += 1;
            }
            s.text_files += 1;
            let size = avg / 2 + rng.below(avg.max(1));
            text(&mut rng, &pool, size, eol, planted).into_bytes()
        };
        s.bytes += u64::try_from(bytes.len()).unwrap_or(0);
        fs::write(root.join(&rel), bytes).expect("file");
        s.files += 1;
    }
    let t = Instant::now();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "seed"]);
    println!(
        "probe tools: git init/add/commit of {} files took {:.1} s",
        s.files,
        t.elapsed().as_secs_f64()
    );
    s
}

/// A file of `bytes` text lines (LF) with `first` as line 1; returns its line count.
fn big_text(path: &Path, bytes: u64, first: &str, seed: u64) -> u64 {
    let mut rng = Rng(seed);
    let pool = line_pool(&mut rng);
    let mut w = BufWriter::with_capacity(1 << 20, fs::File::create(path).expect("big file"));
    let mut written: u64 = 0;
    let mut lines: u64 = 1;
    writeln!(w, "{first}").expect("write");
    written += u64::try_from(first.len()).unwrap_or(0) + 1;
    while written < bytes {
        let l = &pool[rng.below(pool.len())];
        writeln!(w, "{l}").expect("write");
        written += u64::try_from(l.len()).unwrap_or(0) + 1;
        lines += 1;
    }
    w.flush().expect("flush");
    lines
}

struct Row {
    tree: String,
    what: String,
    first: f64,
    median: f64,
    cpu: Option<f64>,
    note: String,
}

/// Runs `f` `runs` times; prints and keeps the first run, the median and the mean process CPU per call; returns the median.
fn measure(
    rows: &mut Vec<Row>,
    tree: &str,
    what: &str,
    runs: usize,
    mut f: impl FnMut() -> String,
) -> f64 {
    let cpu0 = own_cpu_ms();
    let mut times = Vec::new();
    let mut note = String::new();
    for i in 0..runs {
        let t = Instant::now();
        let n = f();
        times.push(ms(t.elapsed()));
        if i == 0 {
            note = n;
        }
    }
    let cpu = (own_cpu_ms() - cpu0) / runs as f64;
    let row = Row {
        tree: tree.to_owned(),
        what: what.to_owned(),
        first: times[0],
        median: median(&times),
        cpu: Some(cpu),
        note,
    };
    println!(
        "probe tools [{tree}]: {what}: first {:.1} ms, median {:.1} ms of {runs}, CPU/call {cpu:.1} ms ({})",
        row.first, row.median, row.note
    );
    let m = row.median;
    rows.push(row);
    m
}

fn single(rows: &mut Vec<Row>, tree: &str, what: &str, value_ms: f64, note: String) {
    println!("probe tools [{tree}]: {what}: {value_ms:.1} ms ({note})");
    rows.push(Row {
        tree: tree.to_owned(),
        what: what.to_owned(),
        first: value_ms,
        median: value_ms,
        cpu: None,
        note,
    });
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn tool(ctx: &ToolContext, name: &str, args: &Value) -> ToolRun {
    let args = obj(args);
    if let Err(e) = tools::validate(name, &args) {
        println!("probe tools: {name} {args:?} failed layer 1: {e}");
    }
    tools::run(ctx, name, &args)
}

/// The last two lines of a result, for the row's note.
fn tail(run: &ToolRun) -> String {
    let lines: Vec<&str> = run
        .model_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(2)..].join(" / ")
}

fn context(folder: &Path, home: &Path) -> ToolContext {
    ToolContext {
        sandbox: Sandbox::new(folder, home),
        global_excludes: None,
    }
}

fn walk_settings() -> WalkSettings {
    WalkSettings {
        include_ignored: false,
        global_excludes: None,
    }
}

/// The files `search` would open: the same walk, kept files only.
fn walked_files(ctx: &ToolContext, root: &Path) -> (Vec<PathBuf>, usize) {
    let mut files = Vec::new();
    let mut entries = 0;
    walk(&ctx.sandbox, root, &walk_settings(), &never, |e| {
        entries += 1;
        if e.kind == EntryKind::File && !e.secret {
            files.push(e.path);
        }
        ControlFlow::Continue(())
    });
    (files, entries)
}

fn lone_cr(b: &[u8]) -> bool {
    b.iter()
        .enumerate()
        .any(|(i, &c)| c == b'\r' && b.get(i + 1) != Some(&b'\n'))
}

#[derive(Default)]
struct Floor {
    read: u64,
    bytes: u64,
    eligible: u64,
    hits: u64,
}

/// The I/O floor: `search`'s walk, open and checks, then every byte read in 64 KB pieces with no regex; with `prefilter`, each file is read whole and the flagged regex runs once over it when it is valid UTF-8 with no lone CR (the plan's prefilter, no per-line pass).
fn floor_pass(ctx: &ToolContext, root: &Path, prefilter: Option<&Regex>) -> Floor {
    let sandbox = &ctx.sandbox;
    let mut out = Floor::default();
    let mut chunk = vec![0u8; 64 * 1024];
    let mut whole: Vec<u8> = Vec::new();
    walk(sandbox, root, &walk_settings(), &never, |entry| {
        if entry.kind != EntryKind::File || entry.secret {
            return ControlFlow::Continue(());
        }
        let Ok(opened) = fsinfo::open(&entry.path, true) else {
            return ControlFlow::Continue(());
        };
        if sandbox.check_opened(&opened).is_err() {
            return ControlFlow::Continue(());
        }
        let info = opened.info;
        if info.is_directory() || info.is_online_only() || info.is_hard_linked() {
            return ControlFlow::Continue(());
        }
        let mut file = opened.file;
        if file.metadata().map_or(true, |m| m.len() > MAX_FILE_BYTES) {
            return ControlFlow::Continue(());
        }
        let Some(re) = prefilter else {
            let mut first = true;
            while let Ok(n) = file.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if first {
                    first = false;
                    let head = &chunk[..n.min(SNIFF)];
                    let utf16 = head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]);
                    if !utf16 && head.contains(&0) {
                        return ControlFlow::Continue(());
                    }
                }
                out.bytes += u64::try_from(n).unwrap_or(0);
            }
            out.read += 1;
            return ControlFlow::Continue(());
        };
        whole.clear();
        if (&mut file)
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut whole)
            .is_err()
        {
            return ControlFlow::Continue(());
        }
        let head = &whole[..whole.len().min(SNIFF)];
        let utf16 = head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]);
        let body = whole.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&whole);
        if !utf16 && body[..body.len().min(SNIFF)].contains(&0) {
            return ControlFlow::Continue(());
        }
        out.read += 1;
        out.bytes += u64::try_from(whole.len()).unwrap_or(0);
        if utf16 || lone_cr(body) {
            return ControlFlow::Continue(());
        }
        if let Ok(s) = std::str::from_utf8(body) {
            out.eligible += 1;
            if re.is_match(s) {
                out.hits += 1;
            }
        }
        ControlFlow::Continue(())
    });
    out
}

fn prefilter_regex(pattern: &str) -> Regex {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .multi_line(true)
        .crlf(true)
        .build()
        .expect("prefilter regex")
}

/// Search, floor, list, 1.2 and 3.3 rows for one tree; returns (no-match median, floor median, floor + prefilter median).
fn tool_side(rows: &mut Vec<Row>, label: &str, root: &Path, home: &Path) -> (f64, f64, f64) {
    let runs = runs();
    let ctx = context(root, home);
    let c = &ctx;
    let search = |args: Value| move || tail(&tool(c, "search", &args));
    let no_match = measure(
        rows,
        label,
        &format!("search no-match literal \"{NO_MATCH}\""),
        runs,
        search(json!({ "pattern": NO_MATCH })),
    );
    measure(
        rows,
        label,
        "search ~50 matches \"needle_fifty\" (maxMatches 1000)",
        runs,
        search(json!({ "pattern": "needle_fifty", "maxMatches": 1000 })),
    );
    measure(
        rows,
        label,
        "search anchored ^anchor \\d+$ (CRLF files)",
        runs,
        search(json!({ "pattern": "^anchor \\d+$" })),
    );
    measure(
        rows,
        label,
        "search \"return\" maxMatches 200",
        runs,
        search(json!({ "pattern": "return", "maxMatches": 200 })),
    );
    measure(
        rows,
        label,
        "search glob matching nothing (walk cost)",
        runs,
        search(json!({ "pattern": NO_MATCH, "glob": "*.nomatch" })),
    );
    measure(
        rows,
        label,
        "search \\A pattern (prefilter fallback)",
        runs,
        search(json!({ "pattern": format!("\\A{NO_MATCH}") })),
    );
    let floor = measure(
        rows,
        label,
        "I/O floor: walk + fsinfo::open + checks + 64 KB reads, no regex",
        runs,
        || {
            let f = floor_pass(&ctx, root, None);
            format!("{} files, {:.1} MB", f.read, mb(f.bytes))
        },
    );
    let re = prefilter_regex(NO_MATCH);
    let pre = measure(
        rows,
        label,
        "proxy after-prefilter: floor with whole reads + one flagged regex per file",
        runs,
        || {
            let f = floor_pass(&ctx, root, Some(&re));
            format!(
                "{} files, {:.1} MB, {} eligible, {} hits",
                f.read,
                mb(f.bytes),
                f.eligible,
                f.hits
            )
        },
    );
    let share = if no_match > 0.0 {
        (no_match - floor) / no_match
    } else {
        0.0
    };
    single(
        rows,
        label,
        "line CPU share (no-match - floor) / no-match",
        no_match - floor,
        format!(
            "share {:.0}%, est. saving no-match - proxy = {:.0} ms",
            share * 100.0,
            no_match - pre
        ),
    );
    measure(rows, label, "list default (500)", runs, || {
        tail(&tool(&ctx, "list", &json!({})))
    });
    measure(rows, label, "list maxEntries 2000", runs, || {
        tail(&tool(&ctx, "list", &json!({ "maxEntries": 2000 })))
    });
    let (files, entries) = walked_files(&ctx, root);
    let walk_only = measure(
        rows,
        label,
        "tools walk alone (no visit work)",
        runs,
        || {
            let mut n = 0;
            walk(&ctx.sandbox, root, &walk_settings(), &never, |_| {
                n += 1;
                ControlFlow::Continue(())
            });
            format!("{n} entries")
        },
    );
    let per_file = |d: f64| d * 1000.0 / files.len().max(1) as f64;
    let e = measure(
        rows,
        label,
        "1.2 fsinfo::entry_info per walked file",
        runs,
        || {
            let ok = files
                .iter()
                .filter(|p| fsinfo::entry_info(p).is_ok())
                .count();
            format!("{ok} files")
        },
    );
    println!(
        "probe tools [{label}]: 1.2 entry_info: {:.1} us/file",
        per_file(e)
    );
    let o = measure(
        rows,
        label,
        "1.2 fsinfo::open(read) per walked file",
        runs,
        || {
            let ok = files
                .iter()
                .filter(|p| fsinfo::open(p, true).is_ok())
                .count();
            format!("{ok} files")
        },
    );
    println!(
        "probe tools [{label}]: 1.2 fsinfo::open: {:.1} us/file",
        per_file(o)
    );
    let om = measure(
        rows,
        label,
        "1.2 fsinfo::open + metadata() per walked file (search's 5 calls)",
        runs,
        || {
            let ok = files
                .iter()
                .filter(|p| fsinfo::open(p, true).is_ok_and(|o| o.file.metadata().is_ok()))
                .count();
            format!("{ok} files")
        },
    );
    println!(
        "probe tools [{label}]: 1.2 fsinfo::open + metadata: {:.1} us/file",
        per_file(om)
    );
    let so = measure(
        rows,
        label,
        "1.2 std File::open per walked file (1 call)",
        runs,
        || {
            let ok = files.iter().filter(|p| fs::File::open(p).is_ok()).count();
            format!("{ok} files")
        },
    );
    println!(
        "probe tools [{label}]: 1.2 std File::open: {:.1} us/file",
        per_file(so)
    );
    let mut all: Vec<PathBuf> = Vec::new();
    walk(&ctx.sandbox, root, &walk_settings(), &never, |e| {
        all.push(e.path);
        ControlFlow::Continue(())
    });
    let checks = measure(
        rows,
        label,
        "3.3 sandbox.readable + relative per walk entry",
        runs,
        || {
            let mut n = 0usize;
            for p in &all {
                n += usize::from(ctx.sandbox.readable(p).is_ok());
                n += ctx.sandbox.relative(p).len() & 1;
            }
            format!("{} entries ({n})", all.len())
        },
    );
    let mut by_parent: BTreeMap<PathBuf, Vec<OsString>> = BTreeMap::new();
    for p in &all {
        if let (Some(parent), Some(name)) = (p.parent(), p.file_name()) {
            by_parent
                .entry(parent.to_path_buf())
                .or_default()
                .push(name.to_owned());
        }
    }
    let mut sort_times = Vec::new();
    for _ in 0..runs {
        let mut copies: Vec<Vec<OsString>> = by_parent.values().cloned().collect();
        let t = Instant::now();
        for names in &mut copies {
            names.sort_by(|a, b| compare_names(a, b));
        }
        sort_times.push(ms(t.elapsed()));
    }
    let sort = median(&sort_times);
    single(
        rows,
        label,
        "3.3 compare_names sorts of every folder's names",
        sort,
        format!("{} folders, median of {runs}", by_parent.len()),
    );
    let alloc = checks + sort;
    single(
        rows,
        label,
        "3.3 estimate (upper bound: readable + relative + sorts)",
        alloc,
        format!(
            "{:.1}% of walk alone, {:.1}% of no-match search; {entries} entries",
            100.0 * alloc / walk_only.max(0.001),
            100.0 * alloc / no_match.max(0.001)
        ),
    );
    (no_match, floor, pre)
}

fn table(rows: &[Row]) {
    println!("\n| tree | measure | first ms | median ms | CPU/call ms | note |");
    println!("|---|---|---:|---:|---:|---|");
    for r in rows {
        let cpu = r.cpu.map_or_else(|| "-".to_owned(), |c| format!("{c:.0}"));
        println!(
            "| {} | {} | {:.1} | {:.1} | {cpu} | {} |",
            r.tree,
            r.what.replace('|', "\\|"),
            r.first,
            r.median,
            r.note.replace('|', "\\|")
        );
    }
}

struct Clones {
    store: Store,
    env: WorkspaceEnv,
}

impl Clones {
    fn new(base: &Path) -> Self {
        let home = base.join("home");
        let svwt = base.join("svwt");
        fs::create_dir_all(&home).expect("home");
        Self {
            store: Store::open(&home),
            env: WorkspaceEnv {
                git: Some(locate_git(&GitLocatorInputs::from_system()).expect("git is installed")),
                home,
                clones_root: svwt,
                global_excludes: None,
            },
        }
    }

    fn chat(&self, folder: &Path) -> ChatId {
        let project = ProjectId::parse(PROJECT).expect("project id");
        self.store
            .create_chat(&project, &folder.display().to_string())
            .expect("create chat")
            .chat_id
    }

    fn prepare(&self, chat: &ChatId, folder: &Path) -> Option<WorkspaceRecord> {
        match workspace::prepare(
            &self.env,
            &self.store,
            chat,
            folder,
            0,
            &CancelToken::new(),
            &mut |_| {},
        ) {
            Prepared::Done(r) => Some(*r),
            Prepared::Cancelled => None,
        }
    }

    /// One prepare on a new chat, its clone removed after; the record's summary.
    fn prepare_once(&self, folder: &Path) -> String {
        let chat = self.chat(folder);
        let Some(rec) = self.prepare(&chat, folder) else {
            return "cancelled".to_owned();
        };
        let summary = summary(&rec);
        if let Some(p) = rec.path {
            let _ = fs::remove_dir_all(p);
        }
        summary
    }
}

fn summary(rec: &WorkspaceRecord) -> String {
    let report = rec.report.as_ref().map_or_else(String::new, |r| {
        format!(
            ", copied {} ({:.1} MB), deleted {}, skipped {}",
            r.copied,
            mb(r.bytes),
            r.deleted,
            r.skipped.len()
        )
    });
    format!(
        "{:?}{report}{}",
        rec.state,
        rec.message
            .as_deref()
            .map_or_else(String::new, |m| format!(": {m}"))
    )
}

fn git_status(dir: &Path) {
    git(
        dir,
        &[
            "status",
            "--porcelain=v2",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--no-renames",
        ],
    );
}

#[derive(Default)]
struct WalkProxy {
    folders: usize,
    entries: usize,
    probes: Duration,
}

/// The clone walk's file-system calls (P2.2): a `.gitignore` probe per folder (timed apart), the listing, each entry's type and metadata, and a `.git` probe per subfolder; no ignore matching.
fn clone_walk_proxy(abs: &Path, top: bool, out: &mut WalkProxy) {
    out.folders += 1;
    let t = Instant::now();
    let _ = fsinfo::entry_info(&abs.join(".gitignore"));
    out.probes += t.elapsed();
    let Ok(entries) = fs::read_dir(abs) else {
        return;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if top && name.eq_ignore_ascii_case(".git") {
            continue;
        }
        out.entries += 1;
        let _ = entry.file_type();
        let is_dir = entry.metadata().is_ok_and(|m| m.is_dir());
        if is_dir {
            let child = entry.path();
            if fs::symlink_metadata(child.join(".git")).is_ok() {
                continue;
            }
            subdirs.push(child);
        }
    }
    for d in subdirs {
        clone_walk_proxy(&d, false, out);
    }
}

fn head_of(dir: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("git rev-parse");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Appends a line to `n` text files in each of `folders` folders; returns how many changed.
fn modify(root: &Path, folders: usize, per: usize) -> usize {
    let mut changed = 0;
    let mut dirs: Vec<PathBuf> = Vec::new();
    collect_dirs(root, &mut dirs);
    dirs.sort();
    for d in dirs.iter().filter(|d| !d.ends_with(".git")).take(folders) {
        let Ok(rd) = fs::read_dir(d) else { continue };
        let mut names: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('f') && n >= "f00063")
            })
            .collect();
        names.sort();
        for p in names.into_iter().take(per) {
            if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&p) {
                let _ = f.write_all(b"changed by the probe\n");
                changed += 1;
            }
        }
    }
    changed
}

fn collect_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != ".git" {
            let p = e.path();
            collect_dirs(&p, out);
            out.push(p);
        }
    }
}

/// The tools side on a 2,000-file and a 20,000-file tree, `read_file` on 200 MB, and the clone walk and prepare on them.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1"]
fn probe_tools() {
    let Some(guard) = Guard::new("tools") else {
        return;
    };
    let base = guard.0.clone();
    let home = base.join("home-tools");
    fs::create_dir_all(&home).expect("home");
    let mut rows: Vec<Row> = Vec::new();
    let mut shares = Vec::new();
    for (label, files, text_mb, seed) in [
        ("typical 2k", 2_000usize, 20u64, 11u64),
        ("large 20k", 20_000, 200, 23),
    ] {
        let root = base.join(label.replace(' ', "-"));
        fs::create_dir_all(&root).expect("tree root");
        let t = Instant::now();
        let s = seed_tree(&root, files, text_mb * MIB, seed);
        println!(
            "probe tools [{label}]: seeded in {:.1} s: {} folders, {} files ({} text of which {} CRLF, {} binaries, {} UTF-16, {} invalid UTF-8, {} over 10 MiB), {} ignored debug.log, {:.1} MB in all; {} needle files, {} anchor files",
            t.elapsed().as_secs_f64(),
            s.folders,
            s.files,
            s.text_files,
            s.crlf,
            s.binaries,
            s.utf16,
            s.invalid,
            s.large,
            s.ignored,
            mb(s.bytes),
            s.needles,
            s.anchors
        );
        let (no_match, floor, pre) = tool_side(&mut rows, label, &root, &home);
        shares.push((label, no_match, floor, pre));
    }
    if let Ok(real) = std::env::var("SVAPNA_PROBE_TREE") {
        let real = PathBuf::from(real);
        let real = fsinfo::final_path(&real).unwrap_or(real);
        println!("probe tools [real]: {} (read only)", real.display());
        let (no_match, floor, pre) = tool_side(&mut rows, "real", &real, &home);
        shares.push(("real", no_match, floor, pre));
    }
    let big_dir = base.join("bigread");
    fs::create_dir_all(&big_dir).expect("bigread");
    let t = Instant::now();
    let total = big_text(&big_dir.join("big200.txt"), 200 * MIB, "line one", 31);
    big_text(
        &big_dir.join("worst9.txt"),
        9 * MIB,
        "Needle_First on line one",
        37,
    );
    println!(
        "probe tools [bigread]: wrote a 200 MiB file of {total} lines and a 9 MiB file in {:.1} s",
        t.elapsed().as_secs_f64()
    );
    let ctx = context(&big_dir, &home);
    let runs = runs();
    measure(
        &mut rows,
        "bigread",
        "read_file 200 MiB offset 1 limit 50",
        runs,
        || {
            let r = tool(
                &ctx,
                "read_file",
                &json!({ "path": "big200.txt", "offset": 1, "limit": 50 }),
            );
            tail(&r)
        },
    );
    let last = u32::try_from(total.saturating_sub(49)).unwrap_or(u32::MAX);
    measure(
        &mut rows,
        "bigread",
        "read_file 200 MiB last page (limit 50)",
        runs,
        || {
            let r = tool(
                &ctx,
                "read_file",
                &json!({ "path": "big200.txt", "offset": last, "limit": 50 }),
            );
            tail(&r)
        },
    );
    measure(
        &mut rows,
        "bigread",
        "search maxMatches 1, match on line 1 of a 9 MiB file (today)",
        runs,
        || {
            let r = tool(
                &ctx,
                "search",
                &json!({ "pattern": "needle_first", "path": "worst9.txt", "maxMatches": 1 }),
            );
            tail(&r)
        },
    );
    let re = prefilter_regex("needle_first");
    measure(
        &mut rows,
        "bigread",
        "proxy after-prefilter worst case: whole 9 MiB read + UTF-8 + lone-CR check + one regex",
        runs,
        || {
            let mut buf = Vec::new();
            let opened = fsinfo::open(&big_dir.join("worst9.txt"), true).expect("open");
            let mut file = opened.file;
            let _ = (&mut file).take(MAX_FILE_BYTES + 1).read_to_end(&mut buf);
            let hit = !lone_cr(&buf) && std::str::from_utf8(&buf).is_ok_and(|s| re.is_match(s));
            format!(
                "hit {hit}, {:.1} MB",
                mb(u64::try_from(buf.len()).unwrap_or(0))
            )
        },
    );
    let clones = Clones::new(&base);
    let large = base.join("large-20k");
    let chat = clones.chat(&large);
    let t = Instant::now();
    let rec = clones.prepare(&chat, &large);
    let prepare_ms = ms(t.elapsed());
    let note = rec.as_ref().map_or_else(|| "cancelled".to_owned(), summary);
    single(
        &mut rows,
        "large 20k",
        "prepare (clone + copy-in), one run",
        prepare_ms,
        note,
    );
    if let Some(clone) = rec.and_then(|r| r.path).map(PathBuf::from) {
        let mut proxy_runs = Vec::new();
        let mut probe_runs = Vec::new();
        let mut proxy = WalkProxy::default();
        for _ in 0..runs {
            proxy = WalkProxy::default();
            let t = Instant::now();
            clone_walk_proxy(&clone, true, &mut proxy);
            proxy_runs.push(ms(t.elapsed()));
            probe_runs.push(ms(proxy.probes));
        }
        single(
            &mut rows,
            "large 20k",
            "clone walk proxy (std calls of workspace/walk.rs, no matching)",
            median(&proxy_runs),
            format!(
                "first {:.1} ms; {} folders, {} entries",
                proxy_runs[0], proxy.folders, proxy.entries
            ),
        );
        single(
            &mut rows,
            "large 20k",
            "3.4a .gitignore entry_info probes inside that walk",
            median(&probe_runs),
            format!(
                "first {:.1} ms; {:.1} us/folder; 9 in 10 fail",
                probe_runs[0],
                median(&probe_runs) * 1000.0 / proxy.folders.max(1) as f64
            ),
        );
        let start = head_of(&clone);
        measure(
            &mut rows,
            "large 20k",
            "commit_task on the unchanged clone (stage walk + git calls)",
            runs,
            || match workspace::commit_task(
                &clones.env,
                &clones.store,
                &chat,
                Some(&start),
                TASK,
                "probe",
                None,
            ) {
                Ok(r) => format!("commit {:?}", r.commit.is_some()),
                Err(e) => format!("error {e}"),
            },
        );
        let _ = fs::remove_dir_all(&clone);
    }
    let typical = base.join("typical-2k");
    measure(
        &mut rows,
        "typical 2k",
        "prepare, clean checkout",
        runs,
        || clones.prepare_once(&typical),
    );
    let changed = modify(&typical, 10, 2);
    measure(
        &mut rows,
        "typical 2k",
        &format!("git status alone, {changed} modified in 10 folders"),
        runs,
        || {
            git_status(&typical);
            String::new()
        },
    );
    measure(
        &mut rows,
        "typical 2k",
        &format!("prepare, {changed} modified in 10 folders"),
        runs,
        || clones.prepare_once(&typical),
    );
    git(&typical, &["checkout", "--", "."]);
    for (label, no_match, floor, pre) in &shares {
        println!(
            "probe tools [{label}]: Q1 gate: line CPU share {:.0}% ({:.0} of {:.0} ms); est. saving {:.0} ms (no-match {no_match:.0} - proxy {pre:.0}); floor {floor:.0} ms",
            100.0 * (no_match - floor) / no_match.max(0.001),
            no_match - floor,
            no_match,
            no_match - pre
        );
    }
    table(&rows);
    drop(guard);
}

fn rule_line(n: u32, body: &str) -> String {
    format!(
        "[[rule]]\nid = \"0193a1b2-c3d4-7e5f-8a9b-{n:012x}\"\n{body}\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n"
    )
}

/// 1.3a: `RulesBook::current` 1,000 times with a 50-rule file, `ok` and changed outside, against `RuleSet::new` alone.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1"]
fn probe_rules_current() {
    let Some(guard) = Guard::new("rules") else {
        return;
    };
    let home = guard.0.join("home");
    fs::create_dir_all(home.join("rules")).expect("rules folder");
    let p = ProjectId::parse(PROJECT).expect("project");
    let mut text = String::from("v = 1\n\n");
    for n in 0..50u32 {
        let body = match n % 5 {
            0 | 1 => format!(
                "class = \"shell\"\nverdict = \"allow\"\nwords = [\"tool{n}\", \"run\"]\nexact = false"
            ),
            2 => format!(
                "class = \"shell\"\nverdict = \"ask\"\nwords = [\"risky{n}\"]\nexact = true"
            ),
            3 => format!("class = \"read\"\nverdict = \"deny\"\nglob = \"secret{n}/**\""),
            _ => format!(
                "class = \"shell\"\nverdict = \"deny\"\nwords = [\"bad{n}\", \"push\"]\nexact = false"
            ),
        };
        text.push_str(&rule_line(n, &body));
    }
    let book = RulesBook::new(home.clone());
    book.acknowledge(&p, None).expect("start ok");
    fs::write(layout::rules_path(&home, &p), &text).expect("rules file");
    let s = book.status_now(&p);
    book.acknowledge(&p, s.hash.as_deref()).expect("ack");
    let mut rows = Vec::new();
    for state in ["ok", "changedOutside"] {
        if state == "changedOutside" {
            fs::write(layout::rules_path(&home, &p), format!("{text}# edited\n")).expect("edit");
        }
        let view = book.current(&p);
        let note = format!(
            "state {:?}, {} rules applying, {} invalid",
            view.state,
            view.rules.rules().len(),
            view.rules.invalid().len()
        );
        let m = measure(
            &mut rows,
            "rules",
            &format!("RulesBook::current x1000 ({state})"),
            runs(),
            || {
                let mut n = 0;
                for _ in 0..1000 {
                    n += book.current(&p).rules.rules().len();
                }
                format!("{note}; sum {n}")
            },
        );
        println!("probe tools [rules]: {state}: {m:.1} us per current()");
        let rules = view.rules.rules().to_vec();
        let r = measure(
            &mut rows,
            "rules",
            &format!("RuleSet::new x1000 alone ({state})"),
            runs(),
            || {
                let mut n = 0;
                for _ in 0..1000 {
                    n += RuleSet::new(rules.clone()).rules().len();
                }
                format!("sum {n}")
            },
        );
        println!("probe tools [rules]: {state}: {r:.1} us per RuleSet::new");
    }
    table(&rows);
    drop(guard);
}

/// 3.4b and C1: prepare with 1,000 modified files in one 2,000-entry folder, and with 5,000 small untracked files.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1"]
fn probe_clone_cases() {
    let Some(guard) = Guard::new("clone") else {
        return;
    };
    let base = guard.0.clone();
    let clones = Clones::new(&base);
    let runs = runs();
    let mut rows = Vec::new();
    let wide = base.join("wide");
    fs::create_dir_all(wide.join("big")).expect("wide");
    fs::write(wide.join("README.md"), "# wide\n").expect("readme");
    for i in 0..2_000 {
        fs::write(
            wide.join("big").join(format!("w{i:04}.txt")),
            format!("file {i}\nsecond line of file {i}\n"),
        )
        .expect("file");
    }
    git(&wide, &["init", "-q"]);
    git(&wide, &["add", "-A"]);
    git(&wide, &["commit", "-q", "-m", "seed"]);
    measure(
        &mut rows,
        "wide 2,000",
        "prepare, clean checkout",
        runs,
        || clones.prepare_once(&wide),
    );
    for i in (0..2_000).step_by(2) {
        let p = wide.join("big").join(format!("w{i:04}.txt"));
        let mut f = fs::OpenOptions::new().append(true).open(p).expect("open");
        f.write_all(b"changed\n").expect("append");
    }
    measure(
        &mut rows,
        "wide 2,000",
        "git status alone, 1,000 modified in one folder",
        runs,
        || {
            git_status(&wide);
            String::new()
        },
    );
    measure(
        &mut rows,
        "wide 2,000",
        "prepare, 1,000 modified in one 2,000-entry folder",
        runs,
        || clones.prepare_once(&wide),
    );
    let untracked = base.join("untracked");
    fs::create_dir_all(&untracked).expect("untracked");
    for i in 0..10 {
        fs::write(
            untracked.join(format!("t{i}.txt")),
            format!("tracked {i}\n"),
        )
        .expect("file");
    }
    git(&untracked, &["init", "-q"]);
    git(&untracked, &["add", "-A"]);
    git(&untracked, &["commit", "-q", "-m", "seed"]);
    measure(
        &mut rows,
        "untracked 5,000",
        "prepare, clean checkout",
        runs,
        || clones.prepare_once(&untracked),
    );
    for i in 0..5_000 {
        let dir = untracked.join(format!("u{:02}", i / 100));
        if i % 100 == 0 {
            fs::create_dir_all(&dir).expect("dir");
        }
        fs::write(dir.join(format!("n{i:04}.txt")), format!("new file {i}\n")).expect("file");
    }
    measure(
        &mut rows,
        "untracked 5,000",
        "git status alone, 5,000 untracked",
        runs,
        || {
            git_status(&untracked);
            String::new()
        },
    );
    measure(
        &mut rows,
        "untracked 5,000",
        "prepare, 5,000 small untracked files in 50 folders",
        runs,
        || clones.prepare_once(&untracked),
    );
    table(&rows);
    drop(guard);
}

/// C1 / 3.4c: peak commit and working set of a prepare that copies one large untracked file, in a child process so the peaks are its own.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1"]
fn probe_peak_commit() {
    let exe = std::env::current_exe().expect("own exe");
    let status = Command::new(exe)
        .args([
            "--ignored",
            "--exact",
            "probe_peak_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("SVAPNA_PROBE_CHILD", "1")
        .status();
    println!("probe tools [peak]: child ended: {status:?}");
}

/// The child of [`probe_peak_commit`]; does nothing unless started by it.
#[test]
#[ignore = "perf probe: started by probe_peak_commit"]
fn probe_peak_child() {
    if std::env::var_os("SVAPNA_PROBE_CHILD").is_none() {
        return;
    }
    let Some(guard) = Guard::new("peak") else {
        return;
    };
    let big_mb = u64::try_from(env_num("SVAPNA_PROBE_BIG_MB", 1024)).unwrap_or(1024);
    let base = guard.0.clone();
    let clones = Clones::new(&base);
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo");
    fs::write(repo.join("README.md"), "# peak\n").expect("readme");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "seed"]);
    {
        let mut w = BufWriter::with_capacity(
            1 << 20,
            fs::File::create(repo.join("huge.dat")).expect("huge"),
        );
        let chunk = "0123456789abcdef".repeat(4096);
        let chunk = format!("{}\n", &chunk[..chunk.len() - 1]);
        for _ in 0..(big_mb * MIB / u64::try_from(chunk.len()).unwrap_or(1)) {
            w.write_all(chunk.as_bytes()).expect("write");
        }
        w.flush().expect("flush");
    }
    let size = fs::metadata(repo.join("huge.dat")).map_or(0, |m| m.len());
    let pid = std::process::id();
    let before = mem_of(pid);
    let chat = clones.chat(&repo);
    let t = Instant::now();
    let rec = clones.prepare(&chat, &repo);
    let took = t.elapsed();
    let after = mem_of(pid);
    let note = rec.as_ref().map_or_else(|| "cancelled".to_owned(), summary);
    println!(
        "probe tools [peak]: untracked file {:.0} MB: prepare {:.1} s ({note}); peak commit {:.0} MB before, {:.0} MB after (+{:.0}); peak working set {:.0} MB before, {:.0} MB after (+{:.0}); commit now {:.0} MB",
        mb(size),
        took.as_secs_f64(),
        before.peak_commit,
        after.peak_commit,
        after.peak_commit - before.peak_commit,
        before.peak_ws,
        after.peak_ws,
        after.peak_ws - before.peak_ws,
        after.commit
    );
    drop(guard);
}
