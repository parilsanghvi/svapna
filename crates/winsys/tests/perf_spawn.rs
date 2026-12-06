//! Perf PR 1 spawn path (T-PERF-11, 13 of perf-speed-tests.md): `spawn_in_job` puts a child and its children in the job from the start, and `wait_for_exit` returns at the exit, the cancel or the deadline.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A temp folder holding a copy of the P2.3 launch spy, switched on.
struct Lab {
    root: PathBuf,
    spy: PathBuf,
}

impl Lab {
    fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("svperf-{}-{n}-{label}", std::process::id()));
        std::fs::create_dir_all(&root).expect("root");
        let spy = root.join("spy.exe");
        std::fs::copy(spy_exe(), &spy).expect("copy spy");
        std::fs::write(root.join("spy.on"), "").expect("marker");
        Self { root, spy }
    }

    fn command(&self, steps: &str) -> Command {
        let mut cmd = Command::new(&self.spy);
        cmd.arg(steps);
        cmd
    }

    fn reports(&self) -> Vec<BTreeMap<String, String>> {
        std::fs::read_dir(&self.root)
            .expect("dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with("report-"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .map(|text| {
                text.lines()
                    .filter_map(|l| l.split_once('='))
                    .map(|(k, v)| (k.to_owned(), v.to_owned()))
                    .collect()
            })
            .collect()
    }

    fn clear(&self) {
        for e in std::fs::read_dir(&self.root)
            .expect("dir")
            .filter_map(Result::ok)
        {
            if e.file_name().to_string_lossy().starts_with("report-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.root).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn spy_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(4) {
        find_spy(root, 3, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("p2_3_spy- test binary not built; build the crate's tests first")
}

fn find_spy(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if depth > 0 {
                find_spy(&p, depth - 1, best);
            }
        } else if name.starts_with("p2_3_spy-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

/// T-PERF-11: the spy and a grandchild it starts at once are in the kill-on-close job from their first report, 20 times over.
#[test]
fn perf11_in_job_from_the_start() {
    let lab = Lab::new("perf11");
    for i in 0..20 {
        let (mut child, job) =
            spawn_in_job(&mut lab.command("grandchild=sleep+200;sleep=200")).expect("spawn");
        assert!(
            job.contains_process(child.id()).expect("job check"),
            "iteration {i}: not in the job"
        );
        assert!(child.wait().expect("wait").success(), "iteration {i}");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut reports = lab.reports();
        while reports.len() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            reports = lab.reports();
        }
        assert_eq!(reports.len(), 2, "iteration {i}: {reports:?}");
        for r in &reports {
            assert_eq!(r.get("inJob").map(String::as_str), Some("true"), "{r:?}");
            assert_eq!(
                r.get("killOnClose").map(String::as_str),
                Some("true"),
                "{r:?}"
            );
        }
        drop(job);
        lab.clear();
    }
}

/// T-PERF-13: `wait_for_exit` returns when the child exits, with no fixed delay; compared with a plain blocking wait on the same child kind.
#[test]
fn perf13_returns_at_exit() {
    let lab = Lab::new("perf13");
    let mut helper = Vec::new();
    let mut plain = Vec::new();
    for _ in 0..15 {
        let (mut child, _job) = spawn_in_job(&mut lab.command("sleep=120")).expect("spawn");
        let t = Instant::now();
        let w = wait_for_exit(&mut child, Instant::now() + Duration::from_secs(10), || {
            false
        })
        .expect("wait");
        helper.push(t.elapsed());
        assert!(matches!(w, Waited::Exited(s) if s.success()), "{w:?}");
        let (mut child, _job) = spawn_in_job(&mut lab.command("sleep=120")).expect("spawn");
        let t = Instant::now();
        assert!(child.wait().expect("wait").success());
        plain.push(t.elapsed());
    }
    let (h, p) = (median(helper), median(plain));
    println!("perf13: wait_for_exit median {h:?}, blocking wait median {p:?}");
    assert!(
        h < p + Duration::from_millis(25),
        "wait_for_exit {h:?} against {p:?}"
    );
    let mut late = Vec::new();
    for _ in 0..10 {
        let (mut child, _job) = spawn_in_job(&mut lab.command("exit=0")).expect("spawn");
        std::thread::sleep(Duration::from_millis(300));
        let t = Instant::now();
        let w = wait_for_exit(&mut child, Instant::now() + Duration::from_secs(10), || {
            false
        })
        .expect("wait");
        late.push(t.elapsed());
        assert!(matches!(w, Waited::Exited(_)), "{w:?}");
    }
    let l = median(late);
    assert!(l < Duration::from_millis(25), "an exited child took {l:?}");
}

/// T-PERF-13, 15 (helper level): a cancel is seen within one 50 ms slice, a deadline within one slice of passing.
#[test]
fn perf13_cancel_and_deadline() {
    let lab = Lab::new("perf13c");
    let mut latencies = Vec::new();
    for _ in 0..5 {
        let (mut child, job) = spawn_in_job(&mut lab.command("sleep=10000")).expect("spawn");
        let flag = Arc::new(AtomicBool::new(false));
        let setter = {
            let flag = Arc::clone(&flag);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(130));
                flag.store(true, Ordering::SeqCst);
                Instant::now()
            })
        };
        let w = wait_for_exit(&mut child, Instant::now() + Duration::from_secs(10), || {
            flag.load(Ordering::SeqCst)
        })
        .expect("wait");
        let done = Instant::now();
        let set = setter.join().expect("setter");
        assert!(matches!(w, Waited::Cancelled), "{w:?}");
        latencies.push(done.saturating_duration_since(set));
        let _ = job.terminate();
        let _ = child.wait();
    }
    let worst = latencies.iter().max().copied().unwrap_or_default();
    let m = median(latencies);
    println!("perf13: cancel seen after median {m:?}, worst {worst:?}");
    assert!(m <= Duration::from_millis(80), "median {m:?}");
    assert!(worst <= Duration::from_millis(300), "worst {worst:?}");
    let (mut child, job) = spawn_in_job(&mut lab.command("sleep=10000")).expect("spawn");
    let t = Instant::now();
    let w = wait_for_exit(&mut child, t + Duration::from_millis(300), || false).expect("wait");
    let took = t.elapsed();
    assert!(matches!(w, Waited::TimedOut), "{w:?}");
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_millis(600),
        "{took:?}"
    );
    let _ = job.terminate();
    let _ = child.wait();
}

/// T-PERF-13 (static): the three callers wait through the helper; their 5 ms sleep loops are gone.
#[test]
fn perf13_callers_use_the_helper() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for rel in [
        "agent/src/workspace/git.rs",
        "store/src/git.rs",
        "agent/src/shell/find.rs",
    ] {
        let text = std::fs::read_to_string(crates.join(rel)).expect("source");
        assert!(
            text.contains("wait_for_exit("),
            "{rel} does not use the helper"
        );
        assert!(
            !text.contains("Duration::from_millis(5)"),
            "{rel} still sleeps 5 ms"
        );
    }
}
