//! The memory stand-in: alone it does nothing; told by a test, it opens the memory of a home, does one thing with it, and stops for good after the step it is told, or after that step's n-th time, so that the test can end it there.

use std::io::Write as _;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use svapna_memory::{
    Action, Actor, Change, MemoryChecker, MemoryPath, MemoryRepo, Seams, Step, WriteInputs,
};
use svapna_store::git::modes::GuardedGit;
use svapna_store::{Clock, RunId};

/// Stopped at 2026-12-18T10:00:00Z.
struct Paused;

impl Clock for Paused {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_hours(499_330)
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        0
    }
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() != Some("cut") {
        return ExitCode::SUCCESS;
    }
    let told: Value = serde_json::from_reader(std::io::stdin()).expect("what to do");
    let text = |key: &str| told[key].as_str().unwrap_or_default().to_owned();
    let home = std::path::PathBuf::from(text("home"));
    let stop = text("step");
    let nth = told["nth"].as_u64().unwrap_or(1);
    let seen = AtomicU64::new(0);
    let tell = text("passing");
    let after_step = move |step: Step| {
        let done = format!("{step:?}");
        if done == tell {
            say("passing");
        }
        if done == stop && seen.fetch_add(1, Ordering::SeqCst) + 1 == nth {
            say("stopped");
            std::thread::sleep(Duration::from_secs(120));
        }
    };
    let clock: Arc<dyn Clock> = Arc::new(Paused);
    let git = GuardedGit::new(Some(text("git").into()), home.clone(), Arc::clone(&clock));
    let repo = MemoryRepo::open_with(
        home,
        Arc::new(git),
        clock,
        Arc::new(MemoryChecker::new()),
        |_| {},
        Seams {
            after_step: Some(Arc::new(after_step)),
            write_timeout: None,
        },
    );
    let status = repo.status();
    say("opened");
    let changes: Vec<Change> = told["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(change)
        .collect();
    let inputs = WriteInputs::default();
    let (live, last) = (status.live, status.last);
    let done = match text("act").as_str() {
        "acknowledge" => format!("{:?}", repo.acknowledge(live, last, &inputs)),
        "revert" => format!("{:?}", repo.revert(live, last)),
        "startFresh" => format!("{:?}", repo.start_fresh()),
        "gc" => format!("{:?}", repo.gc()),
        _ if changes.is_empty() => return ExitCode::SUCCESS,
        _ => {
            let base = last.expect("a trusted commit");
            if let Some(run) = told["run"].as_str() {
                let run = RunId::parse(run).expect("a run id");
                format!("{:?}", repo.write_run(&changes, base, &inputs, &run))
            } else {
                let made = repo.write(&changes, base, &inputs, Actor::User, Action::Edit);
                format!("{made:?}")
            }
        }
    };
    say(&done);
    ExitCode::SUCCESS
}

/// A path with its new bytes, or with none to remove it.
fn change(told: &Value) -> Change {
    let path = MemoryPath::parse(told["path"].as_str().expect("a path")).expect("a memory path");
    match told["bytes"].as_str() {
        Some(bytes) => Change::Put {
            path,
            bytes: bytes.as_bytes().to_vec(),
        },
        None => Change::Remove { path },
    }
}

fn say(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}
