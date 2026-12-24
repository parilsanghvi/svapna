//! A world with a daemon whose chats share one project, the config written outside and acknowledged over the pipe, and the slot read out of a request.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use crate::h24::*;

/// What C1 puts before the slot's text, with O0-P's heading.
pub const HEADING: &str = "\n\n## Project settings\n\n";
pub const MARKER: &str = "[cut: more settings than fit]";

/// C2's example file.
pub const FULL: &str = r#"v = 1

defaultMode = "ask"      # ask, acceptEdits or auto
gateRetries = 2          # 0 to 10
escalation = "ask"       # ask or showPlan
reviewMinimum = "auto"   # auto, approve or inspect

criteria = """
The result does what I asked.
"""

testFiles = ["tests/**", "**/*_test.go"]
checkConfig = ["jest.config.*", ".github/workflows/**"]
criticalPaths = ["src/auth/**"]

install = "pnpm install --frozen-lockfile"
copyIgnored = [".env"]

[[test]]
name = "unit tests"
command = "pnpm test"
folder = "."
timeoutMinutes = 10

[[constraint]]
name = "types"
command = "pnpm tsc --noEmit"
"#;
pub const FULL_SLOT: &str = "Tests:\n- unit tests: pnpm test\nConstraints:\n- types: pnpm tsc --noEmit\nCompletion criteria:\nThe result does what I asked.\nCritical paths:\n- src/auth/**";

pub const SMALL: &str = r#"v = 1
gateRetries = 3
criteria = "Tests pass."
testFiles = ["tests/**", "spec/**"]
criticalPaths = ["src/auth/**"]

[[test]]
name = "unit"
command = "pnpm test"

[[test]]
name = "e2e"
command = "pnpm e2e"
folder = "web"
timeoutMinutes = 20

[[constraint]]
name = "lint"
command = "pnpm lint"
"#;
pub const SMALL_SLOT: &str = "Tests:\n- unit: pnpm test\n- e2e: pnpm e2e\nConstraints:\n- lint: pnpm lint\nCompletion criteria:\nTests pass.\nCritical paths:\n- src/auth/**";

pub const CANARY: &str = "CANARY-UNSEEN-3f9q";

/// SMALL with a test the user hasn't seen.
pub fn edited() -> String {
    format!("{SMALL}\n[[test]]\nname = \"new\"\ncommand = \"{CANARY}\"\n")
}

/// T-O1-75's config: 20 tests with 280-character commands, 1,000 characters of criteria and 10 critical paths.
pub fn large() -> String {
    use std::fmt::Write as _;
    let mut out = format!(
        "v = 1\ncriteria = \"{}\"\ncriticalPaths = [",
        "x".repeat(1_000)
    );
    for i in 0..10 {
        let _ = write!(out, "\"src/{i}/**\", ");
    }
    out.push_str("]\n");
    for i in 0..20 {
        let command = "c".repeat(280);
        let _ = write!(
            out,
            "\n[[test]]\nname = \"test {i}\"\ncommand = \"{command}\"\n"
        );
    }
    out
}

/// V12's estimate of `len` bytes.
pub fn tokens(len: usize) -> usize {
    len.div_ceil(3)
}

/// The prompt as sent with no slot, read from the file by the test.
pub fn prompt() -> String {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../agent/prompts/system.md"
    ))
    .expect("system.md");
    source
        .split_once('\n')
        .expect("a version line")
        .1
        .trim_end()
        .to_owned()
}

/// SYS of a request.
pub fn sys(req: &Req) -> &str {
    let s = &req.body["systemInstruction"]["parts"];
    assert_eq!(s.as_array().map(Vec::len), Some(1), "{s}");
    s[0]["text"].as_str().expect("text")
}

