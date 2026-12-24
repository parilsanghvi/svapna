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

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io::{BufWriter, Read as _, Write as _};
use std::ops::ControlFlow;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value, json};
use svapna_agent::CancelToken;
use svapna_agent::rules::RulesBook;
use svapna_agent::tools::paths::is_secret_name;
use svapna_agent::tools::walk::{EntryKind, compare_names, walk};
use svapna_agent::tools::{self, Sandbox, ToolContext, ToolRun, WalkSettings};
use svapna_agent::workspace::{self, Prepared, WorkspaceEnv};
use svapna_policy::RuleSet;
use svapna_store::{
    ChatId, GitLocatorInputs, ProjectId, Store, WorkspaceRecord, layout, locate_git,
};
use svapna_winsys::command::{JobCommand, Stdio as JobStdio};
use svapna_winsys::fsinfo;
use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};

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

const OVERRIDES: [&str; 6] = [
    "core.fsmonitor=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "core.symlinks=false",
    "core.logAllRefUpdates=false",
    "core.commitGraph=false",
];

/// Seconds since the Unix epoch of a trace2 `time` value such as `2026-12-10T10:11:12.123456Z`.
fn trace_secs(t: &str) -> Option<f64> {
    let (date, clock) = t.split_once('T')?;
    let mut d = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let mut c = clock
        .trim_end_matches('Z')
        .split(':')
        .map(str::parse::<f64>);
    let (hh, mm, ss) = (c.next()?.ok()?, c.next()?.ok()?, c.next()?.ok()?);
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days as f64 * 86_400.0 + hh * 3_600.0 + mm * 60.0 + ss)
}

fn epoch_secs(t: SystemTime) -> f64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// The subcommand and its first flags, global options and paths left out.
fn call_label(argv: &[String]) -> String {
    let mut i = 1;
    while i < argv.len() {
        let a = argv[i].as_str();
        if a == "-c" || a == "-C" {
            i += 2;
        } else if a.starts_with('-') {
            i += 1;
        } else {
            break;
        }
    }
    let Some(sub) = argv.get(i) else {
        return "(none)".to_owned();
    };
    if matches!(sub.as_str(), "status" | "fetch" | "init" | "commit-tree") {
        return sub.clone();
    }
    let mut label = sub.clone();
    for a in argv.iter().skip(i + 1).take(4) {
        if a == "--" || !a.starts_with('-') {
            break;
        }
        label.push(' ');
        label.push_str(a);
    }
    label
}

/// One git process seen in a trace2 event file.
#[derive(Clone, Default)]
struct TraceCall {
    label: String,
    start: f64,
    end: f64,
    internal_ms: f64,
    children: Vec<(String, f64)>,
    regions: Vec<(String, f64)>,
}

/// The top-level git processes of a trace2 event file, in start order, each with its children and its nesting-1 regions.
fn parse_trace(text: &str) -> Vec<TraceCall> {
    let mut by_sid: BTreeMap<String, TraceCall> = BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let sid = v["sid"].as_str().unwrap_or_default().to_owned();
        let time = v["time"].as_str().and_then(trace_secs).unwrap_or(0.0);
        let entry = by_sid.entry(sid).or_default();
        match v["event"].as_str().unwrap_or_default() {
            "version" => entry.start = time,
            "start" => {
                let argv: Vec<String> = v["argv"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a.as_str().map(str::to_owned))
                    .collect();
                entry.label = call_label(&argv);
            }
            "atexit" => {
                entry.end = time;
                entry.internal_ms = v["t_abs"].as_f64().unwrap_or(0.0) * 1000.0;
            }
            "region_leave" if v["nesting"].as_u64() == Some(1) => entry.regions.push((
                format!(
                    "{}/{}",
                    v["category"].as_str().unwrap_or_default(),
                    v["label"].as_str().unwrap_or_default()
                ),
                v["t_rel"].as_f64().unwrap_or(0.0) * 1000.0,
            )),
            _ => {}
        }
    }
    let mut tops: Vec<(String, TraceCall)> = Vec::new();
    let mut kids: Vec<(String, TraceCall)> = Vec::new();
    for (sid, call) in by_sid {
        if sid.contains('/') {
            kids.push((sid, call));
        } else {
            tops.push((sid, call));
        }
    }
    for (sid, kid) in kids {
        let root = sid.split('/').next().unwrap_or_default();
        if let Some((_, top)) = tops.iter_mut().find(|(s, _)| s == root) {
            top.children.push((kid.label.clone(), kid.internal_ms));
            for (r, t) in kid.regions {
                top.regions.push((format!("{} > {r}", kid.label), t));
            }
        }
    }
    let mut calls: Vec<TraceCall> = tops.into_iter().map(|(_, c)| c).collect();
    calls.sort_by(|a, b| a.start.total_cmp(&b.start));
    calls
}

