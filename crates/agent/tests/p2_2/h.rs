//! The P2.2 library harness: hermetic fixture repos (R1 and the user's state U), a temp svapna home and clone root, the workspace operations, SNAP and the spy git.

use std::collections::BTreeMap;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::time::SystemTime;

use serde_json::Value;
use svapna_agent::CancelToken;
use svapna_agent::workspace::{
    self, CommitResult, DiscardResult, Prepared, WorkspaceEnv, WorkspaceError,
};
use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, GitLocatorInputs, ProjectId, Store, WorkspaceRecord, locate_git};

use crate::fixture::Root;

/// The fixture project every chat belongs to.
const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

/// The real git.
pub fn git_exe() -> PathBuf {
    locate_git(&GitLocatorInputs::from_system())
        .expect("git is installed (P2.2 tests need real git)")
}

/// A lab: a checkout, a svapna home, a clone root, a victim folder and a marker folder, all under one temp root.
pub struct Lab {
    pub root: Root,
    pub repo: PathBuf,
    pub home: PathBuf,
    pub svwt: PathBuf,
    pub victim: PathBuf,
    pub markers: PathBuf,
    pub excludes: PathBuf,
    pub store: Store,
    pub env: WorkspaceEnv,
}

impl Lab {
    pub fn new(label: &str) -> Self {
        let root = Root::new(&format!("p22-{label}"));
        let base = root.path.clone();
        let repo = base.join("repo");
        let home = base.join("home");
        let svwt = base.join("svwt");
        let victim = base.join("victim");
        let markers = base.join("markers");
        for d in [&repo, &home, &victim, &markers, &base.join("fixture-home")] {
            std::fs::create_dir_all(d).expect("lab folder");
        }
        std::fs::write(
            base.join("fixture.gitconfig"),
            "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Fixture\n\temail = fixture@example.test\n",
        )
        .expect("fixture config");
        let excludes = base.join("global-ignore");
        std::fs::write(&excludes, "*.swp\n").expect("global excludes");
        std::fs::write(victim.join("v.txt"), "victim\n").expect("victim");
        std::fs::create_dir_all(victim.join(".ssh")).expect("victim ssh");
        std::fs::write(victim.join(".ssh").join("id_rsa"), "PRIVATE-KEY-3c9e\n").expect("key");
        let ro = victim.join("ro.txt");
        std::fs::write(&ro, "read only\n").expect("ro");
        let mut perms = std::fs::metadata(&ro).expect("ro meta").permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&ro, perms).expect("ro attr");
        let store = Store::open(&home);
        let env = WorkspaceEnv {
            git: Some(git_exe()),
            home: home.clone(),
            clones_root: svwt.clone(),
            global_excludes: Some(excludes.clone()),
        };
        Self {
            root,
            repo,
            home,
            svwt,
            victim,
            markers,
            excludes,
            store,
            env,
        }
    }

    pub fn base(&self) -> &Path {
        &self.root.path
    }

    /// The test's own git in `dir`, hermetic; asserts success and returns stdout trimmed.
    pub fn hg(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.hg_out(dir, args);
        assert!(
            out.status.success(),
            "git {args:?} in {}: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// As [`Lab::hg`], stdout untrimmed (a diff keeps its trailing whitespace).
    pub fn hg_raw(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.hg_out(dir, args);
        assert!(
            out.status.success(),
            "git {args:?} in {}: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// As [`Lab::hg`], whatever the exit code.
    pub fn hg_out(&self, dir: &Path, args: &[&str]) -> Output {
        self.hg_cmd(dir, args).output().expect("run git")
    }

    pub fn hg_cmd(&self, dir: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(git_exe());
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                cmd.env_remove(k);
            }
        }
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.base().join("fixture.gitconfig"))
            .env("HOME", self.base().join("fixture-home"))
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.test")
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .env("LC_ALL", "C")
            .arg("-C")
            .arg(dir)
            .args(args);
        cmd
    }

    /// Writes a file under the checkout.
    pub fn put(&self, rel: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        put(&self.repo, rel, bytes)
    }

    /// A marker hook script that appends its name to the markers log.
    pub fn marker_script(&self, name: &str) -> String {
        format!(
            "#!/bin/sh\necho {name} >> '{}'\n",
            self.hits().display().to_string().replace('\\', "/")
        )
    }

    pub fn hits(&self) -> PathBuf {
        self.markers.join("hits.log")
    }

    /// No planted program ran.
    pub fn no_marker(&self) {
        assert!(
            !self.hits().exists(),
            "a planted program ran: {}",
            std::fs::read_to_string(self.hits()).unwrap_or_default()
        );
    }

    /// A new chat in the store, on the checkout.
    pub fn chat(&self) -> ChatId {
        self.chat_on(&self.repo)
    }

    pub fn chat_on(&self, folder: &Path) -> ChatId {
        let project = ProjectId::parse(PROJECT).expect("project id");
        self.store
            .create_chat(&project, &folder.display().to_string())
            .expect("create chat")
            .chat_id
    }

    /// Prepares a chat's workspace and returns the record.
    pub fn prepare(&self, chat: &ChatId, folder: &Path) -> WorkspaceRecord {
        match workspace::prepare(
            &self.env,
            &self.store,
            chat,
            folder,
            0,
            &CancelToken::new(),
            &mut |_| {},
        ) {
            Prepared::Done(r) => *r,
            Prepared::Cancelled => panic!("prepare was cancelled"),
        }
    }

    /// A chat on the checkout with a ready clone; returns the chat, record and clone root.
    pub fn ready(&self) -> (ChatId, WorkspaceRecord, PathBuf) {
        let chat = self.chat();
        let rec = self.prepare(&chat, &self.repo);
        assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
        let clone = PathBuf::from(rec.path.clone().expect("clone path"));
        (chat, rec, clone)
    }

    pub fn commit(
        &self,
        chat: &ChatId,
        start: Option<&str>,
        message: &str,
    ) -> Result<CommitResult, WorkspaceError> {
        workspace::commit_task(&self.env, &self.store, chat, start, TASK, message, None)
    }

    pub fn discard(
        &self,
        chat: &ChatId,
        start: Option<&str>,
    ) -> Result<DiscardResult, WorkspaceError> {
        workspace::discard_task(&self.env, &self.store, chat, start, None)
    }

    pub fn record(&self, chat: &ChatId) -> WorkspaceRecord {
        self.store
            .read_workspace(chat)
            .expect("read workspace")
            .expect("a workspace record")
    }

    /// Records a closed task (B2), as P2.5 writes it.
    pub fn record_task(
        &self,
        chat: &ChatId,
        task: &str,
        start: Option<&str>,
        result: &CommitResult,
    ) {
        let open = serde_json::json!({ "type": "task", "taskId": task, "startCommit": start });
        self.store
            .append_task(chat, open.as_object().expect("object"))
            .expect("append task");
        let done = serde_json::json!({
            "type": "finished",
            "taskId": task,
            "startCommit": start,
            "commit": result.commit,
            "patchId": result.patch_id,
        });
        self.store
            .append_task(chat, done.as_object().expect("object"))
            .expect("append task");
    }

    /// Records an open task's start commit (B2).
    pub fn open_task(&self, chat: &ChatId, task: &str, start: Option<&str>) {
        let open = serde_json::json!({ "type": "task", "taskId": task, "startCommit": start });
        self.store
            .append_task(chat, open.as_object().expect("object"))
            .expect("append task");
    }

    /// A copy of the spy git in its own folder, logging to `spy.jsonl` there.
    pub fn spy(&self, extra: &Value) -> Spy {
        let dir = self
            .base()
            .join(format!("spy-{}", crate::fixture::unique()));
        std::fs::create_dir_all(&dir).expect("spy dir");
        let exe = dir.join("git.exe");
        std::fs::copy(spy_exe(), &exe).expect("copy the spy");
        let mut config = serde_json::json!({
            "git": git_exe().display().to_string(),
            "log": dir.join("spy.jsonl").display().to_string(),
        });
        if let (Some(c), Some(e)) = (config.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                c.insert(k.clone(), v.clone());
            }
        }
        std::fs::write(dir.join("spy.json"), config.to_string()).expect("spy config");
        Spy { dir, exe }
    }

    /// The lab's env with git replaced.
    pub fn env_with_git(&self, git: Option<PathBuf>) -> WorkspaceEnv {
        WorkspaceEnv {
            git,
            ..self.env.clone()
        }
    }
}

