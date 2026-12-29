//! The M1 spy git: alone it does nothing; copied as `git.exe` beside a `spy.json`, it logs each call, follows that file's rules and runs the real git; beside a `git.cmd`, it runs that.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const SLEEPER: &str = "__spy_sleep";
const FOREVER: Duration = Duration::from_secs(600);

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
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some(SLEEPER) {
        std::thread::sleep(FOREVER);
        return ExitCode::SUCCESS;
    }
    let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let script = dir.join("git.cmd");
    if script.exists() {
        return run_script(&script);
    }
    let config: Value = std::fs::read(dir.join("spy.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let spy = Spy {
        log: PathBuf::from(config["log"].as_str().unwrap_or("NUL")),
        exe,
        config,
        args,
    };
    spy.run()
}

/// Runs the batch file as Rust starts one, with this process's arguments, streams and environment, and exits with its code.
fn run_script(script: &Path) -> ExitCode {
    let ran = Command::new(script)
        .args(std::env::args_os().skip(1))
        .status();
    match ran {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("{}: {e}", script.display());
            ExitCode::from(127)
        }
    }
}

struct Spy {
    exe: PathBuf,
    log: PathBuf,
    config: Value,
    args: Vec<String>,
}

impl Spy {
    fn run(&self) -> ExitCode {
        let sub = subcommand(&self.args);
        let stdin = (self.config["read_stdin"] == Value::Bool(true)).then(|| {
            let mut bytes = Vec::new();
            let _ = std::io::stdin().read_to_end(&mut bytes);
            bytes
        });
        self.log_call(&sub, stdin.as_deref());
        if sub == "--version"
            && let Some(v) = self.config["version"].as_str()
        {
            if v == "<fail>" {
                return ExitCode::from(1);
            }
            println!("{v}");
            return ExitCode::SUCCESS;
        }
        let rule = self.config["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["sub"].as_str() == Some(sub.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        if rule["hang"] == Value::Bool(true) {
            self.hang();
        }
        if rule["fake"] == Value::Bool(true) {
            return self.fake(&rule);
        }
        self.act(&rule["before"]);
        let code = if rule["session"].is_object() {
            self.proxy(&rule)
        } else {
            self.real(&rule, stdin)
        };
        self.act(&rule["after"]);
        if let Some(path) = rule["wait"].as_str() {
            let _ = std::fs::write(format!("{path}.ready"), "");
            let until = Instant::now() + Duration::from_secs(60);
            while !Path::new(path).exists() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    }

    fn command(&self, rule: &Value) -> Option<Command> {
        let mut cmd = Command::new(self.config["git"].as_str()?);
        for name in rule["env_remove"].as_array().into_iter().flatten() {
            cmd.env_remove(name.as_str()?);
        }
        for (k, v) in rule["env_add"].as_object().into_iter().flatten() {
            cmd.env(k, v.as_str()?);
        }
        cmd.args(&self.args);
        Some(cmd)
    }

    fn real(&self, rule: &Value, stdin: Option<Vec<u8>>) -> i32 {
        let Some(mut cmd) = self.command(rule) else {
            return 2;
        };
        if stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let Ok(mut child) = cmd.spawn() else {
            return 2;
        };
        if let (Some(bytes), Some(mut to)) = (stdin, child.stdin.take()) {
            let _ = to.write_all(&bytes);
        }
        child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
    }

    /// Starts a second process, records its id, and never returns while the test needs it.
    fn hang(&self) {
        if let Ok(child) = Command::new(&self.exe).arg(SLEEPER).spawn() {
            self.write_line(&json!({ "kind": "sleeper", "pid": child.id() }));
        }
        std::thread::sleep(FOREVER);
    }

    /// Writes the asked number of bytes, or the asked text, and exits with the asked code without running git.
    fn fake(&self, rule: &Value) -> ExitCode {
        let bytes = |v: &Value| {
            v.as_str().map_or_else(
                || vec![b'x'; v.as_u64().map_or(0, |n| usize::try_from(n).unwrap_or(0))],
                |s| s.as_bytes().to_vec(),
            )
        };
        let _ = std::io::stderr().write_all(&bytes(&rule["stderr"]));
        let _ = std::io::stdout().write_all(&bytes(&rule["stdout"]));
        let _ = std::io::stdout().flush();
        if rule["then_hang"] == Value::Bool(true) {
            self.hang();
        }
        let code = rule["exit"].as_u64().unwrap_or(0);
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    }

    /// Passes a session's requests to the real git one at a time, with a fault at the ids the rule names.
    fn proxy(&self, rule: &Value) -> i32 {
        let faults = &rule["session"];
        let is = |fault: &str, id: &str| faults[fault].as_str() == Some(id);
        let Some(mut cmd) = self.command(rule) else {
            return 2;
        };
        let Ok(mut child) = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() else {
            return 2;
        };
        let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            return 2;
        };
        let mut from = BufReader::new(from);
        let mut out = std::io::stdout();
        for id in std::io::stdin().lock().lines().map_while(Result::ok) {
            if is("flood", &id) {
                let mut noise = vec![b'e'; 1024 * 1024];
                noise.extend_from_slice(b"\nTAIL-MARK\n");
                let _ = std::io::stderr().write_all(&noise);
            }
            if writeln!(to, "{id}").is_err() {
                return 2;
            }
            let mut header = String::new();
            if from.read_line(&mut header).unwrap_or(0) == 0 {
                return 2;
            }
            let size = header
                .rsplit(' ')
                .next()
                .and_then(|n| n.trim().parse::<usize>().ok());
            let mut body = vec![0; size.map_or(0, |n| n + 1)];
            if from.read_exact(&mut body).is_err() {
                return 2;
            }
            let _ = out.write_all(header.as_bytes());
            if is("stall", &id) {
                let _ = out.flush();
                self.hang();
            }
            if is("die", &id) {
                let _ = out.write_all(&body[..body.len() / 2]);
                let _ = out.flush();
                let _ = child.kill();
                return 3;
            }
            let _ = out.write_all(&body);
            let _ = out.flush();
        }
        drop(to);
        child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
    }

