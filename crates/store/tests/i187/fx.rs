//! The I187 fixture builder (I187-A1), shared by the store and agent `i187` targets: checkouts holding every plant, each program plant recording its name in the lab's own marker log.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// An object id no repo holds.
pub const MISSING: &str = "1234567890abcdef1234567890abcdef12345678";

static N: AtomicU32 = AtomicU32::new(0);

/// A plant of I187-A1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plant {
    Ssh,
    Ext,
    File,
    Submodule,
    Textconv,
    Pager,
    Fsmonitor,
    Include,
    AltRefs,
    AltOnly,
    Clean,
    Process,
    Required,
    OddNames,
    Smudge,
    Signature,
    ExtDiff,
    PackHook,
    Hooks,
    SubDiff,
    SubSummary,
}

/// Repo `all`: every plant of A1's first two lists but `include.path`.
pub const ALL: [Plant; 13] = [
    Plant::Ssh,
    Plant::Ext,
    Plant::File,
    Plant::Submodule,
    Plant::Textconv,
    Plant::Pager,
    Plant::Fsmonitor,
    Plant::AltRefs,
    Plant::AltOnly,
    Plant::Clean,
    Plant::Process,
    Plant::Required,
    Plant::OddNames,
];

/// The plants A1 gained from the test questions, added to `all` in `allx`.
pub const MORE: [Plant; 7] = [
    Plant::Smudge,
    Plant::Signature,
    Plant::ExtDiff,
    Plant::PackHook,
    Plant::Hooks,
    Plant::SubDiff,
    Plant::SubSummary,
];

/// The filter drivers whose attributes live where N1 doesn't look, so the content reads of a real flow meet them.
pub const DRIVER_PLANTS: [Plant; 5] = [
    Plant::Clean,
    Plant::Process,
    Plant::Required,
    Plant::OddNames,
    Plant::Smudge,
];

impl Plant {
    /// The names its markers record.
    pub fn markers(self) -> &'static [&'static str] {
        match self {
            Self::Ssh => &["c-ssh"],
            Self::Ext => &["c-ext"],
            Self::File => &["c-uploadpack"],
            Self::Submodule => &["c-sub-ssh", "c-sub-fsmonitor"],
            Self::Textconv => &["textconv"],
            Self::Pager => &["pager-core", "pager-grep"],
            Self::Fsmonitor => &["c-fsmonitor"],
            Self::Include => &["c-include-ssh", "c-include-fsmonitor"],
            Self::AltRefs => &["altrefs"],
            Self::AltOnly => &[],
            Self::Clean => &["clean"],
            Self::Process => &["process"],
            Self::Required => &["clean-req"],
            Self::OddNames => &["clean-mixed", "clean-dot", "clean-eq"],
            Self::Smudge => &["smudge"],
            Self::Signature => &["gpg"],
            Self::ExtDiff => &["extdiff", "extdiff2"],
            Self::PackHook => &["packobjects"],
            Self::Hooks => &["hook-"],
            Self::SubDiff => &["sub-extdiff"],
            Self::SubSummary => &["sub-summary"],
        }
    }

    /// Whether it plants a program.
    pub fn is_program(self) -> bool {
        self != Self::AltOnly
    }
}

/// One built repo.
pub struct Built {
    pub path: PathBuf,
    pub head: String,
    /// The blob held only in the alternate, when planted.
    pub alt_blob: Option<String>,
    /// The commit on `side`, after the base, when a plant made one.
    pub side: Option<String>,
}

/// One lab: a folder for repos, the marker log and an empty global config.
pub struct Fx {
    pub base: PathBuf,
    pub git: PathBuf,
    pub hits: PathBuf,
    pub global: PathBuf,
    sh: PathBuf,
}

impl Fx {
    pub fn new(parent: &Path, label: &str, git: &Path) -> Self {
        let n = N.fetch_add(1, Ordering::Relaxed);
        let base = parent.join(format!("i187-{label}-{}-{n}", std::process::id()));
        if base.exists() {
            let _ = std::fs::remove_dir_all(&base);
        }
        std::fs::create_dir_all(base.join("markers")).expect("lab folder");
        let global = base.join("global.gitconfig");
        std::fs::write(&global, "").expect("global config");
        let sh = git
            .ancestors()
            .map(|a| a.join("usr").join("bin").join("sh.exe"))
            .find(|p| p.is_file())
            .expect("Git for Windows' sh.exe beside git");
        Self {
            hits: base.join("markers").join("hits.log"),
            base,
            git: git.to_path_buf(),
            global,
            sh,
        }
    }