/// A spy git that runs the real git with `GIT_TRACE2_EVENT` pointed at one file.
struct TraceSpy {
    exe: PathBuf,
    log: PathBuf,
    trace: PathBuf,
}

fn find_spy(dir: &Path, depth: u32, best: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if depth > 0 {
                find_spy(&p, depth - 1, best);
            }
        } else if name.starts_with("git_spy-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

impl TraceSpy {
    fn new(base: &Path, real: &Path) -> Self {
        let own = std::env::current_exe().expect("own exe");
        let mut best = None;
        for root in own.ancestors().skip(1).take(4) {
            find_spy(root, 3, &mut best);
            if best.is_some() {
                break;
            }
        }
        let spy = best.map(|(_, p)| p).expect(
            "git_spy not built: cargo test --release -p svapna-agent --test git_spy --no-run",
        );
        let dir = base.join("spy");
        fs::create_dir_all(&dir).expect("spy dir");
        let exe = dir.join("git.exe");
        fs::copy(spy, &exe).expect("copy spy");
        let log = dir.join("spy.jsonl");
        let trace = dir.join("trace2.jsonl");
        let config = json!({
            "git": real.display().to_string(),
            "log": log.display().to_string(),
            "env": { "GIT_TRACE2_EVENT": trace.display().to_string() },
        });
        fs::write(dir.join("spy.json"), config.to_string()).expect("spy config");
        Self { exe, log, trace }
    }

    fn clear(&self) {
        let _ = fs::remove_file(&self.trace);
        let _ = fs::remove_file(&self.log);
    }

    fn calls(&self) -> Vec<TraceCall> {
        parse_trace(&fs::read_to_string(&self.trace).unwrap_or_default())
    }
}

/// One git call the way `Git::run` makes it (job, piped output read on two threads, waited on its handle); wall ms.
fn job_call(exe: &Path, cwd: &Path, args: &[&str], trace: Option<&Path>) -> f64 {
    let mut cmd = JobCommand::new(exe);
    cmd.arg("--no-pager");
    for pair in OVERRIDES {
        cmd.arg("-c").arg(pair);
    }
    if let Some(trace) = trace {
        cmd.env("GIT_TRACE2_EVENT", trace);
    }
    cmd.args(args)
        .current_dir(cwd)
        .stdout(JobStdio::Piped)
        .stderr(JobStdio::Piped);
    let t = Instant::now();
    let (mut child, job) = spawn_in_job(&cmd).expect("spawn in job");
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|mut r| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
        })
    })
    .collect();
    let waited = wait_for_exit(&child, Instant::now() + Duration::from_secs(30), never);
    drop(job);
    for h in readers {
        let _ = h.join();
    }
    let exited = matches!(waited, Ok(Waited::Exited(_)));
    if !exited {
        println!("attr [overhead]: a call did not exit");
    }
    ms(t.elapsed())
}

/// Per-call cost outside git's own main: median wall, git's `t_abs` and wall minus `t_abs`, over `n` calls of `rev-parse` in `dir`.
fn call_overhead(exe: &Path, dir: &Path, home: &Path, trace: &Path, n: usize) -> (f64, f64, f64) {
    let _ = fs::remove_file(trace);
    let d = dir.display().to_string();
    let walls: Vec<f64> = (0..n)
        .map(|_| {
            job_call(
                exe,
                home,
                &["-C", &d, "rev-parse", "-q", "--verify", "HEAD^{commit}"],
                Some(trace),
            )
        })
        .collect();
    let calls = parse_trace(&fs::read_to_string(trace).unwrap_or_default());
    let inside: Vec<f64> = calls.iter().map(|c| c.internal_ms).collect();
    let outside: Vec<f64> = walls
        .iter()
        .zip(inside.iter())
        .map(|(w, i)| w - i)
        .collect();
    (median(&walls), median(&inside), median(&outside))
}

/// One traced prepare: its wall ms, its git calls, and when it started and ended (epoch seconds).
struct Traced {
    wall: f64,
    t0: f64,
    t1: f64,
    calls: Vec<TraceCall>,
    note: String,
}