/// SLOT of a request without its heading; `None` when the system instruction is the prompt alone.
#[track_caller]
pub fn slot(req: &Req) -> Option<String> {
    let rest = sys(req)
        .strip_prefix(prompt().as_str())
        .expect("the prompt comes first");
    (!rest.is_empty()).then(|| {
        rest.strip_prefix(HEADING)
            .unwrap_or_else(|| panic!("not the slot: {rest}"))
            .to_owned()
    })
}

/// A world, a daemon and the project of its chats.
pub struct S {
    pub w: World,
    pub d: D,
    pub project: String,
}

impl S {
    pub async fn new(label: &str, config: Option<&str>) -> Self {
        let w = World::new(&format!("o1s-{label}"));
        let d = start(&w, &format!("o1s-{label}"), &opts(config));
        let mut c = d.client().await;
        let (_, project, _) = clone_chat(&d, &mut c, &w).await;
        Self { w, d, project }
    }

    /// A clean stop and a new daemon on the same home, with `config` from now on.
    pub async fn restart(self, config: Option<&str>) -> Self {
        let Self { w, d, project } = self;
        let d = restart(&w, d, &opts(config)).await;
        Self { w, d, project }
    }

    pub fn file(&self) -> PathBuf {
        self.projects()
            .join(format!("{}.config.toml", self.project))
    }

    fn projects(&self) -> PathBuf {
        self.d.home().join("projects")
    }

    /// The config written as an editor outside the app would.
    pub fn put(&self, text: &str) {
        std::fs::write(self.file(), text).expect("write the config");
    }

    /// The raw answer to an acknowledge of the file as it is now.
    pub async fn ack(&self, c: &mut Client) -> Value {
        c.call(
            "projectConfig.acknowledge",
            json!({ "projectId": self.project, "hash": hash(&self.file()) }),
        )
        .await
    }

    pub async fn acked(&self, c: &mut Client, text: &str) {
        self.put(text);
        self.accept(c).await;
    }

    pub async fn accept(&self, c: &mut Client) {
        let r = self.ack(c).await;
        assert_eq!(r["result"], json!({}), "{r}");
    }

    /// `projectConfig.get`'s result.
    pub async fn get(&self, c: &mut Client) -> Value {
        let r = c
            .call("projectConfig.get", json!({ "projectId": self.project }))
            .await;
        r["result"].clone()
    }

    pub async fn state(&self, c: &mut Client) -> String {
        self.get(c).await["status"]["state"]
            .as_str()
            .expect("state")
            .to_owned()
    }

    /// A new chat of the project.
    pub async fn chat(&self, c: &mut Client) -> String {
        let (chat, project, _) = clone_chat(&self.d, c, &self.w).await;
        assert_eq!(project, self.project);
        chat
    }

    /// One whole run of `chat` with one call; its request.
    pub async fn run(&self, c: &mut Client, chat: &str) -> Req {
        let before = self.d.tt.model_requests().len();
        self.d.tt.push(say("ok"));
        let ev = self.d.run(c, chat, "hi").await;
        let last = &ev.last().expect("events").1;
        assert_eq!(last["state"], "finished", "{last}");
        let reqs = self.d.tt.model_requests();
        assert_eq!(reqs.len(), before + 1);
        reqs[before].clone()
    }

    /// The slot of one run in a new chat.
    pub async fn slot(&self, c: &mut Client) -> Option<String> {
        let chat = self.chat(c).await;
        slot(&self.run(c, &chat).await)
    }

    /// Whether any request so far holds `text`.
    pub fn sent(&self, text: &str) -> bool {
        self.d
            .tt
            .requests()
            .iter()
            .any(|r| String::from_utf8_lossy(&r.raw).contains(text))
    }
}

fn opts(config: Option<&str>) -> Opts {
    Opts {
        config: config.map(str::to_owned),
        ..Opts::default()
    }
}

/// H of a file, `null` with no file.
pub fn hash(path: &Path) -> Value {
    std::fs::read(path).map_or(Value::Null, |b| json!(svapna_agent::rules::sha256_hex(&b)))
}
