//! The fixture checkouts (CO), made with `fast-import` so that they can hold names a Windows folder can't.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use svapna_memory::{Checkout, CodeRef, Resolver};
use svapna_store::git::modes::GuardedGit;

use crate::build::code_ref;
use crate::fake::Real;
use crate::h::{Lab, put, real_git, real_inner, slash, snap};
use crate::lab::Paused;

const WHO: &str = "Fixture <fixture@example.test>";

/// One change of a fixture commit.
pub enum Edit<'a> {
    Put(&'a str, &'a [u8]),
    /// A symbolic link to this target.
    Link(&'a str, &'a str),
    /// A submodule at this commit.
    Module(&'a str, &'a str),
    Gone(&'a str),
}

pub fn put_text<'a>(path: &'a str, text: &'a str) -> Edit<'a> {
    Edit::Put(path, text.as_bytes())
}

/// A checkout in a lab of its own; nothing is ever checked out into it.
pub struct Co {
    pub lab: Lab,
    pub dir: PathBuf,
}

/// git with no inherited or user config; the names it is given need not fit a Windows folder.
fn git(dir: &std::path::Path) -> Command {
    let mut cmd = Command::new(real_inner());
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.test")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .current_dir(dir)
        .args(["-c", "core.protectNTFS=false"]);
    cmd
}

fn run(mut cmd: Command, args: &[&str], input: &[u8]) -> String {
    let mut child = cmd
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git");
    let _ = child.stdin.take().expect("stdin").write_all(input);
    let out = child.wait_with_output().expect("git");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {stderr}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn data(stream: &mut Vec<u8>, bytes: &[u8]) {
    let _ = writeln!(stream, "data {}", bytes.len());
    stream.extend_from_slice(bytes);
    stream.push(b'\n');
}

impl Co {
    /// A repo on `main` with no commit.
    pub fn empty(label: &str) -> Self {
        Self::init(label, "sha1")
    }

    fn init(label: &str, format: &str) -> Self {
        let lab = Lab::new(label);
        let dir = lab.dir.join("ck");
        std::fs::create_dir_all(&dir).expect("a folder");
        let format = format!("--object-format={format}");
        let args = ["init", "-q", "--template=", "-b", "main", &format];
        run(git(&dir), &args, b"");
        Self { lab, dir }
    }

    pub fn git(&self, args: &[&str]) -> String {
        run(git(&self.dir), args, b"")
    }

    /// Commits these changes on a ref: after its parents, or as a first commit when there are none.
    pub fn commit(&self, name: &str, parents: &[&str], edits: &[Edit<'_>]) -> String {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let mut stream = Vec::new();
        if parents.is_empty() {
            let _ = writeln!(stream, "reset {name}\n");
        }
        let time = 1_797_580_000 + u64::from(n);
        let _ = write!(
            stream,
            "commit {name}\nmark :1\ncommitter {WHO} {time} +0000\n"
        );
        data(&mut stream, format!("change {n}\n").as_bytes());
        for (at, parent) in parents.iter().enumerate() {
            let word = if at == 0 { "from" } else { "merge" };
            let _ = writeln!(stream, "{word} {parent}");
        }
        for edit in edits {
            match edit {
                Edit::Put(path, bytes) => {
                    let _ = writeln!(stream, "M 100644 inline {path}");
                    data(&mut stream, bytes);
                }
                Edit::Link(path, target) => {
                    let _ = writeln!(stream, "M 120000 inline {path}");
                    data(&mut stream, target.as_bytes());
                }
                Edit::Module(path, id) => {
                    let _ = writeln!(stream, "M 160000 {id} {path}");
                }
                Edit::Gone(path) => {
                    let _ = writeln!(stream, "D {path}");
                }
            }
        }
        stream.push(b'\n');
        let marks = self.lab.dir.join(format!("co-marks-{n}"));
        let export = format!("--export-marks={}", slash(&marks));
        let args = ["fast-import", "--quiet", "--force", &export];
        run(git(&self.dir), &args, &stream);
        let marks = std::fs::read_to_string(marks).expect("marks");
        marks.trim().strip_prefix(":1 ").expect("a mark").to_owned()
    }

    pub fn set(&self, name: &str, commit: &str) {
        self.git(&["update-ref", name, commit]);
    }

    /// Writes a loose ref as it stands, whatever it names.
    pub fn raw_ref(&self, name: &str, text: &str) {
        put(&self.dir.join(".git").join(name), format!("{text}\n"));
    }

    pub fn delete(&self, name: &str) {
        self.git(&["update-ref", "-d", name]);
    }

    pub fn id(&self, name: &str) -> String {
        self.git(&["rev-parse", "--verify", name])
    }

    /// Whether an object is in the repo.
    pub fn has(&self, id: &str) -> bool {
        let args = [
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname)",
        ];
        self.git(&args).lines().any(|line| line == id)
    }

    pub fn checkout(&self) -> Checkout {
        Checkout::At(self.dir.clone())
    }

    pub fn desk(&self) -> Desk {
        Desk::new(&self.lab)
    }

    /// RO: does this, which may change nothing in the checkout.
    pub fn read_only<T>(&self, read: impl FnOnce() -> T) -> T {
        let before = snap(&self.dir);
        let got = read();
        assert!(snap(&self.dir) == before, "the checkout has changed");
        got
    }
}

/// A resolver on the real runner, which logs each read.
pub struct Desk {
    pub git: Arc<Real>,
    pub resolver: Resolver,
}

impl Desk {
    pub fn new(lab: &Lab) -> Self {
        Self::on(lab, Some(real_git()))
    }

    pub fn on(lab: &Lab, located: Option<PathBuf>) -> Self {
        let git = GuardedGit::new(located, lab.home.clone(), Arc::new(Paused));
        let git = Real::new(git);
        let resolver = Resolver::new(git.clone());
        Self { git, resolver }
    }
}

/// CO-MAIN, or CO-256, with its first commit `c1` on `main`.
pub struct Main {
    pub co: Co,
    pub c1: String,
}

impl Main {
    pub fn new(label: &str) -> Self {
        Self::of(Co::empty(label))
    }

    pub fn sha256(label: &str) -> Self {
        Self::of(Co::init(label, "sha256"))
    }

    fn of(co: Co) -> Self {
        let wide = co.git(&["rev-parse", "--show-object-format"]) == "sha256";
        let module = "5b".repeat(if wide { 32 } else { 20 });
        let utf16: Vec<u8> = "runSnapshots\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let edits = [
            put_text("src/a.ts", "export function runSnapshots() {}\n"),
            put_text("Readme.md", "readme\n"),
            put_text("app/[id]/route.ts", "inBrackets\n"),
            put_text("app/i/route.ts", "inLetter\n"),
            put_text("(group)/page.ts", "inGroup\n"),
            put_text("*", "inStar\n"),
            put_text("-x.ts", "inDash\n"),
            Edit::Link("link.ts", "src/a.ts"),
            Edit::Module("sub", &module),
            Edit::Put("u16.txt", &utf16),
        ];
        let c1 = co.commit("refs/heads/main", &[], &edits);
        Self { co, c1 }
    }

    /// `origin/main` at this commit, with `origin/HEAD` on it.
    pub fn origin(&self, commit: &str) {
        self.co.set("refs/remotes/origin/main", commit);
        let head = ["refs/remotes/origin/HEAD", "refs/remotes/origin/main"];
        self.co.git(&["symbolic-ref", head[0], head[1]]);
    }
}