fn traced_prepare(clones: &Clones, env: &WorkspaceEnv, spy: &TraceSpy, folder: &Path) -> Traced {
    spy.clear();
    let chat = clones.chat(folder);
    let t0 = epoch_secs(SystemTime::now());
    let t = Instant::now();
    let rec = workspace::prepare(
        env,
        &clones.store,
        &chat,
        folder,
        0,
        &CancelToken::new(),
        &mut |_| {},
    );
    let wall = ms(t.elapsed());
    let t1 = epoch_secs(SystemTime::now());
    let note = match rec {
        Prepared::Done(r) => {
            let s = summary(&r);
            if let Some(p) = r.path {
                let _ = fs::remove_dir_all(p);
            }
            s
        }
        Prepared::Cancelled => "cancelled".to_owned(),
    };
    Traced {
        wall,
        t0,
        t1,
        calls: spy.calls(),
        note,
    }
}

/// Gaps between git calls: (ms, label before, label after); the first is from prepare's entry, the last to its return.
fn gaps(t: &Traced) -> Vec<(f64, String, String)> {
    let mut out = Vec::new();
    let mut prev_end = t.t0;
    let mut prev = "(entry)".to_owned();
    for c in &t.calls {
        out.push(((c.start - prev_end) * 1000.0, prev.clone(), c.label.clone()));
        prev_end = c.end;
        prev.clone_from(&c.label);
    }
    out.push(((t.t1 - prev_end) * 1000.0, prev, "(return)".to_owned()));
    out
}

