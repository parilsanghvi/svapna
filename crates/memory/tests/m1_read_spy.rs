//! The spy git for M1's memory: alone it does nothing; copied as `git.exe` beside a `spy.json`, it logs each call and each object asked for, follows that file's rules and runs the real git.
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
        let session = sub == "cat-file";
        let mut stdin = Vec::new();
        if !session {
            let _ = std::io::stdin().read_to_end(&mut stdin);
        }
        self.log_call(&sub, &stdin);
        let rules = read(&self.config);
        if sub == "--version"
            && let Some(version) = rules["version"].as_str()
        {
            println!("{version}");
            return 0;
        }
        let rule = |name: &str| rules[name][&sub].clone();
        if let Some(lock) = rule("lock").as_str() {
            if let Some(folder) = Path::new(lock).parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = std::fs::write(lock, "");
            std::thread::sleep(LONG);
        }
        if rules["hang"].as_str() == Some(sub.as_str()) {
            std::thread::sleep(LONG);
        }
        let append = rule("append");
        if let (Some(to), Some(text)) = (append["to"].as_str(), append["text"].as_str()) {
            let open = OpenOptions::new().append(true).open(to);
            let done = open.and_then(|mut file| file.write_all(text.as_bytes()));
            let said = append["said"].as_str().unwrap_or("NUL");
            let _ = std::fs::write(said, if done.is_ok() { "added" } else { "refused" });
        }
        if let Some(code) = rule("fail").as_i64() {
            eprintln!("fatal: the spy was told to fail");
            return i32::try_from(code).unwrap_or(1);
        }
        let mut cmd = Command::new(&self.git);
        cmd.args(&self.args);
        for (name, value) in rules["env"].as_object().into_iter().flatten() {
            cmd.env(name, value.as_str().unwrap_or_default());
        }
        let more = rule("add_args");
        cmd.args(
            more.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
        if session {
            return self.session(cmd);
        }
        let code = one_shot(&mut cmd, &stdin, rule("print").as_str());
        if let Some(until) = rule("wait").as_str() {
            wait_for(until);
        }
        if rules["hang_after"].as_str() == Some(sub.as_str()) {
            std::thread::sleep(LONG);
        }
        code
    }

    /// Only git's own variables and the message language are logged, never the rest of the environment.
    fn log_call(&mut self, sub: &str, stdin: &[u8]) {
        let env: serde_json::Map<String, Value> = std::env::vars_os()
            .filter_map(|(name, value)| {
                let name = name.to_string_lossy().to_ascii_uppercase();
                let keep = name.starts_with("GIT_") || name == "LC_ALL" || name == "LANGUAGE";
                keep.then(|| (name, json!(value.to_string_lossy())))
            })
            .collect();
        let cwd =
            std::env::current_dir().map_or_else(|_| String::new(), |d| d.display().to_string());
        let look = read(&self.config)["look"].clone();
        let there = look.as_array().into_iter().flatten();
        let there = there.filter(|path| Path::new(path.as_str().unwrap_or_default()).exists());
        self.write_line(&json!({
            "kind": "call",
            "sub": sub,
            "there": there.collect::<Vec<_>>(),
            "args": self.args,
            "pid": std::process::id(),
            "env": env,
            "cwd": cwd,
            "stdin": String::from_utf8_lossy(stdin),
        }));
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

/// Runs the real git with these bytes on stdin; `print` goes out in place of what it says.
fn one_shot(cmd: &mut Command, stdin: &[u8], print: Option<&str>) -> i32 {
    cmd.stdin(Stdio::piped());
    if print.is_some() {
        cmd.stdout(Stdio::null());
    }
    let Ok(mut child) = cmd.spawn() else {
        return 2;
    };
    if let Some(mut to) = child.stdin.take() {
        let _ = to.write_all(stdin);
    }
    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
    if let Some(print) = print {
        print!("{print}");
        let _ = std::io::stdout().flush();
    }
    code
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
