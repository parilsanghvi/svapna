//! The O1 texts and values, the lab, snapshots and file-system faults; the daemon's O1 tests use them too.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use svapna_protocol::{ChatMode, Escalation, ProjectCheck, ProjectConfig, ReviewLevel};

use crate::fixture::Root;

pub const P: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
pub const P2: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ac";
pub const MIB: usize = 1024 * 1024;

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

const NOTED: &str = r#"v = 1

defaultMode = "ask"      # ask, acceptEdits or auto
gateRetries = 2          # 0 to 10
escalation = "ask"       # ask or showPlan
reviewMinimum = "auto"   # auto, approve or inspect

criteria = """
The result does what I asked.
"""

testFiles = [
  "tests/**", # the test tree
  "**/*_test.go",
]
checkConfig = ["jest.config.*", ".github/workflows/**"]
criticalPaths = ["src/auth/**"]

install = "pnpm install --frozen-lockfile" # the install
futureKnob = 3
copyIgnored = [".env"]

# about the unit tests
[[test]]
name = "unit tests"
command = "pnpm test" # run them all
folder = "."
timeoutMinutes = 10
retries = 1

# about the types
[[constraint]]
name = "types"
command = "pnpm tsc --noEmit"

[extra]
a = 1
# the end
"#;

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

/// FULL-NOTED with LF line ends and no BOM, for cases that take something out first.
pub fn noted_lf() -> String {
    NOTED.to_owned()
}

/// FULL-NOTED: a BOM and CRLF, with comments and unknown keys.
pub fn noted() -> String {
    bom_crlf(NOTED)
}

pub fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

pub fn bom_crlf(text: &str) -> String {
    format!("\u{feff}{}", crlf(text))
}

/// FULL with its checks as inline arrays.
pub fn full_inline() -> String {
    let top = FULL.split("\n[[test]]").next().expect("the top of FULL");
    format!(
        "{top}\ntest = [{{ name = \"unit tests\", command = \"pnpm test\", folder = \".\", timeoutMinutes = 10 }}]\nconstraint = [{{ name = \"types\", command = \"pnpm tsc --noEmit\" }}]\n"
    )
}

pub fn check(name: &str, command: &str, folder: &str, timeout_minutes: i64) -> ProjectCheck {
    ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: folder.to_owned(),
        timeout_minutes,
    }
}

pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// FULL's values.
pub fn full() -> ProjectConfig {
    ProjectConfig {
        test: vec![check("unit tests", "pnpm test", ".", 10)],
        constraint: vec![check("types", "pnpm tsc --noEmit", ".", 10)],
        criteria: "The result does what I asked.\n".to_owned(),
        test_files: strings(&["tests/**", "**/*_test.go"]),
        check_config: strings(&["jest.config.*", ".github/workflows/**"]),
        critical_paths: strings(&["src/auth/**"]),
        copy_ignored: strings(&[".env"]),
        install: "pnpm install --frozen-lockfile".to_owned(),
        ..ProjectConfig::default()
    }
}

/// SMALL's values.
pub fn small() -> ProjectConfig {
    ProjectConfig {
        test: vec![
            check("unit", "pnpm test", ".", 10),
            check("e2e", "pnpm e2e", "web", 20),
        ],
        constraint: vec![check("lint", "pnpm lint", ".", 10)],
        criteria: "Tests pass.".to_owned(),
        test_files: strings(&["tests/**", "spec/**"]),
        critical_paths: strings(&["src/auth/**"]),
        gate_retries: 3,
        ..ProjectConfig::default()
    }
}

/// A TOML basic string, every control character escaped.
pub fn q(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `text` padded with comment lines to exactly `len` bytes.
pub fn padded(text: &str, len: usize) -> String {
    let mut text = text.to_owned();
    while len - text.len() > 200 {
        text.push_str(&format!("# {}\n", "p".repeat(97)));
    }
    let left = len - text.len();
    text.push_str(&format!("#{}\n", "p".repeat(left - 2)));
    assert_eq!(text.len(), len);
    text
}

/// CAP's values: everything exactly at its cap.
pub fn cap() -> ProjectConfig {
    let name = |list: &str, i: usize| {
        let c = if i.is_multiple_of(2) {
            "x"
        } else {
            "\u{1f9ea}"
        };
        let head = format!("{list}{i:02}");
        format!("{head}{}", c.repeat(80 - head.chars().count()))
    };
    let checks = |list: &str| {
        (0..20)
            .map(|i| check(&name(list, i), &"c".repeat(500), &"f".repeat(260), 60))
            .collect()
    };
    let globs = |tag: &str| -> Vec<String> {
        (0..200)
            .map(|i| format!("{tag}{i:03}{}", "g".repeat(296)))
            .collect()
    };
    ProjectConfig {
        test: checks("t"),
        constraint: checks("c"),
        criteria: "x\n".repeat(500),
        test_files: globs("a"),
        check_config: globs("b"),
        critical_paths: globs("c"),
        copy_ignored: globs("d"),
        install: "i".repeat(500),
        default_mode: ChatMode::Auto,
        gate_retries: 10,
        escalation: Escalation::ShowPlan,
        review_minimum: ReviewLevel::Inspect,
    }
}

/// A new empty folder in the shared lab folder (P1.0 C24.11).
pub fn lab(label: &str) -> Root {
    Root::new(&format!("o1-{label}"))
}

/// A file's bytes and last-write time; `None` when nothing can be read there.
pub type Kept = Option<(Vec<u8>, SystemTime)>;

pub fn kept(path: &Path) -> Kept {
    let bytes = std::fs::read(path).ok()?;
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some((bytes, modified))
}

/// Every entry below `dir` with its bytes and last-write time, links not followed (SNAP).
pub fn snap(dir: &Path) -> Vec<(PathBuf, Kept)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let kind = e.file_type().expect("type");
            if kind.is_dir() && !kind.is_symlink() {
                stack.push(e.path());
            }
            out.push((e.path(), kept(&e.path())));
        }
    }
    out.sort();
    out
}

/// Opens `path` sharing only `share`: 0 locks readers out, 1 lets them read but nobody replace or delete it.
pub fn hold(path: &Path, share: u32) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(share)
        .open(path)
        .expect("hold the file")
}

/// Runs `icacls` on a path, for everyone.
pub fn icacls(path: &Path, args: &[&str]) {
    let out = std::process::Command::new(r"C:\Windows\System32\icacls.exe")
        .arg(path)
        .args(args)
        .output()
        .expect("icacls");
    assert!(
        out.status.success(),
        "icacls {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A deny entry for everyone on a path, taken off again when dropped.
pub struct Deny(PathBuf);

impl Deny {
    pub fn new(path: &Path, rights: &[&str]) -> Self {
        for r in rights {
            icacls(path, &["/deny", &format!("*S-1-1-0:{r}")]);
        }
        Self(path.to_path_buf())
    }
}

impl Drop for Deny {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}