fn print_timeline(label: &str, t: &Traced) {
    println!("attr [{label}]: traced run timeline ({}):", t.note);
    for (c, (gap, _, _)) in t.calls.iter().zip(gaps(t)) {
        let kids = if c.children.is_empty() {
            String::new()
        } else {
            format!(
                "  children: {}",
                c.children
                    .iter()
                    .map(|(l, ms)| format!("{l} {ms:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        println!(
            "attr [{label}]:   +{:>8.1} ms  gap {:>8.1}  git {:>8.1}  {}{kids}",
            (c.start - t.t0) * 1000.0,
            gap,
            c.internal_ms,
            c.label
        );
        if c.internal_ms > 150.0 {
            for (r, ms) in &c.regions {
                if *ms > 20.0 {
                    println!("attr [{label}]:        region {r} {ms:.1} ms");
                }
            }
        }
    }
    if let Some((gap, _, _)) = gaps(t).last() {
        println!("attr [{label}]:   gap to return {gap:.1} ms");
    }
}

/// Prints one prepare's attribution: plain runs for the wall, traced runs for git's share and the gaps between calls.
fn attribute(
    label: &str,
    clones: &Clones,
    spy_env: &WorkspaceEnv,
    spy: &TraceSpy,
    folder: &Path,
    plain_runs: usize,
    overhead: (f64, f64),
) {
    let mut cpu_sum = 0.0;
    let walls: Vec<f64> = (0..plain_runs)
        .map(|_| {
            let chat = clones.chat(folder);
            let cpu0 = own_cpu_ms();
            let t = Instant::now();
            let rec = clones.prepare(&chat, folder);
            let w = ms(t.elapsed());
            cpu_sum += own_cpu_ms() - cpu0;
            let note = rec.as_ref().map_or_else(|| "cancelled".to_owned(), summary);
            let t = Instant::now();
            if let Some(p) = rec.and_then(|r| r.path) {
                let _ = fs::remove_dir_all(p);
            }
            println!(
                "attr [{label}]: plain prepare {w:.0} ms ({note}); removing the clone after took {:.0} ms",
                ms(t.elapsed())
            );
            w
        })
        .collect();
    let cpu = cpu_sum / plain_runs as f64;
    let plain = median(&walls);
    let traced: Vec<Traced> = (0..2)
        .map(|_| traced_prepare(clones, spy_env, spy, folder))
        .collect();
    println!(
        "attr [{label}]: plain median {plain:.0} ms of {plain_runs} ({walls:.0?}), our CPU/call {cpu:.0} ms; traced walls {:.0?}",
        traced.iter().map(|t| t.wall).collect::<Vec<_>>()
    );
    print_timeline(label, &traced[0]);
    let mut by_label: BTreeMap<String, Vec<(usize, f64)>> = BTreeMap::new();
    for t in &traced {
        let mut one: BTreeMap<String, (usize, f64)> = BTreeMap::new();
        for c in &t.calls {
            let e = one.entry(c.label.clone()).or_default();
            e.0 += 1;
            e.1 += c.internal_ms;
        }
        for (k, v) in one {
            by_label.entry(k).or_default().push(v);
        }
    }
    let (ovh_plain, ovh_spy) = overhead;
    let mut sorted: Vec<(String, usize, f64)> = by_label
        .into_iter()
        .map(|(k, v)| {
            let n = v.first().map_or(0, |x| x.0);
            let t = median(&v.iter().map(|x| x.1).collect::<Vec<_>>());
            (k, n, t)
        })
        .collect();
    sorted.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut git_total = 0.0;
    let mut count = 0;
    println!("attr [{label}]: git calls by subcommand (inside git, median of 2 traced runs):");
    for (k, n, t) in &sorted {
        git_total += t;
        count += n;
        println!("attr [{label}]:   {k}: {n} call(s), {t:.1} ms");
    }
    let outside = count as f64 * ovh_plain;
    let traced_gaps: Vec<f64> = traced
        .iter()
        .map(|t| gaps(t).iter().map(|g| g.0).sum::<f64>() - t.calls.len() as f64 * ovh_spy)
        .collect();
    println!(
        "attr [{label}]: SUMMARY plain {plain:.0} ms = git inside {git_total:.0} ms + start/exit {count} x {ovh_plain:.1} = {outside:.0} ms + rest {:.0} ms; traced runs: gaps less start/exit {:.0?} ms",
        plain - git_total - outside,
        traced_gaps
    );
    let mut big: Vec<(f64, String, String)> = gaps(&traced[0])
        .into_iter()
        .filter(|(g, _, _)| *g > 50.0)
        .collect();
    big.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (g, before, after) in big {
        println!(
            "attr [{label}]: GAP {g:.0} ms (less one traced start/exit {ovh_spy:.0} = {:.0} ms) between {before} and {after}",
            g - ovh_spy
        );
    }
}

/// The checkout's status entries the way `copy_in` reads them: `?` paths (folders left out) and tracked `1` paths.
fn status_entries(dir: &Path) -> (Vec<String>, Vec<String>) {
    let out = Command::new("git")
        .args([
            "status",
            "--porcelain=v2",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--no-renames",
        ])
        .current_dir(dir)
        .output()
        .expect("git status");
    let mut untracked = Vec::new();
    let mut tracked = Vec::new();
    for raw in out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty()) {
        let line = String::from_utf8_lossy(raw).into_owned();
        if let Some(p) = line.strip_prefix("? ") {
            if !p.ends_with('/') {
                untracked.push(p.to_owned());
            }
        } else if line.starts_with("1 ")
            && let Some(p) = line.splitn(9, ' ').last()
        {
            tracked.push(p.to_owned());
        }
    }
    (untracked, tracked)
}

fn under(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        out.push(part);
    }
    out
}

fn path_key(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            std::path::Component::Prefix(p) => Some(p.as_os_str().to_string_lossy().to_lowercase()),
            std::path::Component::Normal(n) => Some(n.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

/// `first_link`'s calls: `entry_info` per component until one is missing; whether a link was met.
fn first_link_standin(root: &Path, rel: &str, calls: &mut usize) -> bool {
    let mut path = root.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        path.push(part);
        *calls += 1;
        match fsinfo::entry_info(&path) {
            Ok(info) if info.is_name_surrogate() => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Time per phase of the copy loop's file-system calls, stand-in.
#[derive(Default)]
struct LoopParts {
    spelled: Duration,
    spelled_n: usize,
    nested: Duration,
    secret: Duration,
    checkout_link: Duration,
    clone_link: Duration,
    clone_link_calls: usize,
    entry_info: Duration,
    open: Duration,
    same: Duration,
    read: Duration,
    mkdir: Duration,
    create: Duration,
    write: Duration,
    close: Duration,
    files: usize,
    whole: Duration,
}

fn file_as_spelled(top: &Path, rel: &str) -> bool {
    let path = under(top, rel);
    let name = rel.rsplit('/').next().unwrap_or_default();
    fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir())
        && path.parent().is_some_and(|parent| {
            fs::read_dir(parent).is_ok_and(|entries| {
                entries
                    .filter_map(Result::ok)
                    .any(|e| e.file_name().to_string_lossy() == name)
            })
        })
}

/// Whether a folder above `rel` holds `.git`, cached per folder, as `nested_above`.
fn nested_standin(top: &Path, rel: &str, cache: &mut HashMap<String, bool>) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    for depth in 1..parts.len() {
        let dir = parts[..depth].join("/");
        let n = *cache
            .entry(dir.clone())
            .or_insert_with(|| fs::symlink_metadata(under(top, &dir).join(".git")).is_ok());
        if n {
            return true;
        }
    }
    false
}

/// `copy_file`'s calls for one file, each phase timed into `p`.
fn copy_standin(src: &Path, to: &Path, p: &mut LoopParts) {
    let t = Instant::now();
    let _ = fsinfo::entry_info(src);
    p.entry_info += t.elapsed();
    let t = Instant::now();
    let opened = fsinfo::open(src, true).expect("open source");
    p.open += t.elapsed();
    let t = Instant::now();
    let same = path_key(&opened.final_path) == path_key(src);
    p.same += t.elapsed();
    if !same {
        println!("attr: final path differs for {}", src.display());
    }
    let t = Instant::now();
    let mut bytes = Vec::new();
    let mut file = opened.file;
    file.read_to_end(&mut bytes).expect("read");
    p.read += t.elapsed();
    let t = Instant::now();
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).expect("mkdir");
    }
    p.mkdir += t.elapsed();
    let t = Instant::now();
    let mut out = fs::File::create(to).expect("create");
    p.create += t.elapsed();
    let t = Instant::now();
    out.write_all(&bytes).expect("write");
    p.write += t.elapsed();
    let t = Instant::now();
    drop(out);
    drop(file);
    p.close += t.elapsed();
    p.files += 1;
}

/// `parse_status`'s `file_as_spelled` per tracked entry, then `copy_in`'s loop for each path into `dst` (a fresh clone of the checkout's HEAD).
fn copy_loop_standin(
    top: &Path,
    dst: &Path,
    tracked: &[String],
    untracked: &[String],
) -> LoopParts {
    let mut p = LoopParts::default();
    let t = Instant::now();
    let mut to_copy: Vec<String> = tracked
        .iter()
        .filter(|rel| file_as_spelled(top, rel))
        .cloned()
        .collect();
    p.spelled = t.elapsed();
    p.spelled_n = tracked.len();
    to_copy.extend(untracked.iter().cloned());
    let mut nested: HashMap<String, bool> = HashMap::new();
    let mut links: HashMap<String, bool> = HashMap::new();
    let whole = Instant::now();
    for rel in &to_copy {
        let t = Instant::now();
        let hit = nested_standin(top, rel, &mut nested);
        p.nested += t.elapsed();
        if hit {
            continue;
        }
        let t = Instant::now();
        let secret = rel.split('/').any(is_secret_name);
        p.secret += t.elapsed();
        if secret {
            continue;
        }
        let t = Instant::now();
        let parent = rel.rsplit_once('/').map_or("", |(a, _)| a).to_owned();
        let mut unused = 0;
        let link = if let Some(l) = links.get(&parent) {
            *l
        } else {
            let l = first_link_standin(top, &parent, &mut unused);
            links.insert(parent, l);
            l
        };
        p.checkout_link += t.elapsed();
        let t = Instant::now();
        let in_clone = first_link_standin(dst, rel, &mut p.clone_link_calls);
        p.clone_link += t.elapsed();
        if link || in_clone {
            continue;
        }
        copy_standin(&under(top, rel), &under(dst, rel), &mut p);
    }
    p.whole = whole.elapsed();
    p
}

fn per_file(d: Duration, n: usize) -> f64 {
    ms(d) * 1000.0 / n.max(1) as f64
}

/// The copy loop stand-in `runs` times on fresh clones of the checkout; prints each phase.
fn loop_standin(label: &str, base: &Path, top: &Path, runs: usize) {
    let (untracked, tracked) = status_entries(top);
    for run in 0..runs {
        let dst = base.join(format!("standin-{run}"));
        git(
            base,
            &[
                "clone",
                "-q",
                &top.display().to_string(),
                &dst.display().to_string(),
            ],
        );
        let p = copy_loop_standin(top, &dst, &tracked, &untracked);
        let n = p.files;
        println!(
            "attr [{label}]: STANDIN run {}: file_as_spelled {:.0} ms for {} tracked ({:.0} us each); loop {:.0} ms for {n} copied ({:.0} us/file)",
            run + 1,
            ms(p.spelled),
            p.spelled_n,
            per_file(p.spelled, p.spelled_n),
            ms(p.whole),
            per_file(p.whole, n),
        );
        for (what, d) in [
            ("nested_above", p.nested),
            ("secret names", p.secret),
            ("checkout first_link (cached per folder)", p.checkout_link),
            ("clone first_link (per file)", p.clone_link),
            ("copy_file entry_info", p.entry_info),
            ("copy_file fsinfo::open(read)", p.open),
            ("same_path", p.same),
            ("read_to_end", p.read),
            ("create_dir_all", p.mkdir),
            ("File::create", p.create),
            ("write_all", p.write),
            ("close source and copy", p.close),
        ] {
            println!(
                "attr [{label}]: STANDIN run {}:   {what}: {:.1} ms, {:.1} us/file",
                run + 1,
                ms(d),
                per_file(d, n)
            );
        }
        println!(
            "attr [{label}]: STANDIN run {}:   clone first_link made {} entry_info calls",
            run + 1,
            p.clone_link_calls
        );
        let _ = fs::remove_dir_all(&dst);
    }
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if e.file_name() == ".git" {
            continue;
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            files_under(&e.path(), out);
        } else {
            out.push(e.path());
        }
    }
}

