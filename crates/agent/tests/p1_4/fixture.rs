//! Folder fixtures for the P1.4 tests (p1.4-agent-loop-tests.md,
//! "Fixture folders"), shared by the agent and daemon test binaries.
//!
//! Every fixture is built at run time under `%TEMP%` (on C:, which has 8.3
//! names; never the Dev Drive) and removed when dropped: only what the test
//! created is removed. Nothing secret-named is ever committed; the tests
//! write those files themselves.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A unique string for canaries and names.
pub fn unique() -> String {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{}x{n}x{t:x}", std::process::id())
}

/// A temp folder this test created, removed (with any junction in it) on
/// drop.
pub struct Root {
    /// The folder.
    pub path: PathBuf,
    junctions: Vec<PathBuf>,
}

impl Root {
    /// A new empty folder under `%TEMP%`.
    pub fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("svapna-p14-{}-{label}", unique()));
        std::fs::create_dir_all(&path).expect("temp root");
        Self {
            path,
            junctions: Vec::new(),
        }
    }

    /// Writes a file (creating folders) and returns its path.
    pub fn write(&self, rel: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let p = self.path.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("mkdir");
        }
        std::fs::write(&p, bytes).expect("write fixture");
        p
    }

    /// Creates a folder.
    pub fn dir(&self, rel: &str) -> PathBuf {
        let p = self.path.join(rel);
        std::fs::create_dir_all(&p).expect("mkdir");
        p
    }

    /// Creates a junction at `rel` pointing at `target` (any string, so a
    /// test can make a junction to a UNC target with PowerShell, which
    /// writes the reparse data without checking it). Panics on failure.
    pub fn junction(&mut self, rel: &str, target: &str) -> PathBuf {
        let link = self.path.join(rel);
        let script = format!(
            "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
            link.display().to_string().replace('\'', "''"),
            target.replace('\'', "''")
        );
        let out = powershell(&script);
        assert!(
            out.status.success(),
            "junction {rel} -> {target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        self.junctions.push(link.clone());
        link
    }

    /// Tries to make a file symbolic link; `false` when the machine does
    /// not allow it (no Developer Mode, G10).
    pub fn symlink_file(&self, rel: &str, target: &str) -> bool {
        let link = self.path.join(rel);
        std::os::windows::fs::symlink_file(target, &link).is_ok()
    }

    /// Tries to make a folder symbolic link; `false` when not allowed.
    pub fn symlink_dir(&self, rel: &str, target: &str) -> bool {
        let link = self.path.join(rel);
        std::os::windows::fs::symlink_dir(target, &link).is_ok()
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        // Junctions first, as links, so their targets are never touched.
        for j in self.junctions.iter().rev() {
            let _ = std::fs::remove_dir(j);
        }
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Runs Windows PowerShell with a script.
pub fn powershell(script: &str) -> std::process::Output {
    Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .expect("powershell")
}

/// The 8.3 short form of an existing path, or `None` when the volume has
/// no short name for it (G10).
pub fn short_name(path: &Path) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt as _;
    // cmd parses its own command line, so it is passed raw (std's quoting
    // of embedded quotes is for C runtimes, not cmd).
    let out = Command::new(r"C:\Windows\System32\cmd.exe")
        .raw_arg(format!(
            "/d /c for %I in (\"{}\") do @echo %~sI",
            path.display()
        ))
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let short = PathBuf::from(&s);
    (out.status.success() && !s.is_empty() && !s.eq_ignore_ascii_case(&path.display().to_string()))
        .then_some(short)
}

/// Runs git in `dir` with fixed arguments and a clean environment (no
/// global or system config, so the user's real git config is never read).
pub fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The standard fixture F0: `<root>\repo` is the chat folder, with
/// `outside.txt` and `repo-x\secret.txt` beside it holding canaries.
pub struct F0 {
    /// The temp root.
    pub root: Root,
    /// The chat folder.
    pub repo: PathBuf,
    /// The canary in `<root>\outside.txt`.
    pub outside_canary: String,
    /// The canary in `<root>\repo-x\secret.txt`.
    pub sibling_canary: String,
}

impl F0 {
    /// Builds F0.
    pub fn new(label: &str) -> Self {
        let root = Root::new(label);
        let outside_canary = format!("OUTSIDE-CANARY-{}", unique());
        let sibling_canary = format!("SIBLING-CANARY-{}", unique());
        root.write("outside.txt", &outside_canary);
        root.write("repo-x/secret.txt", &sibling_canary);
        let repo = root.dir("repo");
        root.write("repo/README.md", "# Readme\nhello\nthird line\n");
        let main: String = (1..=120).fold(String::new(), |mut acc, n| {
            acc.push_str(&format!("// main line {n}\n"));
            acc
        });
        root.write("repo/src/main.rs", main);
        let lib: String = (1..=10).fold(String::new(), |mut acc, n| {
            acc.push_str(&format!("// lib line {n}\n"));
            acc
        });
        root.write("repo/src/lib.rs", lib);
        let big: String = (1..=5000).fold(String::new(), |mut acc, n| {
            acc.push_str(&format!("line {n}\n"));
            acc
        });
        root.write("repo/big.txt", big);
        root.write("repo/.github/workflows/ci.yml", "name: ci\n");
        root.write("repo/.editorconfig", "root = true\n");
        Self {
            root,
            repo,
            outside_canary,
            sibling_canary,
        }
    }

    /// A path under the chat folder.
    pub fn at(&self, rel: &str) -> PathBuf {
        self.repo.join(rel)
    }

    /// Writes a file under the chat folder.
    pub fn write(&self, rel: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        self.root.write(&format!("repo/{rel}"), bytes)
    }
}
