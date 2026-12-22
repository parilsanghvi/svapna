//! The spy git for M1's reads: alone it does nothing; copied as `git.exe` beside a `spy.json`, it logs each call and each object asked for, follows that file's rules and runs the real git.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const LONG: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::SUCCESS;
    };
    let named_git = exe
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("git.exe"));
    if !named_git {
        return ExitCode::SUCCESS;
    }
    let config = exe.with_file_name("spy.json");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rules = read(&config);
    let Ok(log) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(rules["log"].as_str().unwrap_or("NUL"))
    else {
        return ExitCode::from(2);
    };
    let mut spy = Spy {
        config,
        git: rules["git"].as_str().unwrap_or("").to_owned(),
        args,
        log,
    };
    ExitCode::from(u8::try_from(spy.run()).unwrap_or(1))
}

fn read(config: &Path) -> Value {
    std::fs::read(config)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

struct Spy {
    config: PathBuf,
    git: String,
    args: Vec<String>,
    log: File,
}

impl Spy {
    fn run(&mut self) -> i32 {
        let sub = subcommand(&self.args);
        let pid = std::process::id();
        let line = json!({ "kind": "call", "sub": sub, "args": self.args, "pid": pid });
        self.write_line(&line);
        if read(&self.config)["hang"].as_str() == Some(sub.as_str()) {
            std::thread::sleep(LONG);
        }
        let mut cmd = Command::new(&self.git);
        cmd.args(&self.args);
        if sub == "cat-file" {
            self.session(cmd)
        } else {
            cmd.status().ok().and_then(|s| s.code()).unwrap_or(1)
        }
    }

    /// Passes a session's requests to the real git one at a time, with the faults the rules name.
    fn session(&mut self, mut cmd: Command) -> i32 {
        let form = self.args.last().cloned().unwrap_or_default();
        let whole = form == "--batch";
        let Ok(mut child) = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() else {
            return 2;
        };
        let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            return 2;
        };
        let mut from = BufReader::new(from);
        let mut out = std::io::stdout();
        for id in std::io::stdin().lock().lines().map_while(Result::ok) {
            let pid = std::process::id();
            self.write_line(&json!({ "kind": "ask", "form": form, "id": id, "pid": pid }));
            let rules = read(&self.config);
            if rules["missing_once"].as_str() == Some(id.as_str()) && self.first_time(&id) {
                let _ = writeln!(out, "{id} missing");
                let _ = out.flush();
                continue;
            }
            if writeln!(to, "{id}").is_err() {
                return 2;
            }
            let mut header = String::new();
            if from.read_line(&mut header).unwrap_or(0) == 0 {
                return 128;
            }
            let size = header
                .rsplit(' ')
                .next()
                .and_then(|n| n.trim().parse().ok());
            let mut body = vec![0; size.filter(|_| whole).map_or(0, |n: usize| n + 1)];
            if from.read_exact(&mut body).is_err() {
                return 128;
            }
            let _ = out.write_all(header.as_bytes());
            let mut sent = 0;
            if whole && let Some(until) = rules["hold"][&id].as_str() {
                sent = body.len() / 2;
                let _ = out.write_all(&body[..sent]);
                let _ = out.flush();
                wait_for(until);
            }
            let _ = out.write_all(&body[sent..]);
            let _ = out.flush();
        }
        drop(to);
        child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
    }

    /// Whether no process of this spy has done this before.
    fn first_time(&self, id: &str) -> bool {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.config.with_file_name(format!("{id}.once")))
            .is_ok()
    }

    fn write_line(&mut self, line: &Value) {
        let _ = self.log.write_all(format!("{line}\n").as_bytes());
    }
}

/// Says that it waits, then waits until the test makes the file.
fn wait_for(file: &str) {
    let _ = std::fs::write(format!("{file}.ready"), "");
    let until = Instant::now() + LONG;
    while !Path::new(file).exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The first argument that is not a global option or its value.
fn subcommand(args: &[String]) -> String {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--version" {
            return arg.clone();
        }
        if arg == "-c" {
            args.next();
        } else if !arg.starts_with('-') {
            return arg.clone();
        }
    }
    String::new()
}