const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_GENERIC_READ: u32 = 0x0012_0089;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const SHARE_ALL: u32 = 7;

fn open_with(path: &Path, access: u32, flags: u32) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(SHARE_ALL)
        .custom_flags(flags)
        .open(path)
}

type FileOp = fn(&Path) -> bool;

const FINAL_PATH_OPS: [(&str, FileOp); 9] = [
    ("a std File::open (GENERIC_READ) + close", |p| {
        fs::File::open(p).is_ok()
    }),
    (
        "b open FILE_GENERIC_READ + BACKUP_SEMANTICS + close (fsinfo::open's open alone)",
        |p| open_with(p, FILE_GENERIC_READ, BACKUP_SEMANTICS).is_ok(),
    ),
    (
        "c open READ_ATTRIBUTES + BACKUP_SEMANTICS + close (final_path's open alone)",
        |p| open_with(p, FILE_READ_ATTRIBUTES, BACKUP_SEMANTICS).is_ok(),
    ),
    (
        "d open READ_ATTRIBUTES + BACKUP + OPEN_REPARSE_POINT + close (entry_info's open alone)",
        |p| {
            open_with(
                p,
                FILE_READ_ATTRIBUTES,
                BACKUP_SEMANTICS | OPEN_REPARSE_POINT,
            )
            .is_ok()
        },
    ),
    (
        "e fsinfo::final_path (c + GetFinalPathNameByHandleW)",
        |p| fsinfo::final_path(p).is_ok(),
    ),
    (
        "f fsinfo::entry_info (d + tag query + GetFileInformationByHandle)",
        |p| fsinfo::entry_info(p).is_ok(),
    ),
    (
        "g fsinfo::open(read) (b + GetFinalPathNameByHandleW + both queries)",
        |p| fsinfo::open(p, true).is_ok(),
    ),
    ("h b + File::metadata (std's by-handle query)", |p| {
        open_with(p, FILE_GENERIC_READ, BACKUP_SEMANTICS).is_ok_and(|f| f.metadata().is_ok())
    }),
    ("i std::fs::canonicalize (reference only)", |p| {
        fs::canonicalize(p).is_ok()
    }),
];

