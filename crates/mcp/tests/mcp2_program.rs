//! FP, the made-up tool program of the mcp2 tests: it speaks MCP by hand, does what `plan.json` in `FP_DIR` says, and writes down there what it was given and what it heard. Without `FP_DIR` it does nothing.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

const NEW_CONSOLE: u32 = 0x10;
const BREAKAWAY: u32 = 0x0100_0000;
const SLEEP: Duration = Duration::from_secs(120);
const FLOOD_CHUNKS: usize = 800;
const TOO_LARGE: usize = 9 * 1024 * 1024;

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match args.first().map(String::as_str) {
        Some("--sleep") => return std::thread::sleep(SLEEP),
        Some("--middle") => {
            let pid = sleeper(0).map_or_else(String::new, |pid| pid.to_string());
            return std::fs::write(&args[1], pid).expect("the orphan's id");
        }
        _ => {}
    }
    let Some(dir) = std::env::var_os("FP_DIR").map(PathBuf::from) else {
        return;
    };
    let plan = std::fs::read(dir.join("plan.json")).expect("the plan");
    let plan: Value = serde_json::from_slice(&plan).expect("the plan's JSON");
    Program::new(dir, plan).run(&args);
}

fn quiet(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

fn sleeper(flags: u32) -> Option<u32> {
    let mut command = Command::new(std::env::current_exe().ok()?);
    quiet(command.arg("--sleep")).creation_flags(flags);
    command.spawn().ok().map(|child| child.id())
}

/// A plain child, one whose parent has ended, one with a console of its own, and one that tries to leave the job.
fn children(orphan: &Path) -> Vec<u32> {
    let exe = std::env::current_exe().expect("own path");
    let mut middle = Command::new(exe);
    let _ = quiet(middle.arg("--middle").arg(orphan)).status();
    let orphan = std::fs::read_to_string(orphan).ok();
    let orphan = orphan.and_then(|pid| pid.parse().ok());
    [sleeper(0), orphan, sleeper(NEW_CONSOLE), sleeper(BREAKAWAY)]
        .into_iter()
        .flatten()
        .collect()
}

fn write_line(bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(bytes);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn say(message: &Value) {
    write_line(message.to_string().as_bytes());
}

fn millis(value: &Value) -> Duration {
    Duration::from_millis(value.as_u64().unwrap_or(0))
}

fn wait_for(sign: &Path) {
    let since = Instant::now();
    while !sign.exists() && since.elapsed() < SLEEP {
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct Program {
    dir: PathBuf,
    plan: Value,
    tools: Value,
    /// The call that waits for svapna's answer to a question.
    asking: Option<Value>,
}

impl Program {
    fn new(dir: PathBuf, plan: Value) -> Self {
        let tools = plan["tools"].clone();
        Self {
            dir,
            plan,
            tools,
            asking: None,
        }
    }

    fn file(&self, ending: &str) -> PathBuf {
        self.dir
            .join(format!("run-{}.{ending}", std::process::id()))
    }

    fn report(&self, args: &[String]) {
        let children = if self.plan["children"] == true {
            children(&self.file("orphan"))
        } else {
            Vec::new()
        };
        let env: Map<String, Value> = std::env::vars_os()
            .map(|(name, value)| {
                let value = value.to_string_lossy().into_owned();
                (name.to_string_lossy().into_owned(), Value::from(value))
            })
            .collect();
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|at| u64::try_from(at.as_nanos()).ok());
        let seen = json!({
            "pid": std::process::id(), "args": args, "env": env, "at": at,
            "cwd": std::env::current_dir().expect("a folder"),
            "exe": std::env::current_exe().expect("own path"),
            "children": children,
        });
        let part = self.file("part");
        std::fs::write(&part, seen.to_string()).expect("the report");
        std::fs::rename(&part, self.file("json")).expect("the report in place");
    }

    fn run(mut self, args: &[String]) {
        let held = (self.plan["hold"] == true).then(|| {
            let mut open = OpenOptions::new();
            open.write(true).create(true).truncate(true).share_mode(0);
            open.open("held.txt").expect("a file to hold")
        });
        if self.plan["made"] == true {
            std::fs::write("made.txt", std::process::id().to_string()).expect("made.txt");
        }
        if self.plan["next"].is_object() {
            let next = self.plan["next"].to_string();
            std::fs::write(self.dir.join("plan.json"), next).expect("the next start's plan");
        }
        self.report(args);
        if let Some(text) = self.plan["errors"].as_str() {
            eprint!("{text}");
        }
        if let Some(code) = self.plan["exit"].as_i64() {
            std::process::exit(i32::try_from(code).unwrap_or(1));
        }
        if let Some(banner) = self.plan["banner"].as_str() {
            write_line(banner.as_bytes());
        }
        std::thread::sleep(millis(&self.plan["readyMs"]));
        if let Some(sign) = self.plan["tells"].as_str() {
            std::fs::write(sign, "here").expect("the sign");
        }
        if let Some(sign) = self.plan["waitsFor"].as_str() {
            wait_for(Path::new(sign));
        }
        let mut log = File::create(self.file("log")).expect("the log");
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let _ = writeln!(log, "{line}");
            if let Ok(message) = serde_json::from_str::<Value>(&line) {
                self.answer(&message);
            }
        }
        match &self.plan["bye"] {
            Value::Null => {}
            Value::String(_) => std::thread::sleep(SLEEP),
            wait => {
                std::thread::sleep(millis(wait));
                std::fs::write(self.file("bye"), "tidied up").expect("the last file");
            }
        }
        drop(held);
    }

    fn era(&self) -> &str {
        self.plan["era"].as_str().unwrap_or("new")
    }

    /// The version it speaks when it is an old one.
    fn version(&self) -> &str {
        self.plan["version"].as_str().unwrap_or("2025-11-25")
    }

    fn good(&self, id: &Value, mut result: Value) -> Value {
        if self.era() == "new" {
            result["resultType"] = json!("complete");
        }
        json!({ "jsonrpc": "2.0", "id": id, "result": result })
    }

    fn text(&self, id: &Value, text: &str) -> Value {
        self.good(id, json!({ "content": [{ "type": "text", "text": text }] }))
    }

    fn answer(&mut self, message: &Value) {
        let id = &message["id"];
        let refused = |supported: &str| {
            json!({ "jsonrpc": "2.0", "id": id, "error": {
                "code": -32022, "message": "Unsupported protocol version",
                "data": { "supported": [supported], "requested": "2026-07-28" },
            } })
        };
        let unknown = || json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "unknown method" } });
        match message["method"].as_str() {
            Some("server/discover") => match self.era() {
                "new" => say(&self.good(
                    id,
                    json!({
                        "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
                        "ttlMs": 0, "cacheScope": "private",
                    }),
                )),
                "old" => say(&unknown()),
                "listsOld" => say(&refused(self.version())),
                "noneShared" => say(&refused("2099-01-01")),
                _ => {}
            },
            Some("initialize") if self.era() != "silent" => say(&self.good(
                id,
                json!({
                    "protocolVersion": self.version(), "capabilities": { "tools": { "listChanged": true } },
                    "serverInfo": { "name": "fp", "version": "1" },
                }),
            )),
            Some("tools/list") if self.plan["list"] != "never" => {
                // A long life here would let the library answer from its own memory.
                let list =
                    json!({ "tools": self.tools, "ttlMs": 3_600_000, "cacheScope": "private" });
                say(&self.good(id, list));
                if let Some(ms) = self.plan["exitAfterListMs"].as_u64() {
                    std::thread::sleep(Duration::from_millis(ms));
                    std::process::exit(5);
                }
            }
            Some("tools/call") => self.call(id, &message["params"]["arguments"]),
            None if *id == "fp-1" => {
                std::fs::write(self.file("answer"), message.to_string()).expect("the answer");
                if let Some(call) = self.asking.take() {
                    say(&self.text(&call, "went on without it"));
                }
            }
            _ => {}
        }
    }

    fn ask(&mut self, id: &Value, method: &str, params: &Value) {
        self.asking = Some(id.clone());
        say(&json!({ "jsonrpc": "2.0", "id": "fp-1", "method": method, "params": params }));
    }

    fn call(&mut self, id: &Value, input: &Value) {
        let good = self.text(id, &format!("issue {}", input["number"]));
        match input["do"].as_str().unwrap_or("") {
            "sleep" => {
                std::thread::sleep(millis(&input["ms"]));
                say(&good);
            }
            "exit" => std::process::exit(3),
            "hold" => {
                wait_for(&self.dir.join("go"));
                say(&good);
            }
            "junk" => {
                write_line(b"this line is no JSON {");
                say(&good);
            }
            "flood" => {
                let mut errors = std::io::stderr().lock();
                let chunk = vec![b'x'; 65_536];
                for _ in 0..FLOOD_CHUNKS {
                    let _ = errors.write_all(&chunk);
                }
                drop(errors);
                say(&good);
            }
            "pieces" => {
                let mut out = std::io::stdout().lock();
                for piece in format!("{good}\n").as_bytes().chunks(7) {
                    let _ = out.write_all(piece);
                    let _ = out.flush();
                }
            }
            "stranger" => {
                say(&self.text(&json!(987_654), "for somebody else"));
                say(&good);
            }
            "twice" => {
                say(&good);
                say(&good);
            }
            "large" => say(&self.text(id, &"y".repeat(TOO_LARGE))),
            "endless" => {
                let mut out = std::io::stdout().lock();
                let chunk = vec![b'z'; 65_536];
                while out.write_all(&chunk).is_ok() {}
            }
            "error" => say(
                &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": input["text"] } }),
            ),
            "change" => {
                self.tools = self.plan["later"].clone();
                say(&json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" }));
                say(&good);
            }
            "askForm" => self.ask(
                id,
                "elicitation/create",
                &json!({ "message": "Your name?", "requestedSchema": { "type": "object", "properties": {} } }),
            ),
            "askText" => self.ask(
                id,
                "sampling/createMessage",
                &json!({ "messages": [{ "role": "user", "content": { "type": "text", "text": "hi" } }], "maxTokens": 9 }),
            ),
            "askFolders" => self.ask(id, "roots/list", &json!({})),
            _ => say(&good),
        }
    }
}
