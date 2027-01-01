//! ANT, the stand-in for Anthropic's `ant` (T-C6-31 to 36): it does what `plan.json` in its sign-in folder says and writes down there how it was started. Without `auth` and that plan it does nothing.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value, json};

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let folder = std::env::var_os("ANTHROPIC_CONFIG_DIR").map(PathBuf::from);
    let plan = folder.as_ref().and_then(|folder| {
        let text = std::fs::read(folder.join("plan.json")).ok()?;
        serde_json::from_slice::<Value>(&text).ok()
    });
    let (Some("auth"), Some(folder), Some(plan)) = (args.first().map(String::as_str), folder, plan)
    else {
        return;
    };
    let own = folder.join(format!("running-{}", std::process::id()));
    std::fs::write(&own, "").expect("the mark");
    let entries = std::fs::read_dir(&folder).expect("the folder").flatten();
    let at_once = entries
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("running-"))
        .count();
    let asks_token = args.get(1).is_some_and(|arg| arg == "print-credentials");
    let log = folder.join("log.jsonl");
    let earlier = std::fs::read_to_string(&log).unwrap_or_default();
    let number = earlier.matches("\"print-credentials\"").count();
    let env: Map<String, Value> = std::env::vars_os()
        .map(|(name, value)| {
            (
                name.to_string_lossy().to_ascii_uppercase(),
                json!(value.to_string_lossy()),
            )
        })
        .filter(|(name, _)| name.starts_with("ANTHROPIC_") || name.starts_with("CLAUDE_"))
        .collect();
    let line = json!({ "args": args, "env": env, "at_once": at_once });
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .expect("the log");
    file.write_all(format!("{line}\n").as_bytes())
        .expect("a line");
    std::thread::sleep(Duration::from_millis(plan["wait_ms"].as_u64().unwrap_or(0)));
    std::fs::remove_file(&own).expect("the mark goes");

    let step = &plan["prints"][number];
    if !asks_token {
        print!("{}", plan["status"].as_str().unwrap_or(""));
        return;
    }
    let seed = plan["seed"].as_str().expect("a seed");
    let token = format!("{}{}{seed}-{}", "sk-ant", "-oat01-", number + 1);
    println!("{}", step["out"].as_str().unwrap_or(&token));
    eprint!("{}", step["err"].as_str().unwrap_or(""));
    let code = step["exit"].as_i64().unwrap_or(0);
    std::process::exit(i32::try_from(code).unwrap_or(1));
}
