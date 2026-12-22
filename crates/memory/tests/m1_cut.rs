//! The memory stand-in: alone it does nothing; told by a test, it opens the memory of a home, makes one write, and stops for good after the step it is told, so that the test can end it there.

use std::io::Write as _;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::Value;
use svapna_memory::{
    Action, Actor, Change, MemoryPath, MemoryRepo, Seams, Step, StubHook, WriteInputs,
};
use svapna_store::Clock;
use svapna_store::git::modes::GuardedGit;

/// Stopped at 2026-12-18T10:00:00Z.
struct Paused;

impl Clock for Paused {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_588_000)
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
    let after_step = move |step: Step| {
        if format!("{step:?}") == stop {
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
        Arc::new(StubHook::default()),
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
    if changes.is_empty() {
        return ExitCode::SUCCESS;
    }
    let base = status.last.expect("a trusted commit");
    let inputs = WriteInputs::default();
    let made = repo.write(&changes, base, &inputs, Actor::User, Action::Edit);
    say(&format!("{made:?}"));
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
