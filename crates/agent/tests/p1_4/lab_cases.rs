//! The lab-choice cases T-P1.0-217 and 218, run by each shared lab root's own test binary against a scratch tree.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::lab;

/// A lab one root made: its folder, and the root itself, which removes the folder when dropped.
pub type Made = (PathBuf, Box<dyn Any>);

/// A lab root under test: the start of its folder names, and how it makes a lab for a candidate in place of cargo's target tmp folder.
pub struct Maker<'a> {
    pub prefix: &'a str,
    pub make: &'a dyn Fn(&Path) -> Made,
}

static N: AtomicU32 = AtomicU32::new(0);

/// A scratch tree in the system temp folder, removed on drop (after any listing denial is lifted).
struct Scratch {
    top: PathBuf,
    denied: Vec<PathBuf>,
}

impl Scratch {
    fn new(case: &str) -> Self {
        let n = N.fetch_add(1, Ordering::Relaxed);
        let top = std::env::temp_dir().join(format!("svlc-{}-{n}-{case}", std::process::id()));
        std::fs::create_dir_all(&top).expect("scratch");
        Self {
            top: canon(&top),
            denied: Vec::new(),
        }
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let p = self.top.join(rel);
        std::fs::create_dir_all(&p).expect("scratch dir");
        p
    }

    fn file(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.top.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("scratch dir");
        std::fs::write(&p, text).expect("scratch file");
        p
    }

    fn deny_listing(&mut self, rel: &str) {
        let p = self.top.join(rel);
        icacls(&p, &["/deny", "*S-1-1-0:(RD)"]);
        self.denied.push(p);
    }

    fn allow_listing(&mut self) {
        for p in self.denied.drain(..) {
            icacls(&p, &["/remove:d", "*S-1-1-0"]);
        }
    }

