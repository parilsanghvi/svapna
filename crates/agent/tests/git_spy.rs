//! The P2.2 spy git: alone it does nothing; copied as `git.exe` next to a `spy.json`, it logs each call and runs the real git.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use serde_json::{Value, json};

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
    if args.first().map(String::as_str) == Some("__spy_sleep") {
        std::thread::sleep(Duration::from_secs(3600));
        return ExitCode::SUCCESS;
    }
    let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let config: Value = std::fs::read(dir.join("spy.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let sub = subcommand(&args);
    log(&dir, &config, &args, &sub);
    if args.iter().any(|a| a == "--version")
        && let Some(v) = config["version"].as_str()
    {
        if v == "<fail>" {
            return ExitCode::from(1);
        }
        print!("{v}");
        return ExitCode::SUCCESS;
    }
    if config["hang"].as_str() == Some(sub.as_str()) {
        if let Ok(child) = Command::new(&exe).arg("__spy_sleep").spawn() {
            let _ = std::fs::write(dir.join("grandchild.pid"), child.id().to_string());
        }
        std::thread::sleep(Duration::from_secs(3600));
        return ExitCode::SUCCESS;
    }
    let Some(real) = config["git"].as_str().map(PathBuf::from) else {
        return ExitCode::from(2);
    };
    match Command::new(real).args(&args).status() {
        Ok(status) => ExitCode::from(u8::try_from(status.code().unwrap_or(1)).unwrap_or(1)),
        Err(_) => ExitCode::from(2),
    }
}

/// The first argument that is not a global option or its value.
fn subcommand(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-c" || a == "-C" {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        return a.clone();
    }
    String::new()
}

fn log(dir: &Path, config: &Value, args: &[String], sub: &str) {
    let env: serde_json::Map<String, Value> = std::env::vars_os()
        .filter_map(|(k, v)| {
            let k = k.to_string_lossy().into_owned();
            let upper = k.to_ascii_uppercase();
            let keep = upper.starts_with("GIT_") || upper == "LC_ALL";
            keep.then(|| (k, json!(v.to_string_lossy())))
        })
        .collect();
    let line = json!({
        "args": args,
        "sub": sub,
        "cwd": std::env::current_dir().map_or_else(|_| String::new(), |d| d.display().to_string()),
        "env": env,
    });
    let path = config["log"]
        .as_str()
        .map_or_else(|| dir.join("spy.jsonl"), PathBuf::from);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}
