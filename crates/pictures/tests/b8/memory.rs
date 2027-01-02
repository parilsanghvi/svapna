//! What cleaning costs in memory: each row runs in a process of its own, which reads its own peak.

use std::path::{Path, PathBuf};
use std::process::Command;

use svapna_pictures::{Refusal, clean};

use crate::{e_hostile, look};

/// The child's file, or the name of a run without one.
const JOB: &str = "SVAPNA_B8_MEMORY_JOB";

pub struct Cost {
    /// The peak over the start, in MB.
    pub peak: f64,
    /// What is still held at the end, in MB.
    pub left: f64,
    pub answer: String,
}

/// The process's peak and present memory, in MB.
#[cfg(windows)]
fn now() -> (f64, f64) {
    let script = format!(
        "$p=Get-Process -Id {};\"$($p.PeakPagedMemorySize64) $($p.PagedMemorySize64)\"",
        std::process::id()
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("powershell");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut numbers = text.split_whitespace().map(str::parse::<f64>);
    let mut next = || numbers.next().expect("two numbers").expect("a number") / 1_048_576.0;
    (next(), next())
}

/// The process's peak and present memory, in MB.
#[cfg(not(windows))]
fn now() -> (f64, f64) {
    let text = std::fs::read_to_string("/proc/self/status").expect("its status");
    let of = |name: &str| {
        let line = text.lines().find(|line| line.starts_with(name));
        let number = line.and_then(|line| line.split_whitespace().nth(1));
        number.expect("a line").parse::<f64>().expect("a number") / 1_024.0
    };
    (of("VmHWM:"), of("VmRSS:"))
}

fn run(job: &Path) -> Cost {
    let out = Command::new(std::env::current_exe().expect("this test"))
        .args(["memory::child", "--exact", "--ignored", "--nocapture"])
        .env(JOB, job)
        .output()
        .expect("a child");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{}: {text}{errors}", job.display());
    let line = text.lines().find_map(|line| line.split_once("COST "));
    let mut words = line.expect("a cost").1.splitn(3, ' ');
    let mut next = || words.next().expect("three words").to_owned();
    Cost {
        peak: next().parse().expect("a number"),
        left: next().parse().expect("a number"),
        answer: next(),
    }
}

/// What cleaning this file costs.
pub fn of_file(name: &str, file: &[u8]) -> Cost {
    let path: PathBuf =
        std::env::temp_dir().join(format!("svapna-b8-{}-{name}", std::process::id()));
    std::fs::write(&path, file).expect("the file");
    let cost = run(&path);
    std::fs::remove_file(&path).expect("gone again");
    cost
}

/// What the whole run over changed files costs.
pub fn of_changes() -> Cost {
    run(Path::new("changes"))
}

#[test]
#[ignore = "started by the memory cases"]
fn child() {
    let Some(job) = std::env::var_os(JOB) else {
        return;
    };
    let (answer, before);
    if job == "changes" {
        before = now().1;
        answer = format!("{} taken", e_hostile::change_files());
    } else {
        let file = std::fs::read(job).expect("the file");
        before = now().1;
        answer = match clean(&file) {
            Ok(picture) => {
                look::is_clean(&picture, "the child's");
                format!("{}x{}", picture.width, picture.height)
            }
            Err(why) => format!("{why:?}"),
        };
    }
    let (peak, left) = now();
    println!("COST {} {} {answer}", peak - before, left - before);
}

/// A refusal before anything is unpacked costs next to nothing.
#[track_caller]
pub fn unpacks_nothing(name: &str, file: &[u8], why: Refusal) {
    let cost = of_file(name, file);
    assert_eq!(cost.answer, format!("{why:?}"), "{name}");
    assert!(cost.peak < 20.0, "{name}: {} MB", cost.peak);
}