/// Per-step std stand-ins of `fsinfo::open(read)` with the same access and flags: `CreateFileW`, std's by-handle query (`GetFileInformationByHandle` for a file with no reparse bit), `CloseHandle`; median us per file over `rounds`.
fn open_steps(files: &[PathBuf], rounds: usize) {
    let mut create = Vec::new();
    let mut query = Vec::new();
    let mut close = Vec::new();
    for _ in 0..rounds {
        let (mut c, mut q, mut d) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        for f in files {
            let t = Instant::now();
            let Ok(file) = open_with(f, FILE_GENERIC_READ, BACKUP_SEMANTICS) else {
                continue;
            };
            c += t.elapsed();
            let t = Instant::now();
            let _ = file.metadata();
            q += t.elapsed();
            let t = Instant::now();
            drop(file);
            d += t.elapsed();
        }
        create.push(per_file(c, files.len()));
        query.push(per_file(q, files.len()));
        close.push(per_file(d, files.len()));
    }
    println!(
        "attr [final path]: STEPS std stand-in per file: CreateFileW(FILE_GENERIC_READ, BACKUP_SEMANTICS) {:.1} us, File::metadata (GetFileInformationByHandle) {:.1} us, CloseHandle {:.1} us (medians of {rounds} rounds: {create:.1?} / {query:.1?} / {close:.1?})",
        median(&create),
        median(&query),
        median(&close)
    );
}