/// A ref to this path at this commit.
pub fn at(commit: &str, path: &str) -> CodeRef {
    CodeRef {
        commit: commit.to_owned(),
        ..code_ref(path)
    }
}

pub fn with_symbol(code_ref: CodeRef, symbol: &str) -> CodeRef {
    CodeRef {
        symbol: Some(symbol.to_owned()),
        ..code_ref
    }
}

pub fn on_branch(code_ref: CodeRef, branch: &str) -> CodeRef {
    CodeRef {
        branch: Some(branch.to_owned()),
        ..code_ref
    }
}

/// A drive letter no drive has, by Windows' own list, which asks no drive.
pub fn no_drive() -> char {
    let out = Command::new("fsutil")
        .args(["fsinfo", "drives"])
        .output()
        .expect("fsutil");
    let used = String::from_utf8_lossy(&out.stdout).to_uppercase();
    assert!(used.contains(":\\"), "{used}");
    let free = |letter: &char| !used.contains(&format!("{letter}:\\"));
    ('D'..='Z').rev().find(free).expect("a free letter")
}

/// A folder whose `.git` is a file that names a drive this computer doesn't have.
pub fn on_no_drive(lab: &Lab) -> Checkout {
    let folder = lab.dir.join("no-drive");
    let text = format!("gitdir: {}:/nowhere/.git\n", no_drive());
    put(&folder.join(".git"), text);
    Checkout::At(folder)
}