    /// Every entry under the top, links not followed, as (relative path, is a folder).
    fn tree(&self) -> Vec<(PathBuf, bool)> {
        let mut out = Vec::new();
        let mut stack = vec![self.top.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("list scratch").flatten() {
                let kind = e.file_type().expect("type");
                out.push((
                    e.path().strip_prefix(&self.top).expect("rel").to_path_buf(),
                    kind.is_dir(),
                ));
                // Junctions count as links here, so the walk never leaves the tree.
                if kind.is_dir() && !kind.is_symlink() {
                    stack.push(e.path());
                }
            }
        }
        out.sort();
        out
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.allow_listing();
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.top).is_ok() || !self.top.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn canon(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .map_or_else(|| c.clone(), PathBuf::from)
}

fn run(cmd: &mut Command) -> Output {
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    svapna_winsys::spawn::spawn(cmd)
        .and_then(std::process::Child::wait_with_output)
        .expect("start")
}

fn ok(cmd: &mut Command, what: &str) {
    let out = run(cmd);
    assert!(
        out.status.success(),
        "{what}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn icacls(p: &Path, args: &[&str]) {
    ok(
        Command::new(r"C:\Windows\System32\icacls.exe")
            .arg(p)
            .args(args),
        "icacls",
    );
}

fn junction(link: &Path, target: &Path) {
    ok(
        Command::new(r"C:\Windows\System32\cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(link)
            .arg(target),
        "mklink /J",
    );
}

fn git_init(dir: &Path) {
    ok(
        Command::new("git")
            .args(["init", "-q"])
            .arg(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL"),
        "git init",
    );
}

/// The lab's folder sits right under `parent`.
#[track_caller]
fn under(made: &Path, parent: &Path, what: &str) {
    assert!(made.is_dir(), "{what}: the lab exists: {}", made.display());
    assert_eq!(
        canon(made.parent().expect("lab parent")),
        canon(parent),
        "{what}: {}",
        made.display()
    );
}

#[track_caller]
fn named(m: &Maker<'_>, made: &Path) {
    let name = made.file_name().expect("name").to_string_lossy();
    assert!(
        name.starts_with(m.prefix),
        "{name} starts with {}",
        m.prefix
    );
}

/// T-P1.0-217: no `.git` anywhere up the path puts the lab in the candidate's lab folder.
pub fn t217(m: &Maker<'_>) {
    let probe = Scratch::new("217-probe");
    if lab::in_git_tree(&probe.top) {
        println!("SKIPPED: the system temp folder sits in a git work tree");
        return;
    }
    drop(probe);

    let s = Scratch::new("217a");
    let cand = s.dir("target/tmp");
    let (lab_a, _ra) = (m.make)(&cand);
    under(&lab_a, &cand.join(lab::LAB), "(a) existing candidate");
    named(m, &lab_a);
    let (lab_a2, _ra2) = (m.make)(&cand);
    under(&lab_a2, &cand.join(lab::LAB), "(a) second lab");
    assert_ne!(
        canon(&lab_a),
        canon(&lab_a2),
        "two labs never share a folder"
    );

    let s = Scratch::new("217b");
    let cand = s.top.join("target").join("tmp");
    assert!(!cand.exists());
    let (lab_b, _rb) = (m.make)(&cand);
    under(&lab_b, &cand.join(lab::LAB), "(b) missing candidate");

    let s = Scratch::new("217c");
    s.dir("p/.github");
    s.file("p/.gitignore", "x\n");
    s.file("p/.gitattributes", "* text\n");
    s.dir("p/q/.gitx");
    s.file("p/q/x.git", "x\n");
    s.dir("p/q/r/git");
    s.file("p/q/r/target/git", "x\n");
    let cand = s.dir("p/q/r/target/tmp");
    let (lab_c, _rc) = (m.make)(&cand);
    under(&lab_c, &cand.join(lab::LAB), "(c) look-alike names");

    let s = Scratch::new("217d");
    let cand = s.dir("target/tmp");
    let old = s.file(
        &format!("target/tmp/{}/{}old-lab/keep.txt", lab::LAB, m.prefix),
        "old\n",
    );
    let (lab_d, _rd) = (m.make)(&cand);
    under(
        &lab_d,
        &cand.join(lab::LAB),
        "(d) the lab folder already there",
    );
    assert_ne!(canon(&lab_d), canon(old.parent().expect("old lab")));
    assert_eq!(
        std::fs::read_to_string(&old).expect("old lab"),
        "old\n",
        "(d) the old lab is left alone"
    );
}

/// T-P1.0-218: a `.git` entry in the candidate or any parent sends the lab to the system temp folder.
pub fn t218(m: &Maker<'_>) {
    let temp = std::env::temp_dir();
    let expect_system = |s: &Scratch, cand: &Path, what: &str| {
        let before = s.tree();
        let (made, root) = (m.make)(cand);
        under(&made, &temp, what);
        named(m, &made);
        drop(root);
        assert_eq!(
            s.tree(),
            before,
            "{what}: the candidate's tree is unchanged"
        );
    };

    let s = Scratch::new("218a");
    s.dir("target/tmp/.git");
    expect_system(&s, &s.top.join("target/tmp"), "(a) .git in the candidate");

    let s = Scratch::new("218b");
    s.dir("target/.git");
    expect_system(&s, &s.dir("target/tmp"), "(b) .git in the parent");

    let s = Scratch::new("218c");
    s.dir("w/.git");
    expect_system(&s, &s.dir("w/x/y/tmp"), "(c) three levels up");

    let s = Scratch::new("218d");
    s.file("w/.git", "gitdir: C:/elsewhere/.git/worktrees/w\n");
    expect_system(&s, &s.dir("w/target/tmp"), "(d) a gitdir file");

    let s = Scratch::new("218e");
    s.file("w/.git", "");
    expect_system(&s, &s.dir("w/target/tmp"), "(e) an empty .git file");
    let s = Scratch::new("218e2");
    s.file("w/.git", "not a gitdir line\n");
    expect_system(&s, &s.dir("w/target/tmp"), "(e) a .git file of other text");

    let s = Scratch::new("218f");
    s.dir("w/.git");
    expect_system(&s, &s.dir("w/target/tmp"), "(f) an empty .git folder");

    let s = Scratch::new("218g");
    let real = s.dir("real");
    git_init(&real);
    junction(&s.dir("w").join(".git"), &real.join(".git"));
    expect_system(&s, &s.dir("w/target/tmp"), "(g) a .git junction");
    let s = Scratch::new("218g2");
    let gone = s.dir("gone");
    junction(&s.dir("w").join(".git"), &gone);
    std::fs::remove_dir(&gone).expect("dangle");
    expect_system(&s, &s.dir("w/target/tmp"), "(g) a dangling .git junction");
    let s = Scratch::new("218g3");
    let real = s.dir("real");
    git_init(&real);
    if std::os::windows::fs::symlink_dir(real.join(".git"), s.dir("w").join(".git")).is_ok() {
        expect_system(&s, &s.dir("w/target/tmp"), "(g) a .git symlink");
        let s = Scratch::new("218g4");
        std::os::windows::fs::symlink_dir(s.top.join("gone"), s.dir("w").join(".git"))
            .expect("dangling symlink");
        expect_system(&s, &s.dir("w/target/tmp"), "(g) a dangling .git symlink");
    } else {
        println!("SKIPPED: (g) symlinks need Developer Mode");
    }

    let s = Scratch::new("218h");
    s.dir("w/.GIT");
    expect_system(&s, &s.dir("w/target/tmp"), "(h) .GIT");

    let mut s = Scratch::new("218i");
    let cand = s.dir("w/target/tmp");
    let before = s.tree();
    s.deny_listing("w");
    assert!(
        std::fs::read_dir(s.top.join("w")).is_err(),
        "(i) the parent can't be listed"
    );
    let (made, root) = (m.make)(&cand);
    under(&made, &temp, "(i) an unlistable parent");
    drop(root);
    s.allow_listing();
    assert_eq!(s.tree(), before, "(i) the candidate's tree is unchanged");
}

/// The root's own labs go in the folder `lab::base` chose, and that choice holds for the whole process.
pub fn uses_base(m: &Maker<'_>, make_default: &dyn Fn() -> Made) {
    let base = lab::base();
    assert!(std::ptr::eq(base, lab::base()), "chosen once");
    let (made, _r) = make_default();
    under(&made, base, "the root's default lab");
    named(m, &made);
    if canon(base) == canon(&std::env::temp_dir()) {
        return;
    }
    assert_eq!(base.file_name().and_then(|n| n.to_str()), Some(lab::LAB));
    assert!(
        !lab::in_git_tree(base.parent().expect("target tmp")),
        "a target lab only outside a git work tree"
    );
}