/// 1.2: what `fsinfo::open`'s parts cost per file, from public calls and std opens with the same access and flags, interleaved in rounds.
fn final_path_probe(root: &Path, rounds: usize) {
    let mut files = Vec::new();
    files_under(root, &mut files);
    let ops = FINAL_PATH_OPS;
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); ops.len()];
    let mut ok = vec![0usize; ops.len()];
    for _ in 0..rounds {
        for (k, (_, op)) in ops.iter().enumerate() {
            let t = Instant::now();
            let n = files.iter().filter(|f| op(f)).count();
            times[k].push(ms(t.elapsed()) * 1000.0 / files.len().max(1) as f64);
            ok[k] = n;
        }
    }
    let us: Vec<f64> = times.iter().map(|t| median(t)).collect();
    for (k, (name, _)) in ops.iter().enumerate() {
        println!(
            "attr [final path]: {name}: median {:.1} us/file over {} files ({} ok), rounds {:.1?}",
            us[k],
            files.len(),
            ok[k],
            times[k]
        );
    }
    open_steps(&files, rounds);
    let gfp = us[4] - us[2];
    let queries = us[5] - us[3];
    println!(
        "attr [final path]: DERIVED GetFinalPathNameByHandleW ~ e-c = {gfp:.1} us; tag + by-handle queries ~ f-d = {queries:.1} us; open(read) alone b = {:.1} us; predicted g = b + (e-c) + (f-d) = {:.1} us vs measured g {:.1} us; g - a = {:.1} us",
        us[1],
        us[1] + gfp + queries,
        us[6],
        us[6] - us[0]
    );
}

fn small_repo(dir: &Path, tracked: usize) {
    fs::create_dir_all(dir).expect("repo");
    for i in 0..tracked {
        fs::write(dir.join(format!("t{i}.txt")), format!("tracked {i}\n")).expect("file");
    }
    git(dir, &["init", "-q"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "seed"]);
}

/// Where prepare's wall time goes: git calls (trace2 through the spy git) against our own phases on four scenarios, and the final-path call's cost.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1; build git_spy first"]
fn probe_prepare_attribution() {
    let Some(guard) = Guard::new("attr") else {
        return;
    };
    let base = guard.0.clone();
    let clones = Clones::new(&base);
    let real = clones.env.git.clone().expect("git");
    println!("attr: git is {}", real.display());
    let spy = TraceSpy::new(&base, &real);
    let spy_env = WorkspaceEnv {
        git: Some(spy.exe.clone()),
        ..clones.env.clone()
    };
    let runs = runs();
    let typical = base.join("typical-2k");
    fs::create_dir_all(&typical).expect("typical");
    seed_tree(&typical, 2_000, 20 * MIB, 11);
    let home = clones.env.home.clone();
    let probe_trace = base.join("overhead-trace.jsonl");
    let (wall, inside, outside) = call_overhead(&real, &typical, &home, &probe_trace, 30);
    println!(
        "attr [overhead]: plain job call of rev-parse: wall {wall:.1} ms, inside git {inside:.1} ms, outside {outside:.1} ms (median of 30)"
    );
    spy.clear();
    let (spy_wall, spy_inside, spy_outside) =
        call_overhead(&spy.exe, &typical, &home, &spy.trace, 30);
    println!(
        "attr [overhead]: through the spy: wall {spy_wall:.1} ms, inside git {spy_inside:.1} ms, outside {spy_outside:.1} ms (median of 30)"
    );
    let overhead = (outside, spy_outside);
    attribute(
        "typical 2k clean",
        &clones,
        &spy_env,
        &spy,
        &typical,
        runs,
        overhead,
    );
    final_path_probe(&typical, runs);
    let large = base.join("large-20k");
    fs::create_dir_all(&large).expect("large");
    seed_tree(&large, 20_000, 200 * MIB, 23);
    attribute(
        "large 20k clean",
        &clones,
        &spy_env,
        &spy,
        &large,
        runs.min(3),
        overhead,
    );
    let _ = fs::remove_dir_all(&large);
    let untracked = base.join("untracked");
    small_repo(&untracked, 10);
    for i in 0..5_000 {
        let dir = untracked.join(format!("u{:02}", i / 100));
        if i % 100 == 0 {
            fs::create_dir_all(&dir).expect("dir");
        }
        fs::write(dir.join(format!("n{i:04}.txt")), format!("new file {i}\n")).expect("file");
    }
    attribute(
        "untracked 5,000",
        &clones,
        &spy_env,
        &spy,
        &untracked,
        runs,
        overhead,
    );
    loop_standin("untracked 5,000", &base, &untracked, 3);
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
    for i in (0..2_000).step_by(2) {
        let p = wide.join("big").join(format!("w{i:04}.txt"));
        let mut f = fs::OpenOptions::new().append(true).open(p).expect("open");
        f.write_all(b"changed\n").expect("append");
    }
    attribute(
        "wide 1,000 modified",
        &clones,
        &spy_env,
        &spy,
        &wide,
        runs,
        overhead,
    );
    loop_standin("wide 1,000 modified", &base, &wide, 3);
    drop(guard);
}