/// The task id used by the commit helpers.
pub const TASK: &str = "0193a1b2-0000-7000-8000-00000000aaaa";

/// The spy git's copy.
pub struct Spy {
    pub dir: PathBuf,
    pub exe: PathBuf,
}

impl Spy {
    /// Every recorded call.
    pub fn calls(&self) -> Vec<Value> {
        std::fs::read_to_string(self.dir.join("spy.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("the spy's log: {e}: {l}")))
            .collect()
    }

    pub fn set(&self, extra: &Value) {
        let path = self.dir.join("spy.json");
        let mut config: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("spy config")).expect("json");
        if let (Some(c), Some(e)) = (config.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                c.insert(k.clone(), v.clone());
            }
        }
        std::fs::write(path, config.to_string()).expect("spy config");
    }
}

fn spy_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(4) {
        find_spy(root, 3, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("git_spy test binary not found; run `cargo test -p svapna-agent --test git_spy`")
}

fn find_spy(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if depth > 0 {
                find_spy(&p, depth - 1, best);
            }
        } else if name.starts_with("git_spy-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

/// Writes a file under `dir`, making folders.
pub fn put(dir: &Path, rel: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
    let p = dir.join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(&p, bytes).expect("write");
    p
}

/// Reads a file, panicking with its path.
pub fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `line 1` .. `line n`, LF.
pub fn lines(n: usize) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for i in 1..=n {
        let _ = writeln!(s, "line {i}");
    }
    s
}

/// The unique blobs that only other refs of R1 reach (W3, A2).
pub const UNIQUE: [&str; 4] = [
    "OTHER-ONLY-7f3a\n",
    "STASH-ONLY-91bd\n",
    "REMOTE-ONLY-55aa\n",
    "REFLOG-ONLY-0c1e\n",
];

/// Commit ids of R1.
#[derive(Clone)]
pub struct R1 {
    pub c1: String,
    pub c2: String,
    pub c3: String,
}

/// R1 built once per test binary, then written into each lab's checkout.
static R1_TEMPLATE: OnceLock<(Template, R1)> = OnceLock::new();

impl Lab {
    /// R1 in the checkout: c1, c2, c3 on main plus refs and objects only other refs reach.
    pub fn r1(&self) -> R1 {
        let (template, ids) = R1_TEMPLATE.get_or_init(|| {
            let lab = Lab::new("r1-template");
            let ids = lab.build_r1();
            (Template::capture(&lab.repo), ids)
        });
        self.write_template(template);
        ids.clone()
    }

    /// Writes a template into the empty checkout: `git init` (which hides `.git`), the template's files over it, then a fresh index stat.
    pub fn write_template(&self, template: &Template) {
        self.hg(&self.repo, &["init", "-q"]);
        template.write_into(&self.repo);
        self.hg(&self.repo, &["update-index", "-q", "--refresh"]);
    }

    fn build_r1(&self) -> R1 {
        let r = &self.repo;
        self.hg(r, &["init", "-q"]);
        for (k, v) in [
            ("core.autocrlf", "false"),
            ("core.symlinks", "false"),
            ("user.name", "Paril Test"),
            ("user.email", "paril@example.test"),
        ] {
            self.hg(r, &["config", k, v]);
        }
        self.put("README.md", "# readme\n");
        self.put("src/a.txt", lines(20));
        let blob: Vec<u8> = (0..4096_u32)
            .map(|i| u8::try_from((i * 7919 + 13) % 256).unwrap_or(0))
            .collect();
        self.put("bin/blob.bin", blob);
        self.put("run.sh", "#!/bin/sh\necho run\n");
        self.put("old.txt", "old\n");
        self.put("gone.txt", "gone\n");
        self.put("docs/notes.md", "notes\n");
        self.put(".gitignore", "build/\n*.log\nnode_modules/\ncache/\n");
        self.put("link", "src/a.txt");
        self.hg(r, &["add", "-A"]);
        self.hg(r, &["update-index", "--chmod=+x", "run.sh"]);
        let link_blob = self.hg_stdin(r, &["hash-object", "-w", "--stdin"], b"src/a.txt");
        self.hg(
            r,
            &[
                "update-index",
                "--cacheinfo",
                &format!("120000,{link_blob},link"),
            ],
        );
        self.hg(r, &["commit", "-q", "-m", "c1"]);
        let c1 = self.hg(r, &["rev-parse", "HEAD"]);
        self.hg(r, &["tag", "-a", "v1", "-m", "v1"]);
        let mut a = lines(20);
        a = a.replacen("line 2\n", "line 2 changed\n", 1);
        self.put("src/a.txt", &a);
        self.hg(r, &["commit", "-q", "-am", "c2"]);
        let c2 = self.hg(r, &["rev-parse", "HEAD"]);
        self.hg(r, &["branch", "other"]);
        self.put("f.txt", lines(40));
        self.put("g.txt", "g\n");
        self.hg(r, &["add", "f.txt", "g.txt"]);
        self.hg(r, &["commit", "-q", "-m", "c3"]);
        let c3 = self.hg(r, &["rev-parse", "HEAD"]);
        self.hg(r, &["notes", "add", "-m", "a note", &c2]);
        self.hg(r, &["checkout", "-q", "other"]);
        self.put("other-only.txt", UNIQUE[0]);
        self.hg(r, &["add", "other-only.txt"]);
        self.hg(r, &["commit", "-q", "-m", "o1"]);
        self.hg(r, &["tag", "vx"]);
        self.hg(r, &["checkout", "-q", "main"]);
        self.put("stash.txt", UNIQUE[1]);
        self.hg(r, &["add", "stash.txt"]);
        self.hg(r, &["stash", "-q"]);
        self.hg(r, &["stash", "drop", "-q"]);
        let remote_blob = self.hg_stdin(r, &["hash-object", "-w", "--stdin"], UNIQUE[2].as_bytes());
        let tree = self.hg_stdin(
            r,
            &["mktree"],
            format!("100644 blob {remote_blob}\tremote-only.txt\n").as_bytes(),
        );
        let remote = self.hg(r, &["commit-tree", &tree, "-p", &c3, "-m", "remote"]);
        self.hg(r, &["update-ref", "refs/remotes/origin/feature", &remote]);
        self.put("reflog.txt", UNIQUE[3]);
        self.hg(r, &["add", "reflog.txt"]);
        self.hg(r, &["commit", "-q", "-m", "reflog only"]);
        self.hg(r, &["reset", "-q", "--hard", "HEAD~1"]);
        put(
            &self.repo.join(".git").join("info"),
            "exclude",
            "local-only/\n",
        );
        R1 { c1, c2, c3 }
    }

    /// Marker scripts for every hook name in the checkout's own `.git/hooks` (A1); call after the fixture's own git work.
    pub fn plant_checkout_hooks(&self) {
        let hooks = self.repo.join(".git").join("hooks");
        for name in HOOKS {
            put(
                &hooks,
                name,
                self.marker_script(&format!("checkout-{name}")),
            );
        }
    }

    /// git with bytes on stdin.
    pub fn hg_stdin(&self, dir: &Path, args: &[&str], input: &[u8]) -> String {
        use std::io::Write as _;
        let mut child = self
            .hg_cmd(dir, args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn git");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input)
            .expect("stdin write");
        let out = child.wait_with_output().expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// The user's working state U on R1 (C1); returns the six copied files' total bytes.
    pub fn u(&self) -> u64 {
        let r = &self.repo;
        let mut a = lines(20).replacen("line 2\n", "line 2 changed\n", 1);
        a = a.replacen("line 3\n", "line 3 by the user\n", 1);
        self.put("src/a.txt", &a);
        self.put("README.md", "# readme, staged\n");
        self.hg(r, &["add", "README.md"]);
        self.put("new/added.txt", "added\n");
        self.hg(r, &["add", "new/added.txt"]);
        self.hg(r, &["mv", "old.txt", "renamed.txt"]);
        std::fs::remove_file(r.join("gone.txt")).expect("delete gone.txt");
        self.put("untracked.txt", "untracked\n");
        self.put("newdir/x.txt", "x\n");
        self.put("newdir/build/out.o", "ignored\n");
        self.put("debug.log", "ignored\n");
        self.put("local-only/a", "ignored\n");
        self.put("edit.swp", "ignored\n");
        self.put(".env.local", "SECRET=1\n");
        [
            "src/a.txt",
            "README.md",
            "new/added.txt",
            "renamed.txt",
            "untracked.txt",
            "newdir/x.txt",
        ]
        .iter()
        .map(|p| std::fs::metadata(r.join(p)).expect("u file").len())
        .sum()
    }

    /// `git ls-tree -r` of a commit in `dir`: path to (mode, blob).
    pub fn tree(&self, dir: &Path, commit: &str) -> BTreeMap<String, (String, String)> {
        let out = self.hg(dir, &["ls-tree", "-r", "-z", "--full-tree", commit]);
        out.split('\0')
            .filter(|e| !e.is_empty())
            .filter_map(|e| {
                let (meta, path) = e.split_once('\t')?;
                let mut parts = meta.split(' ');
                let mode = parts.next()?.to_owned();
                let _ = parts.next();
                let blob = parts.next()?.to_owned();
                Some((path.to_owned(), (mode, blob)))
            })
            .collect()
    }

    /// `diff-tree --name-status` between two commits, sorted.
    pub fn name_status(&self, dir: &Path, from: &str, to: &str) -> Vec<String> {
        let out = self.hg(
            dir,
            &["diff-tree", "-r", "--no-renames", "--name-status", from, to],
        );
        let mut v: Vec<String> = out.lines().map(|l| l.replace('\t', " ")).collect();
        v.sort();
        v
    }

    /// Every object in a repo.
    pub fn objects(&self, dir: &Path) -> Vec<String> {
        let out = self.hg(
            dir,
            &[
                "cat-file",
                "--batch-all-objects",
                "--batch-check=%(objectname)",
            ],
        );
        let mut v: Vec<String> = out.lines().map(str::to_owned).collect();
        v.sort();
        v
    }

    /// Whether an object exists in `dir`.
    pub fn has_object(&self, dir: &Path, name: &str) -> bool {
        self.hg_out(dir, &["cat-file", "-e", name]).status.success()
    }

    /// The blob id of some content, without writing it.
    pub fn blob_id(&self, content: &[u8]) -> String {
        self.hg_stdin(self.base(), &["hash-object", "--stdin"], content)
    }

    /// A commit's raw text.
    pub fn commit_text(&self, dir: &Path, commit: &str) -> String {
        self.hg(dir, &["cat-file", "commit", commit])
    }
}

/// A folder's files held in memory, written into a lab's checkout with plain file writes instead of the git calls that built them.
pub struct Template {
    dirs: Vec<(PathBuf, u32)>,
    files: Vec<TemplateFile>,
}

struct TemplateFile {
    rel: PathBuf,
    bytes: Vec<u8>,
    modified: SystemTime,
    readonly: bool,
    attributes: u32,
}

impl Template {
    pub fn capture(dir: &Path) -> Self {
        let mut t = Self {
            dirs: Vec::new(),
            files: Vec::new(),
        };
        t.walk(dir, dir);
        t
    }

    fn walk(&mut self, top: &Path, dir: &Path) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .expect("template folder")
            .map(|e| e.expect("template entry").path())
            .collect();
        paths.sort();
        for p in paths {
            let meta = std::fs::symlink_metadata(&p).expect("template entry");
            assert!(
                !meta.file_type().is_symlink(),
                "a link in the template: {}",
                p.display()
            );
            let rel = p
                .strip_prefix(top)
                .expect("under the template")
                .to_path_buf();
            if meta.is_dir() {
                self.dirs.push((rel, meta.file_attributes()));
                self.walk(top, &p);
            } else {
                self.files.push(TemplateFile {
                    rel,
                    bytes: read(&p),
                    modified: meta.modified().expect("template mtime"),
                    readonly: meta.permissions().readonly(),
                    attributes: meta.file_attributes(),
                });
            }
        }
    }

    /// Writes every folder and file under `dir` with its bytes, last-write time and read-only flag, then checks each one's attributes match.
    pub fn write_into(&self, dir: &Path) {
        for (rel, _) in &self.dirs {
            std::fs::create_dir_all(dir.join(rel)).expect("template mkdir");
        }
        for f in &self.files {
            let p = dir.join(&f.rel);
            std::fs::write(&p, &f.bytes).expect("template write");
            std::fs::File::options()
                .write(true)
                .open(&p)
                .and_then(|h| h.set_modified(f.modified))
                .expect("template mtime");
            if f.readonly {
                let mut perms = std::fs::metadata(&p).expect("template meta").permissions();
                perms.set_readonly(true);
                std::fs::set_permissions(&p, perms).expect("template read-only");
            }
        }
        for (rel, attributes) in &self.dirs {
            let got = std::fs::metadata(dir.join(rel))
                .expect("template meta")
                .file_attributes();
            assert_eq!(
                got,
                *attributes,
                "template folder {} attributes",
                rel.display()
            );
        }
        for f in &self.files {
            let got = std::fs::metadata(dir.join(&f.rel))
                .expect("template meta")
                .file_attributes();
            assert_eq!(
                got,
                f.attributes,
                "template file {} attributes",
                f.rel.display()
            );
        }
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

/// One SNAP row: kind, size, content hash, attributes, last-write time, link count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: &'static str,
    pub bytes: Vec<u8>,
    pub attributes: u32,
    pub modified: u64,
}

/// SNAP: every entry under `dir`, links never followed (their target text kept instead).
pub fn snap(dir: &Path) -> BTreeMap<String, Row> {
    let mut out = BTreeMap::new();
    snap_into(dir, dir, &mut out);
    out
}

fn snap_into(top: &Path, dir: &Path, out: &mut BTreeMap<String, Row>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let rel = p
            .strip_prefix(top)
            .map_or_else(|_| String::new(), |r| r.display().to_string());
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        let attributes = meta.file_attributes();
        let modified = meta.last_write_time();
        if meta.file_type().is_symlink() {
            let target =
                std::fs::read_link(&p).map_or_else(|_| String::new(), |t| t.display().to_string());
            out.insert(
                rel,
                Row {
                    kind: "link",
                    bytes: target.into_bytes(),
                    attributes,
                    modified,
                },
            );
        } else if meta.is_dir() {
            out.insert(
                rel.clone(),
                Row {
                    kind: "dir",
                    bytes: Vec::new(),
                    attributes,
                    modified: 0,
                },
            );
            snap_into(top, &p, out);
        } else {
            out.insert(
                rel,
                Row {
                    kind: "file",
                    bytes: std::fs::read(&p).unwrap_or_default(),
                    attributes,
                    modified,
                },
            );
        }
    }
}

/// Asserts two SNAPs are equal, naming the first difference.
pub fn same_snap(before: &BTreeMap<String, Row>, after: &BTreeMap<String, Row>, what: &str) {
    for (k, v) in before {
        match after.get(k) {
            None => panic!("{what}: {k} disappeared"),
            Some(w) if w != v => panic!("{what}: {k} changed ({} -> {})", v.kind, w.kind),
            Some(_) => {}
        }
    }
    for k in after.keys() {
        assert!(before.contains_key(k), "{what}: {k} appeared");
    }
}

/// The files of a work tree as relative path to bytes, without `.git` and links.
pub fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    snap(dir)
        .into_iter()
        .filter(|(k, v)| v.kind == "file" && !k.starts_with(".git\\") && k != ".git")
        .map(|(k, v)| (k.replace('\\', "/"), v.bytes))
        .collect()
}

/// Makes a junction (no privilege needed); panics on failure.
pub fn junction(link: &Path, target: &Path) {
    let script = format!(
        "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
        link.display().to_string().replace('\'', "''"),
        target.display().to_string().replace('\'', "''")
    );
    let out = crate::fixture::powershell(&script);
    assert!(
        out.status.success(),
        "junction {}: {}",
        link.display(),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Tries a symbolic link to a file; `false` without Developer Mode.
pub fn symlink_file(link: &Path, target: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}

/// Tries a symbolic link to a folder; `false` without Developer Mode.
pub fn symlink_dir(link: &Path, target: &Path) -> bool {
    std::os::windows::fs::symlink_dir(target, link).is_ok()
}

/// Prints why a case part is skipped on this machine.
pub fn skip(case: &str, why: &str) {
    eprintln!("SKIPPED {case}: {why}");
}

/// The link count of a file.
pub fn link_count(path: &Path) -> u32 {
    svapna_winsys::fsinfo::entry_info(path).map_or(0, |i| i.links)
}

/// Whether a process is still alive.
pub fn alive(pid: u32) -> bool {
    let out = Command::new(r"C:\Windows\System32\tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
}

/// The clone's `.git/config` key list.
pub fn config_list(lab: &Lab, clone: &Path) -> Vec<String> {
    let cfg = clone.join(".git").join("config");
    let out = lab.hg(
        lab.base(),
        &["config", "--file", &cfg.display().to_string(), "--list"],
    );
    out.lines().map(str::to_owned).collect()
}

/// Whether two paths name the same place, compared as final paths (an 8.3 short `%TEMP%` and its long form match).
pub fn same_place(a: &Path, b: &Path) -> bool {
    let fin = |p: &Path| {
        svapna_winsys::fsinfo::final_path(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string()
            .to_lowercase()
    };
    fin(a) == fin(b)
}

/// The record's chat clone root.
pub fn clone_of(rec: &WorkspaceRecord) -> PathBuf {
    PathBuf::from(rec.path.clone().expect("clone path"))
}

/// SHAPE (W3, W4, M2, A2): refs, remotes, hooks, config keys, objects, redirects, link counts, HEAD and the checkout's path.
pub fn shape(lab: &Lab, clone: &Path, chat: &ChatId) {
    let branch = format!("refs/heads/{}", workspace::branch_name(chat));
    let refs = lab.hg(clone, &["for-each-ref", "--format=%(refname)"]);
    assert_eq!(refs, branch, "SHAPE (a): exactly one ref");
    assert_eq!(lab.hg(clone, &["remote"]), "", "SHAPE (b): no remote");
    let hooks = clone.join(".git").join("hooks");
    assert!(
        std::fs::read_dir(&hooks).map_or(true, |mut d| d.next().is_none()),
        "SHAPE (c): hooks folder holds files"
    );
    let reachable: std::collections::BTreeSet<String> = lab
        .hg(clone, &["rev-list", "--objects", &branch])
        .lines()
        .filter_map(|l| l.split(' ').next().map(str::to_owned))
        .collect();
    let all: std::collections::BTreeSet<String> = lab.objects(clone).into_iter().collect();
    let extra: Vec<String> = all
        .difference(&reachable)
        .map(|o| format!("{o} {}", lab.hg(clone, &["cat-file", "-t", o])))
        .filter(|o| !o.ends_with(" tag"))
        .collect();
    assert!(
        extra.is_empty(),
        "SHAPE (e): objects not reachable from the branch: {extra:?}"
    );
    for name in [
        "objects/info/alternates",
        "shallow",
        "commondir",
        "info/grafts",
        "config.worktree",
    ] {
        assert!(
            !clone.join(".git").join(name).exists(),
            "SHAPE (f): .git/{name} exists"
        );
    }
    for (rel, row) in snap(&clone.join(".git")) {
        assert_ne!(row.kind, "link", "SHAPE (g): .git/{rel} is a link");
        if row.kind == "file" {
            assert_eq!(
                link_count(&clone.join(".git").join(&rel)),
                1,
                "SHAPE (g): .git/{rel} is hard-linked"
            );
        }
    }
    let head = std::fs::read_to_string(clone.join(".git").join("HEAD")).expect("HEAD");
    assert_eq!(head.trim(), format!("ref: {branch}"), "SHAPE (h)");
    let checkout = lab.repo.display().to_string();
    let forward = checkout.replace('\\', "/");
    for (rel, row) in snap(&clone.join(".git")) {
        if rel.starts_with("objects") || row.kind != "file" {
            continue;
        }
        let text = String::from_utf8_lossy(&row.bytes).to_lowercase();
        assert!(
            !text.contains(&checkout.to_lowercase()) && !text.contains(&forward.to_lowercase()),
            "SHAPE (i): .git/{rel} names the checkout"
        );
    }
    assert!(
        !clone.join(".git").join("logs").exists(),
        "SHAPE (j): a reflog was written"
    );
}
