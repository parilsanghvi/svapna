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
        decoy(&exe);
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
    // P2.8: hooks stand in for gates around a call: actions before and after the real git, which can be skipped, and a forced exit code.
    let hook = hook_for(&dir, &config, &args, &sub);
    if let Some(h) = &hook {
        act(&h["before"], &args);
        if let Some(text) = h["stdout"].as_str() {
            print!("{text}");
        }
    }
    let code = if hook
        .as_ref()
        .is_some_and(|h| h["real"] == Value::Bool(false))
    {
        0
    } else {
        let mut cmd = Command::new(real);
        // The env key sets the real git's environment, so a test can give it its own global config.
        for (k, v) in config["env"].as_object().into_iter().flatten() {
            cmd.env(k, v.as_str().unwrap_or(""));
        }
        match cmd.args(replaced(&config, &args)).status() {
            Ok(status) => status.code().unwrap_or(1),
            Err(_) => 2,
        }
    };
    if let Some(h) = &hook {
        act(&h["after"], &args);
        if let Some(forced) = h["exit"].as_i64() {
            return ExitCode::from(u8::try_from(forced).unwrap_or(1));
        }
    }
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// Perf Z7: a copy named `sh.exe` beside a `spy.json` with a `marker` file notes that it was started.
fn decoy(exe: &Path) {
    let named_sh = exe
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("sh.exe"));
    if !named_sh {
        return;
    }
    let config: Value = std::fs::read(exe.with_file_name("spy.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    if let Some(marker) = config["marker"].as_str() {
        let _ = std::fs::write(marker, "sh.exe ran");
    }
}

/// The arguments the real git gets: with `replace`, a `[from, to]` pair, each argument equal to `from` becomes `to`.
fn replaced(config: &Value, args: &[String]) -> Vec<String> {
    let pair = (config["replace"][0].as_str(), config["replace"][1].as_str());
    let (Some(from), Some(to)) = pair else {
        return args.to_vec();
    };
    args.iter()
        .map(|a| if a == from { to.to_owned() } else { a.clone() })
        .collect()
}

/// The hook for this call: `sub` matches, `arg` (if given) is a substring of an argument, and this is the `nth` such call (1 if not given).
fn hook_for(dir: &Path, config: &Value, args: &[String], sub: &str) -> Option<Value> {
    let matches = |h: &Value, a: &[Value], s: &str| {
        h["sub"].as_str() == Some(s)
            && h["arg"].as_str().is_none_or(|want| {
                a.iter()
                    .any(|x| x.as_str().is_some_and(|x| x.contains(want)))
            })
    };
    let log = config["log"]
        .as_str()
        .map_or_else(|| dir.join("spy.jsonl"), PathBuf::from);
    let seen: Vec<Value> = std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let mine: Vec<Value> = args.iter().map(|a| json!(a)).collect();
    config["hooks"].as_array()?.iter().find_map(|h| {
        if !matches(h, &mine, sub) {
            return None;
        }
        let count = seen
            .iter()
            .filter(|c| {
                c["sub"].as_str().is_some_and(|s| {
                    matches(h, c["args"].as_array().map_or(&[][..], Vec::as_slice), s)
                })
            })
            .count();
        (u64::try_from(count).ok() == Some(h["nth"].as_u64().unwrap_or(1))).then(|| h.clone())
    })
}

/// Every file under `from` copied under `to`.
fn copy_tree(from: &Path, to: &Path) {
    let _ = std::fs::create_dir_all(to);
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let dst = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &dst);
        } else {
            let _ = std::fs::copy(e.path(), dst);
        }
    }
}

/// Runs hook actions in order: `write`, `append`, `remove`, `rename`, `junction`, `hardlink`, `symlink`, `copy`, `copyTree`, `mkdir`, `saveTree` (the call's work tree), `saveArg` (the file its last argument names) and `sleep` (milliseconds).
fn act(actions: &Value, args: &[String]) {
    for a in actions.as_array().into_iter().flatten() {
        let text = a["text"].as_str().unwrap_or("");
        if let Some(p) = a["write"].as_str() {
            let _ = std::fs::write(p, text);
        } else if let Some(p) = a["append"].as_str() {
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(p) {
                let _ = f.write_all(text.as_bytes());
            }
        } else if let Some(p) = a["remove"].as_str() {
            let _ = std::fs::remove_file(p);
        } else if let Some(p) = a["mkdir"].as_str() {
            let _ = std::fs::create_dir_all(p);
        } else if let Some(p) = a["saveTree"].as_str() {
            let tree = args.iter().find_map(|x| x.strip_prefix("--work-tree="));
            copy_tree(Path::new(tree.unwrap_or("")), Path::new(p));
        } else if let Some(p) = a["saveArg"].as_str() {
            let _ = std::fs::copy(args.last().map_or("", String::as_str), p);
        } else if let Some(ms) = a["sleep"].as_u64() {
            std::thread::sleep(Duration::from_millis(ms));
        } else if let (Some(link), Some(target)) =
            (a["hardlink"][0].as_str(), a["hardlink"][1].as_str())
        {
            let _ = std::fs::hard_link(target, link);
        } else if let (Some(link), Some(target)) =
            (a["symlink"][0].as_str(), a["symlink"][1].as_str())
        {
            let _ = std::os::windows::fs::symlink_file(target, link);
        } else if let (Some(from), Some(to)) =
            (a["copyTree"][0].as_str(), a["copyTree"][1].as_str())
        {
            copy_tree(Path::new(from), Path::new(to));
        } else if let (Some(from), Some(to)) = (a["rename"][0].as_str(), a["rename"][1].as_str()) {
            let _ = std::fs::rename(from, to);
        } else if let (Some(from), Some(to)) = (a["copy"][0].as_str(), a["copy"][1].as_str()) {
            let _ = std::fs::copy(from, to);
        } else if let (Some(link), Some(target)) =
            (a["junction"][0].as_str(), a["junction"][1].as_str())
        {
            let _ = Command::new("cmd")
                .args(["/c", "mklink", "/J", link, target])
                .output();
        }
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
    let mut line = json!({
        "args": args,
        "sub": sub,
        "cwd": std::env::current_dir().map_or_else(|_| String::new(), |d| d.display().to_string()),
        "env": env,
    });
    if let Some(name) = config["name"].as_str() {
        line["name"] = json!(name);
        line["pid"] = json!(std::process::id());
    }
    if config["whole_env"] == Value::Bool(true) {
        let text = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
        let names: Vec<String> = std::env::vars_os()
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect();
        line["names"] = json!(names);
        line["path"] = json!(text("PATH"));
        line["msystem"] = json!(text("MSYSTEM"));
    }
    let path = config["log"]
        .as_str()
        .map_or_else(|| dir.join("spy.jsonl"), PathBuf::from);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}