/// Wall ms of `n` job calls of `args` with no trace, median.
fn untraced_calls(exe: &Path, home: &Path, args: &[&str], n: usize) -> f64 {
    let walls: Vec<f64> = (0..n).map(|_| job_call(exe, home, args, None)).collect();
    median(&walls)
}

/// The real git behind Git for Windows' `cmd\git.exe` launcher, if that is what was located.
fn behind_launcher(located: &Path) -> Option<PathBuf> {
    let dir = located.parent()?;
    if !dir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("cmd"))
    {
        return None;
    }
    let real = dir.parent()?.join("mingw64").join("bin").join("git.exe");
    real.exists().then_some(real)
}

/// Follow-up to the attribution: what one git start costs (launcher or not, traced or not), and clean prepares from packed checkouts.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture --test-threads=1; build git_spy first"]
fn probe_prepare_packed() {
    let Some(guard) = Guard::new("packed") else {
        return;
    };
    let base = guard.0.clone();
    let clones = Clones::new(&base);
    let located = clones.env.git.clone().expect("git");
    let runs = runs();
    let typical = base.join("typical-2k");
    fs::create_dir_all(&typical).expect("typical");
    seed_tree(&typical, 2_000, 20 * MIB, 11);
    let home = clones.env.home.clone();
    let d = typical.display().to_string();
    let rev = [
        "-C",
        d.as_str(),
        "rev-parse",
        "-q",
        "--verify",
        "HEAD^{commit}",
    ];
    let mut exes = vec![("located", located.clone())];
    if let Some(real) = behind_launcher(&located) {
        exes.push(("mingw64 git.exe", real));
    }
    for (name, exe) in &exes {
        let version = untraced_calls(exe, &home, &["--version"], 30);
        let plain = untraced_calls(exe, &home, &rev, 30);
        let trace = base.join(format!("cost-{}.jsonl", name.replace(' ', "-")));
        let (w, i, o) = call_overhead(exe, &typical, &home, &trace, 30);
        println!(
            "attr [git cost]: {name} {}: --version {version:.1} ms; rev-parse untraced {plain:.1} ms; rev-parse traced wall {w:.1} ms, inside {i:.1}, outside {o:.1} (medians of 30)",
            exe.display()
        );
    }
    let spy = TraceSpy::new(&base, &located);
    let spy_env = WorkspaceEnv {
        git: Some(spy.exe.clone()),
        ..clones.env.clone()
    };
    spy.clear();
    let (_, _, os) = call_overhead(&spy.exe, &typical, &home, &spy.trace, 30);
    let (_, _, o) = call_overhead(&located, &typical, &home, &base.join("o.jsonl"), 30);
    let overhead = (o, os);
    let t = Instant::now();
    git(&typical, &["gc", "-q"]);
    println!(
        "attr [typical 2k packed]: git gc took {:.1} s",
        t.elapsed().as_secs_f64()
    );
    attribute(
        "typical 2k packed",
        &clones,
        &spy_env,
        &spy,
        &typical,
        runs,
        overhead,
    );
    if let Some(real) = behind_launcher(&located) {
        let direct = Clones {
            store: Store::open(&home),
            env: WorkspaceEnv {
                git: Some(real),
                ..clones.env.clone()
            },
        };
        let walls: Vec<f64> = (0..runs)
            .map(|_| {
                let t = Instant::now();
                let _ = direct.prepare_once(&typical);
                ms(t.elapsed())
            })
            .collect();
        println!(
            "attr [typical 2k packed]: plain prepare with mingw64 git.exe (no launcher): median {:.0} ms ({walls:.0?})",
            median(&walls)
        );
    }
    let large = base.join("large-20k");
    fs::create_dir_all(&large).expect("large");
    seed_tree(&large, 20_000, 200 * MIB, 23);
    let t = Instant::now();
    git(&large, &["gc", "-q"]);
    println!(
        "attr [large 20k packed]: git gc took {:.1} s",
        t.elapsed().as_secs_f64()
    );
    attribute(
        "large 20k packed",
        &clones,
        &spy_env,
        &spy,
        &large,
        runs.min(3),
        overhead,
    );
    drop(guard);
}