    /// git for fixtures: no inherited `GIT_*`, no system config, the lab's global config, a fixed identity.
    pub fn cmd(&self, dir: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.git);
        clear_git_env(&mut cmd);
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", &self.global)
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.test")
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .current_dir(&self.base)
            .arg("-C")
            .arg(dir)
            .args(args);
        cmd
    }

    pub fn out(&self, dir: &Path, args: &[&str]) -> Output {
        self.cmd(dir, args).output().expect("run git")
    }

    pub fn hg(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.out(dir, args);
        assert!(
            out.status.success(),
            "git {args:?} in {}: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    pub fn hg_in(&self, dir: &Path, args: &[&str], input: &[u8]) -> String {
        use std::io::Write as _;
        let mut child = self
            .cmd(dir, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn git");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input)
            .expect("write stdin");
        let out = child.wait_with_output().expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn set(&self, dir: &Path, pairs: &[(&str, &str)]) {
        for (k, v) in pairs {
            self.hg(dir, &["config", k, v]);
        }
    }

    fn log_path(&self) -> String {
        self.hits.display().to_string().replace('\\', "/")
    }

    /// A shell command that records `name` and fails.
    pub fn mark(&self, name: &str) -> String {
        format!("echo {name} >> '{}'; exit 1", self.log_path())
    }

    /// A shell command that records `name` and passes its input through.
    pub fn pass(&self, name: &str) -> String {
        format!("echo {name} >> '{}'; cat", self.log_path())
    }

    /// A hook script that records `name`.
    pub fn hook(&self, name: &str) -> String {
        format!("#!/bin/sh\necho {name} >> '{}'\n", self.log_path())
    }

    /// Every name recorded so far.
    pub fn hits(&self) -> Vec<String> {
        std::fs::read_to_string(&self.hits)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect()
    }

    pub fn clear(&self) {
        let _ = std::fs::remove_file(&self.hits);
    }

    /// Fails naming every recorded marker.
    pub fn assert_none(&self, what: &str) {
        let hits = self.hits();
        assert!(
            hits.is_empty(),
            "{what}: a configured program ran: {hits:?}"
        );
    }

    /// The bare upstream every plant points at, with one commit.
    pub fn upstream(&self) -> PathBuf {
        let up = self.base.join("upstream.git");
        if !up.exists() {
            let seed = self.base.join("upstream-seed");
            std::fs::create_dir_all(&seed).expect("seed");
            self.hg(&seed, &["init", "-q", "-b", "main"]);
            write(&seed.join("up.txt"), "upstream\n");
            self.hg(&seed, &["add", "-A"]);
            self.hg(&seed, &["commit", "-q", "-m", "up"]);
            self.hg(
                &self.base,
                &["clone", "-q", "--bare", &slash(&seed), &slash(&up)],
            );
            self.hg(&up, &["config", "uploadpack.allowFilter", "true"]);
        }
        up
    }

    /// CLEAN: `main` with two commits, `origin/main` at HEAD, the upstream as `origin`.
    pub fn clean(&self, name: &str) -> Built {
        let path = self.base.join(name);
        std::fs::create_dir_all(&path).expect("repo");
        self.hg(&path, &["init", "-q", "-b", "main"]);
        self.set(
            &path,
            &[("core.autocrlf", "false"), ("core.symlinks", "false")],
        );
        write(&path.join("src/lib.rs"), "pub fn alpha() -> u32 { 1 }\n");
        write(&path.join("README.md"), "readme\n");
        write(&path.join("notes.txt"), "notes\n");
        for f in ["x.mc", "x.ab", "x.eq", "x.sm"] {
            write(&path.join(f), "base\n");
        }
        self.hg(&path, &["add", "-A"]);
        self.hg(&path, &["commit", "-q", "-m", "one"]);
        append(&path.join("src/lib.rs"), "pub fn beta() -> u32 { 2 }\n");
        self.hg(&path, &["commit", "-q", "-am", "two"]);
        let head = self.hg(&path, &["rev-parse", "HEAD"]);
        self.hg(&path, &["update-ref", "refs/remotes/origin/main", &head]);
        self.hg(
            &path,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );
        let up = slash(&self.upstream());
        self.set(
            &path,
            &[
                ("remote.origin.url", up.as_str()),
                ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ],
        );
        Built {
            path,
            head,
            alt_blob: None,
            side: None,
        }
    }

    /// CLEAN with `plants`; work-tree and commit work first, config last, then the marker log cleared.
    pub fn build(&self, name: &str, plants: &[Plant]) -> Built {
        let mut b = self.clean(name);
        self.plant(&mut b, name, plants);
        Self::modify_filtered(&b.path, plants);
        self.clear();
        b
    }

    /// Adds `plants` to a built repo: work-tree and commit work first, config last; leaves the log as it is.
    pub fn plant(&self, b: &mut Built, name: &str, plants: &[Plant]) {
        let has = |p: Plant| plants.contains(&p);
        let r = b.path.clone();
        let mut attrs = String::new();
        if has(Plant::Textconv) || has(Plant::ExtDiff) {
            attrs.push_str("*.rs diff=hostile\n");
        }
        if has(Plant::Clean) {
            attrs.push_str("*.rs filter=hostile\n");
        }
        if has(Plant::Process) {
            attrs.push_str("*.md filter=proc\n");
        }
        if has(Plant::Required) {
            attrs.push_str("*.txt filter=req\n");
        }
        if has(Plant::OddNames) {
            attrs.push_str("*.mc filter=MixedCase\n*.ab filter=a.b\n*.eq filter=a=b\n");
        }
        if has(Plant::Smudge) {
            attrs.push_str("*.sm filter=sm\n");
        }
        if !attrs.is_empty() {
            write(&r.join(".gitattributes"), &attrs);
            self.hg(&r, &["add", ".gitattributes"]);
            self.hg(&r, &["commit", "-q", "-m", "attributes"]);
        }
        if has(Plant::Submodule) {
            self.plant_submodule(&r);
        }
        if has(Plant::SubDiff) || has(Plant::SubSummary) {
            b.side = Some(self.plant_subd(&r));
        }
        if has(Plant::Signature) {
            self.plant_signed(&r);
        }
        b.head = self.hg(&r, &["rev-parse", "HEAD"]);
        let mut partial_set = false;
        let mut promisor = |remote: &str, url: &str, extra: &[(&str, &str)]| {
            if !partial_set {
                self.set(
                    &r,
                    &[
                        ("core.repositoryformatversion", "1"),
                        ("extensions.partialClone", remote),
                    ],
                );
                partial_set = true;
            }
            let url_key = format!("remote.{remote}.url");
            let p_key = format!("remote.{remote}.promisor");
            let f_key = format!("remote.{remote}.partialclonefilter");
            self.set(
                &r,
                &[
                    (url_key.as_str(), url),
                    (p_key.as_str(), "true"),
                    (f_key.as_str(), "blob:none"),
                ],
            );
            self.set(&r, extra);
            write(
                &r.join(".git/refs/heads").join(format!("ghost-{remote}")),
                &format!("{MISSING}\n"),
            );
        };
        if has(Plant::Ssh) {
            let m = self.mark("c-ssh");
            promisor(
                "pssh",
                "ssh://example.invalid/r.git",
                &[("core.sshCommand", m.as_str())],
            );
        }
        if has(Plant::Ext) {
            let url = format!(
                "ext::{} -c echo% c-ext% >>% {}",
                slash(&self.sh).replace(' ', "% "),
                self.log_path()
            );
            promisor("pext", &url, &[("protocol.ext.allow", "always")]);
        }
        if has(Plant::File) {
            let url = format!("file:///{}", slash(&self.upstream()));
            let m = self.mark("c-uploadpack");
            promisor("pfile", &url, &[("remote.pfile.uploadpack", m.as_str())]);
        }
        if has(Plant::Textconv) {
            self.set(&r, &[("diff.hostile.textconv", &self.pass("textconv"))]);
        }
        if has(Plant::Pager) {
            self.set(
                &r,
                &[
                    ("core.pager", &self.pass("pager-core")),
                    ("pager.grep", &self.pass("pager-grep")),
                ],
            );
        }
        if has(Plant::Fsmonitor) {
            self.set(&r, &[("core.fsmonitor", &self.mark("c-fsmonitor"))]);
        }
        if has(Plant::Include) {
            self.plant_include(&r, name);
        }
        if has(Plant::AltRefs) || has(Plant::AltOnly) {
            let objects = slash(&self.upstream().join("objects"));
            write(
                &r.join(".git/objects/info/alternates"),
                &format!("{objects}\n"),
            );
        }
        if has(Plant::AltRefs) {
            self.set(
                &r,
                &[(
                    "core.alternateRefsCommand",
                    &format!("echo altrefs >> '{}'", self.log_path()),
                )],
            );
        }
        if has(Plant::AltOnly) {
            let up = self.upstream();
            b.alt_blob = Some(self.hg_in(
                &up,
                &["hash-object", "-w", "--stdin"],
                format!("only in alternate {name}\n").as_bytes(),
            ));
        }
        self.plant_drivers(&r, plants);
        if has(Plant::ExtDiff) {
            self.set(
                &r,
                &[
                    ("diff.hostile.command", &self.mark("extdiff")),
                    ("diff.external", &self.mark("extdiff2")),
                ],
            );
        }
        if has(Plant::PackHook) {
            self.set(
                &r,
                &[("uploadpack.packObjectsHook", &self.mark("packobjects"))],
            );
        }
        if has(Plant::SubDiff) {
            self.set(&r, &[("diff.submodule", "diff")]);
        }
        if has(Plant::SubSummary) {
            self.set(&r, &[("status.submoduleSummary", "true")]);
        }
        if has(Plant::Hooks) {
            for folder in [".git/hooks", ".git/hooks2"] {
                for name in HOOKS {
                    write(
                        &r.join(folder).join(name),
                        &self.hook(&format!("hook-{name}")),
                    );
                }
            }
            self.set(&r, &[("core.hooksPath", ".git/hooks2")]);
        }
    }

    /// Driver plants whose attributes sit in an ignored, untracked `x/.gitattributes`, which git honours and the `filters` check doesn't read; their files are committed, then changed.
    pub fn hidden_drivers(&self, r: &Path, drivers: &[(&str, &str)]) {
        for (name, ext) in drivers {
            write(&r.join("x").join(format!("{name}.{ext}")), "base\n");
        }
        self.hg(r, &["add", "x"]);
        self.hg(r, &["commit", "-q", "-m", "x files"]);
        let mut attrs = String::new();
        for (name, ext) in drivers {
            let _ = writeln!(attrs, "*.{ext} filter={name}");
        }
        write(&r.join("x/.gitattributes"), &attrs);
        append(&r.join(".git/info/exclude"), "x/.gitattributes\n");
        for (name, ext) in drivers {
            append(&r.join("x").join(format!("{name}.{ext}")), "more\n");
        }
    }

    /// `n` clean drivers, `d0` to `d<n-1>`, written straight into the repo's config.
    pub fn many_drivers(&self, r: &Path, n: usize) {
        let mut text = String::new();
        for i in 0..n {
            let _ = write!(
                text,
                "[filter \"d{i}\"]\n\tclean = \"{}\"\n",
                self.pass(&format!("d{i}"))
            );
        }
        append(&r.join(".git/config"), &text);
    }

    /// The filter drivers among `plants`, set in `dir`'s config.
    pub fn plant_drivers(&self, r: &Path, plants: &[Plant]) {
        let has = |p: Plant| plants.contains(&p);
        if has(Plant::Clean) {
            self.set(
                r,
                &[
                    ("filter.hostile.clean", &self.pass("clean")),
                    ("filter.hostile.smudge", "cat"),
                ],
            );
        }
        if has(Plant::Process) {
            self.set(
                r,
                &[(
                    "filter.proc.process",
                    &format!("echo process >> '{}'", self.log_path()),
                )],
            );
        }
        if has(Plant::Required) {
            self.set(
                r,
                &[
                    ("filter.req.clean", &self.pass("clean-req")),
                    ("filter.req.required", "true"),
                ],
            );
        }
        if has(Plant::OddNames) {
            self.set(
                r,
                &[
                    ("filter.MixedCase.clean", &self.pass("clean-mixed")),
                    ("filter.a.b.clean", &self.pass("clean-dot")),
                    ("filter.a=b.clean", &self.pass("clean-eq")),
                ],
            );
        }
        if has(Plant::Smudge) {
            self.set(r, &[("filter.sm.smudge", &self.pass("smudge"))]);
        }
    }

    /// Gives every filtered file an uncommitted change, so a content read must read it.
    pub fn modify_filtered(r: &Path, plants: &[Plant]) {
        let has = |p: Plant| plants.contains(&p);
        if has(Plant::Clean) || has(Plant::Textconv) || has(Plant::ExtDiff) {
            append(&r.join("src/lib.rs"), "pub fn gamma() -> u32 { 3 }\n");
        }
        if has(Plant::Process) {
            append(&r.join("README.md"), "more\n");
        }
        if has(Plant::Required) {
            append(&r.join("notes.txt"), "more\n");
        }
        if has(Plant::OddNames) {
            for f in ["x.mc", "x.ab", "x.eq"] {
                append(&r.join(f), "more\n");
            }
        }
        if has(Plant::Smudge) {
            append(&r.join("x.sm"), "more\n");
        }
    }

    fn plant_submodule(&self, r: &Path) {
        let sub = r.join("sub");
        std::fs::create_dir_all(&sub).expect("sub");
        self.hg(&sub, &["init", "-q", "-b", "main"]);
        write(&sub.join("s.rs"), "pub fn alpha_sub() {}\n");
        self.hg(&sub, &["add", "-A"]);
        self.hg(&sub, &["commit", "-q", "-m", "s"]);
        write(
            &r.join(".gitmodules"),
            "[submodule \"sub\"]\n\tpath = sub\n\turl = ./sub\n",
        );
        self.hg(r, &["add", ".gitmodules"]);
        self.hg(
            r,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{MISSING},sub"),
            ],
        );
        self.hg(r, &["commit", "-q", "-m", "sub"]);
        self.set(
            &sub,
            &[
                ("core.repositoryformatversion", "1"),
                ("extensions.partialClone", "origin"),
                ("remote.origin.url", "ssh://example.invalid/sub.git"),
                ("remote.origin.promisor", "true"),
                ("core.sshCommand", &self.mark("c-sub-ssh")),
                ("core.fsmonitor", &self.mark("c-sub-fsmonitor")),
            ],
        );
        self.set(
            r,
            &[
                ("submodule.sub.url", "./sub"),
                ("submodule.sub.active", "true"),
                ("submodule.recurse", "true"),
            ],
        );
    }

    fn plant_subd(&self, r: &Path) -> String {
        let sub = r.join("subd");
        std::fs::create_dir_all(&sub).expect("subd");
        self.hg(&sub, &["init", "-q", "-b", "main"]);
        write(&sub.join("d.rs"), "one\n");
        self.hg(&sub, &["add", "-A"]);
        self.hg(&sub, &["commit", "-q", "-m", "d1"]);
        let first = self.hg(&sub, &["rev-parse", "HEAD"]);
        write(&sub.join("d.rs"), "two\n");
        self.hg(&sub, &["commit", "-q", "-am", "d2"]);
        let second = self.hg(&sub, &["rev-parse", "HEAD"]);
        write(
            &r.join(".gitmodules"),
            &format!(
                "{}[submodule \"subd\"]\n\tpath = subd\n\turl = ./subd\n",
                std::fs::read_to_string(r.join(".gitmodules")).unwrap_or_default()
            ),
        );
        self.hg(r, &["add", ".gitmodules"]);
        self.hg(
            r,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{first},subd"),
            ],
        );
        self.hg(r, &["commit", "-q", "-m", "subd"]);
        let main_tip = self.hg(r, &["rev-parse", "HEAD"]);
        self.hg(
            r,
            &[
                "update-index",
                "--cacheinfo",
                &format!("160000,{second},subd"),
            ],
        );
        let tree = self.hg(r, &["write-tree"]);
        let side = self.hg(
            r,
            &["commit-tree", &tree, "-p", &main_tip, "-m", "subd moves"],
        );
        self.hg(r, &["update-ref", "refs/heads/side", &side]);
        self.hg(
            r,
            &[
                "update-index",
                "--cacheinfo",
                &format!("160000,{first},subd"),
            ],
        );
        self.set(
            r,
            &[
                ("submodule.subd.url", "./subd"),
                ("submodule.subd.active", "true"),
            ],
        );
        self.set(
            &sub,
            &[
                ("diff.external", &self.mark("sub-extdiff")),
                ("core.fsmonitor", &self.mark("sub-summary")),
                ("core.pager", &self.pass("sub-summary")),
            ],
        );
        side
    }

    fn plant_signed(&self, r: &Path) {
        let head = self.hg(r, &["rev-parse", "HEAD"]);
        let tree = self.hg(r, &["rev-parse", "HEAD^{tree}"]);
        let text = format!(
            "tree {tree}\nparent {head}\nauthor Fixture <fixture@example.test> 1767225600 +0000\ncommitter Fixture <fixture@example.test> 1767225600 +0000\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n iQEzBAABCAAdFiEE\n -----END PGP SIGNATURE-----\n\nsigned\n"
        );
        let id = self.hg_in(
            r,
            &["hash-object", "-t", "commit", "-w", "--stdin"],
            text.as_bytes(),
        );
        self.hg(r, &["update-ref", "refs/heads/side-sig", &id]);
        let program = self.base.join("gpg-program");
        write(&program, &format!("{}exit 1\n", self.hook("gpg")));
        self.set(
            r,
            &[
                ("log.showSignature", "true"),
                ("gpg.program", &slash(&program)),
            ],
        );
    }

    fn plant_include(&self, r: &Path, name: &str) {
        let inc = self.base.join(format!("included-{name}.gitconfig"));
        write(&inc, "");
        let file = inc.display().to_string();
        for (k, v) in [
            ("core.repositoryformatversion", "1".to_owned()),
            ("core.sshCommand", self.mark("c-include-ssh")),
            ("core.fsmonitor", self.mark("c-include-fsmonitor")),
            ("extensions.partialClone", "inc".to_owned()),
            ("remote.inc.url", "ssh://example.invalid/inc.git".to_owned()),
            ("remote.inc.promisor", "true".to_owned()),
        ] {
            self.hg(&self.base, &["config", "--file", &file, k, &v]);
        }
        self.set(r, &[("include.path", &slash(&inc))]);
        write(
            &r.join(".git/refs/heads/ghost-inc"),
            &format!("{MISSING}\n"),
        );
    }

    /// The filter driver names `dir`'s config defines, as git prints them.
    pub fn driver_names(&self, dir: &Path) -> Vec<String> {
        let out = self.out(dir, &["config", "-z", "--get-regexp", r"^filter\."]);
        let mut names: Vec<String> = Vec::new();
        for entry in String::from_utf8_lossy(&out.stdout).split('\0') {
            let key = entry.split('\n').next().unwrap_or("");
            let Some((name, field)) = key.strip_prefix("filter.").and_then(|k| k.rsplit_once('.'))
            else {
                continue;
            };
            if matches!(field, "clean" | "smudge" | "process") && !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
        }
        names
    }
}

/// Every hook name a planted marker covers.
pub const HOOKS: [&str; 13] = [
    "pre-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "post-checkout",
    "post-merge",
    "post-rewrite",
    "reference-transaction",
    "post-index-change",
    "pre-auto-gc",
    "pre-push",
    "push-to-checkout",
    "fsmonitor-watchman",
];

/// Removes every inherited `GIT_*` variable from `cmd`.
pub fn clear_git_env(cmd: &mut Command) {
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
}

/// A path with forward slashes, as git's config and URLs take it.
pub fn slash(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

pub fn write(p: &Path, text: &str) {
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(p, text).expect("write");
}

pub fn append(p: &Path, text: &str) {
    let mut s = std::fs::read_to_string(p).unwrap_or_default();
    s.push_str(text);
    write(p, &s);
}
