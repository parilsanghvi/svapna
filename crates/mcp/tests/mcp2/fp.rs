//! FP seen from outside: where its binary is, the plan it follows, and what its processes wrote down.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::SystemTime;

use serde_json::{Map, Value, json};

/// What one process of FP was given.
#[derive(Debug, Clone)]
pub struct Run {
    pub pid: u32,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub exe: PathBuf,
    pub env: Map<String, Value>,
    pub children: Vec<u32>,
    at: u64,
}

impl Run {
    fn read(path: &Path) -> Self {
        let bytes = std::fs::read(path).expect("a report");
        let seen: Value = serde_json::from_slice(&bytes).expect("the report's JSON");
        let id = |value: &Value| u32::try_from(value.as_u64().expect("an id")).expect("an id");
        let texts = seen["args"].as_array().expect("arguments").iter();
        let text = |value: &Value| value.as_str().expect("a text").to_owned();
        Self {
            pid: id(&seen["pid"]),
            args: texts.map(text).collect(),
            cwd: text(&seen["cwd"]).into(),
            exe: text(&seen["exe"]).into(),
            env: seen["env"].as_object().expect("variables").clone(),
            children: seen["children"]
                .as_array()
                .expect("children")
                .iter()
                .map(id)
                .collect(),
            at: seen["at"].as_u64().expect("a time"),
        }
    }

    /// Whether this process still runs.
    pub fn is_running(&self) -> bool {
        let out = Command::new(r"C:\Windows\System32\tasklist.exe")
            .args(["/FI", &format!("PID eq {}", self.pid), "/NH", "/FO", "CSV"])
            .output()
            .expect("tasklist");
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{}\"", self.pid))
    }
}

/// The folder that `FP_DIR` names: FP's plan, and a report of each of its processes.
#[derive(Debug, Clone)]
pub struct Reports(PathBuf);

impl Deref for Reports {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Reports {
    pub const fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    /// What FP does from its next start on; it has three tools unless the plan says otherwise.
    pub fn plan(&self, plan: &Value) {
        let mut plan = plan.clone();
        if plan["tools"].is_null() {
            plan["tools"] = three_tools();
        }
        std::fs::write(self.join("plan.json"), plan.to_string()).expect("the plan");
    }

    fn files(&self, ending: &str) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.0)
            .expect("the reports")
            .map(|e| e.expect("an entry").path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == ending)
                    && p.file_stem()
                        .is_some_and(|name| name.to_string_lossy().starts_with("run-"))
            })
            .collect();
        files.sort();
        files
    }

    /// PIDS: every process of FP that ran in this chat, in the order of their starts.
    pub fn runs(&self) -> Vec<Run> {
        let mut runs: Vec<Run> = self.files("json").iter().map(|p| Run::read(p)).collect();
        runs.sort_by_key(|run| run.at);
        runs
    }

    #[track_caller]
    pub fn one_run(&self) -> Run {
        let mut runs = self.runs();
        assert_eq!(runs.len(), 1, "one start: {runs:?}");
        runs.remove(0)
    }

    /// Every message FP was sent.
    pub fn messages(&self) -> Vec<Value> {
        self.files("log")
            .iter()
            .flat_map(|path| {
                let text = std::fs::read_to_string(path).expect("a log");
                text.lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                    .collect::<Vec<Value>>()
            })
            .collect()
    }

    /// How often FP was sent this method.
    pub fn heard(&self, method: &str) -> usize {
        let messages = self.messages();
        messages.iter().filter(|m| m["method"] == method).count()
    }

    /// SENT: the calls that reached FP.
    pub fn sent(&self) -> usize {
        self.heard("tools/call")
    }

    /// The programs that tidied up after their input was closed.
    pub fn said_bye(&self) -> usize {
        self.files("bye").len()
    }

    /// What svapna answered to FP's question.
    pub fn answer(&self) -> Value {
        let files = self.files("answer");
        let bytes = std::fs::read(files.first().expect("no answer reached FP")).expect("read");
        serde_json::from_slice(&bytes).expect("the answer's JSON")
    }
}

pub fn tool(name: &str) -> Value {
    json!({
        "name": name, "description": format!("The tool {name}."),
        "inputSchema": { "type": "object", "properties": { "number": { "type": "integer" } } },
    })
}

pub fn three_tools() -> Value {
    json!([
        tool("read_issue"),
        tool("post_comment"),
        tool("delete_repo")
    ])
}

/// A `.cmd` that starts FP with its own arguments after `first`.
pub fn starter(first: &str) -> String {
    format!("@\"{}\" {first} %*\r\n", fp_exe().display())
}

/// The newest build of `tests/mcp2_program.rs`.
pub fn fp_exe() -> &'static Path {
    static EXE: OnceLock<PathBuf> = OnceLock::new();
    EXE.get_or_init(|| {
        let own = std::env::current_exe().expect("current exe");
        own.ancestors()
            .skip(1)
            .take(4)
            .find_map(|root| {
                let mut found = Vec::new();
                find_fp(root, 3, &mut found);
                found.into_iter().max().map(|(_, path)| path)
            })
            .expect("the made-up tool program isn't built; build it with: cargo test -p svapna-mcp --test mcp2_program --no-run")
    })
}

fn find_fp(dir: &Path, depth: u32, found: &mut Vec<(SystemTime, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth > 0 {
                find_fp(&path, depth - 1, found);
            }
        } else if name.starts_with("mcp2_program-")
            && path.extension().is_some_and(|x| x == "exe")
            && let Ok(at) = e.metadata().and_then(|m| m.modified())
        {
            found.push((at, path));
        }
    }
}
