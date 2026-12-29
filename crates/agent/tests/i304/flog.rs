//! FLOG and FAIL of i340-flushed-start-tests.md: the order of a bring-back's flushes and steps, and the faults planted in them.

use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use svapna_agent::seams::{BringStep, set_bring_hook};
use svapna_store::seams::{Fault, FileStep, Hooked, on_file_steps};

pub const START: &str = "bringBackStarted";
pub const BROUGHT: &str = "broughtBack";
pub const HELD: &str = "bringBackHeld";

/// How much of a line is written before its write fails.
#[derive(Debug, Clone, Copy)]
pub enum Cut {
    Nothing,
    Half,
    AllButItsEnd,
}

/// A step that fails, named by the type of the last record written to `tasks.jsonl`.
#[derive(Debug, Clone, Copy)]
pub enum Fail {
    Messages,
    Write(&'static str, Cut),
    Flush(&'static str),
    Back,
}

type OnEntry = Box<dyn FnMut(&str) + Send>;

struct Log {
    entries: Vec<String>,
    last: String,
    fails: Vec<Fail>,
    on_entry: OnEntry,
}

impl Log {
    fn add(&mut self, entry: String) {
        (self.on_entry)(&entry);
        self.entries.push(entry);
    }

    /// What a step on `tasks.jsonl` does: a planted fault, or an entry.
    fn step(&mut self, step: FileStep<'_>) -> Option<Fault> {
        let fault = |written| {
            Some(Fault {
                written,
                error: io::Error::other("a planted fault"),
            })
        };
        match step {
            FileStep::Write(bytes) => {
                let line: Value = serde_json::from_slice(bytes).expect("a record");
                line["type"]
                    .as_str()
                    .unwrap_or_default()
                    .clone_into(&mut self.last);
                let cut = self.fails.iter().find_map(|f| match f {
                    Fail::Write(kind, cut) if *kind == self.last => Some(*cut),
                    _ => None,
                });
                return match cut? {
                    Cut::Nothing => fault(0),
                    Cut::Half => fault(bytes.len() / 2),
                    Cut::AllButItsEnd => fault(bytes.len() - 1),
                };
            }
            FileStep::Written(_) => self.add(format!("append {}", self.last)),
            FileStep::Flush => {
                let fails = |f: &Fail| matches!(f, Fail::Flush(kind) if *kind == self.last);
                if self.fails.iter().any(fails) {
                    return fault(0);
                }
            }
            FileStep::Flushed => self.add(format!("flush {}", self.last)),
            FileStep::TakeBack => {
                if self.fails.iter().any(|f| matches!(f, Fail::Back)) {
                    return fault(0);
                }
            }
            FileStep::TakenBack => self.add("taken back".to_owned()),
        }
        None
    }
}

fn lock(log: &Mutex<Log>) -> MutexGuard<'_, Log> {
    log.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Logs and fails the steps under one home until it is dropped.
pub struct Flog {
    log: Arc<Mutex<Log>>,
    _files: Hooked,
}

impl Drop for Flog {
    fn drop(&mut self) {
        set_bring_hook(None);
    }
}

impl Flog {
    pub fn on(home: &Path, fails: &[Fail]) -> Self {
        Self::with(home, fails, |_| {})
    }

    /// As [`Flog::on`], calling `on_entry` at each entry, before the next step runs.
    pub fn with(home: &Path, fails: &[Fail], on_entry: impl FnMut(&str) + Send + 'static) -> Self {
        let log = Arc::new(Mutex::new(Log {
            entries: Vec::new(),
            last: String::new(),
            fails: fails.to_vec(),
            on_entry: Box::new(on_entry),
        }));
        let of_files = log.clone();
        let files = on_file_steps(
            home,
            Box::new(move |file, step| {
                let mut log = lock(&of_files);
                match file.file_name().and_then(|n| n.to_str()) {
                    Some("tasks.jsonl") => log.step(step),
                    Some("messages.jsonl") => match step {
                        FileStep::Flush
                            if log.fails.iter().any(|f| matches!(f, Fail::Messages)) =>
                        {
                            Some(Fault {
                                written: 0,
                                error: io::Error::other("a planted fault"),
                            })
                        }
                        FileStep::Flushed => {
                            log.add("flush messages".to_owned());
                            None
                        }
                        _ => None,
                    },
                    _ => None,
                }
            }),
        );
        let of_steps = log.clone();
        set_bring_hook(Some(Box::new(move |step| {
            let entry = match step {
                BringStep::Folder => "folder",
                BringStep::Branch => "branch",
                BringStep::BackupsGone => "backups gone",
                BringStep::RefGone => "ref gone",
            };
            lock(&of_steps).add(entry.to_owned());
        })));
        Self { log, _files: files }
    }

    /// The entries so far.
    pub fn entries(&self) -> Vec<String> {
        lock(&self.log).entries.clone()
    }

    /// The entries so far, which must be exactly these.
    #[track_caller]
    pub fn is(&self, want: &[&str], what: &str) {
        assert_eq!(self.entries(), want, "{what}");
    }

    pub fn flushes(&self) -> usize {
        let entries = self.entries();
        entries.iter().filter(|e| e.starts_with("flush ")).count()
    }
}