    /// Does the listed file actions in order and logs how each went.
    fn act(&self, actions: &Value) {
        for a in actions.as_array().into_iter().flatten() {
            let path = a["path"].as_str().unwrap_or("");
            let op = a["op"].as_str().unwrap_or("");
            let done = match op {
                "append" => std::fs::OpenOptions::new()
                    .append(true)
                    .share_mode(7)
                    .open(path)
                    .and_then(|mut f| f.write_all(a["text"].as_str().unwrap_or("").as_bytes())),
                "link" => std::fs::hard_link(path, a["to"].as_str().unwrap_or("")),
                _ => Err(std::io::Error::other("no such action")),
            };
            self.write_line(&json!({
                "kind": "act",
                "op": op,
                "ok": done.is_ok(),
                "code": done.err().and_then(|e| e.raw_os_error()),
            }));
        }
    }

    /// Only git's own variables and the message language are logged, never the rest of the environment.
    fn log_call(&self, sub: &str, stdin: Option<&[u8]>) {
        let env: serde_json::Map<String, Value> = std::env::vars_os()
            .filter_map(|(k, v)| {
                let k = k.to_string_lossy().to_ascii_uppercase();
                let keep = k.starts_with("GIT_") || k == "LC_ALL" || k == "LANGUAGE";
                keep.then(|| (k, json!(v.to_string_lossy())))
            })
            .collect();
        self.write_line(&json!({
            "kind": "call",
            "name": self.config["name"],
            "args": self.args,
            "sub": sub,
            "cwd": std::env::current_dir().map_or_else(|_| String::new(), |d| d.display().to_string()),
            "env": env,
            "pid": std::process::id(),
            "stdin": stdin.map(|b| String::from_utf8_lossy(b).into_owned()),
        }));
    }

    fn write_line(&self, line: &Value) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
        {
            let _ = f.write_all(format!("{line}\n").as_bytes());
        }
    }
}

/// The first argument that is not a global option or its value, or `--version`.
fn subcommand(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--version" {
            return a.clone();
        }
        if a == "-c" || a == "-C" {
            i += 2;
        } else if a.starts_with('-') {
            i += 1;
        } else {
            return a.clone();
        }
    }
    String::new()
}
