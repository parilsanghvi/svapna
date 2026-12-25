//! The i304 harness: MIX, the press with choices, and the checks CLASH, KEPT, AGREE and NOLEAK of the cases file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use svapna_agent::task;
use svapna_agent::workspace::{self, BringError, BringOutcome, BringTrigger, Held, WorkspaceEnv};
pub use svapna_protocol::BringBackClashKind as K;
pub use svapna_protocol::BringBackHeldReason as R;
pub use svapna_protocol::BringBackKeep::{self, Mine, Svapna};
pub use svapna_protocol::{BringBackChoice, BringBackClash};

use crate::h::Spy;
pub use crate::w::*;

pub const MIX: [&str; 7] = [
    "README.md",
    "img/logo.png",
    "src/a.txt",
    "src/b.txt",
    "src/c.txt",
    "src/new.txt",
    "sub/d.txt",
];
pub const FOUR: [(&str, K); 4] = [
    ("src/b.txt", K::Changed),
    ("src/c.txt", K::Changed),
    ("src/new.txt", K::Exists),
    ("sub/d.txt", K::Deleted),
];

pub fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

pub fn p(path: &Path) -> String {
    path.display().to_string()
}

pub fn a_task() -> String {
    numbered("a", 10).replace("a3\n", "A3\n")
}

pub fn b_task() -> String {
    numbered("b", 10).replace("b2\n", "B2\n")
}

pub fn b_user() -> String {
    numbered("b", 10).replace("b9\n", "b9 by the user\n")
}

pub fn rm(path: &Path) {
    std::fs::remove_file(path).expect("remove");
}

/// What svapna does in MIX.
pub fn mix_task(c: &Path) {
    put(c, "src/a.txt", a_task());
    put(c, "src/b.txt", b_task());
    rm(&c.join("src/c.txt"));
    put(c, "src/new.txt", "new by svapna\n");
    put(c, "sub/d.txt", "d by svapna\n");
    put(c, "README.md", "# readme\nmore\n");
    rm(&c.join("img/logo.png"));
}

/// What the user does in MIX.
pub fn mix_user(r: &Path) {
    put(r, "src/b.txt", b_user());
    put(r, "src/c.txt", numbered("c", 5) + "c by the user\n");
    put(r, "src/new.txt", "new by the user\n");
    rm(&r.join("sub/d.txt"));
    put(r, "README.md", "# readme\nmore\n");
    rm(&r.join("img/logo.png"));
}

/// MIX with T1 closed done and held on its clashes; answers T1's commit and the hold.
pub fn mix(label: &str) -> (W, String, Held) {
    let w = world(label);
    let tip = w.next(T1, "done", mix_task);
    mix_user(&w.lab.repo);
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::Clash, "{h:?}");
    (w, tip, h)
}

pub fn choice(c: &BringBackClash, keep: BringBackKeep) -> BringBackChoice {
    BringBackChoice {
        path: c.path.clone(),
        keep,
        mine: c.mine.clone(),
        theirs: c.theirs.clone(),
    }
}

/// ALL(keep) for a hold's list.
pub fn all(h: &Held, keep: BringBackKeep) -> Vec<BringBackChoice> {
    picks(h, |_| keep)
}

pub fn picks(h: &Held, keep: impl Fn(&str) -> BringBackKeep) -> Vec<BringBackChoice> {
    h.clashes
        .as_ref()
        .unwrap_or_else(|| panic!("no clashes: {h:?}"))
        .iter()
        .map(|c| choice(c, keep(&c.path)))
        .collect()
}

pub fn is_brought(o: &BringOutcome) {
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
}

const LIST_INDEX: [&str; 4] = ["-c", "core.quotepath=false", "ls-files", "-s"];

/// The private copy as a whole: branch, refs, both indexes, status and files.
#[derive(Debug, PartialEq, Eq)]
pub struct Copy {
    pub head: String,
    pub refs: String,
    pub index: String,
    pub own: String,
    pub status: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl W {
    /// Task `id` from start commit to close, as P2.5 runs it; answers its commit, or its start when it made none.
    pub fn next(&self, id: &str, closed_as: &str, edit: impl FnOnce(&Path)) -> String {
        let start = self.open(id);
        edit(&self.clone);
        self.close(id, closed_as, &start)
    }

    /// Opens task `id` and answers its start commit.
    pub fn open(&self, id: &str) -> String {
        self.append(&json!({ "type": "task", "taskId": id }));
        task::ensure_start_commit(&self.lab.store, &self.chat, id)
            .expect("start")
            .flatten()
            .expect("a start commit")
    }

    pub fn close(&self, id: &str, closed_as: &str, start: &str) -> String {
        let r = workspace::commit_task(
            &self.lab.env,
            &self.lab.store,
            &self.chat,
            Some(start),
            id,
            "task",
            None,
        )
        .expect("task commit");
        self.append(&json!({
            "type": "finished", "taskId": id, "closedAs": closed_as, "by": "user",
            "startCommit": start, "commit": r.commit, "patchId": r.patch_id,
        }));
        r.commit.unwrap_or_else(|| start.to_owned())
    }

    /// Task `id` whose commit on `parent` adds the symbolic link `ln`.
    pub fn link_commit(&self, id: &str, parent: &str) {
        let blob = self
            .lab
            .hg_stdin(&self.clone, &["hash-object", "-w", "--stdin"], b"src/a.txt");
        let mut root = self.lab.hg_raw(&self.clone, &["ls-tree", parent]);
        root.push_str(&format!("120000 blob {blob}\tln\n"));
        let tree = self.lab.hg_stdin(&self.clone, &["mktree"], root.as_bytes());
        let commit = self.lab.hg(
            &self.clone,
            &["commit-tree", &tree, "-p", parent, "-m", "link"],
        );
        self.append(&json!({ "type": "task", "taskId": id }));
        self.append(&json!({
            "type": "finished", "taskId": id, "closedAs": "done", "by": "user",
            "startCommit": parent, "commit": commit,
        }));
    }

    pub fn press(&self, choices: &[BringBackChoice]) -> BringOutcome {
        self.press_with(&self.lab.env, choices).expect("press")
    }

    pub fn press_with(
        &self,
        env: &WorkspaceEnv,
        choices: &[BringBackChoice],
    ) -> Result<BringOutcome, BringError> {
        workspace::bring_back_with(
            env,
            &self.lab.store,
            &self.chat,
            BringTrigger::Click,
            choices,
        )
    }

    /// A press through a spy git with these hooks.
    pub fn press_hooked(&self, hooks: &Value, choices: &[BringBackChoice]) -> (BringOutcome, Spy) {
        let spy = self.lab.spy(&json!({ "hooks": hooks }));
        let env = self.lab.env_with_git(Some(spy.exe.clone()));
        (self.press_with(&env, choices).expect("press"), spy)
    }

    pub fn repair(&self) -> BringOutcome {
        workspace::repair_bring_back(&self.lab.env, &self.lab.store, &self.chat).expect("repair")
    }

    /// mine(p): the user's file as git in the checkout hashes it; `None` when there is none.
    pub fn mine(&self, rel: &str) -> Option<String> {
        self.co(rel).is_file().then(|| {
            let bytes = read(&self.co(rel));
            self.lab.hg_stdin(
                &self.lab.repo,
                &["hash-object", "--stdin", &format!("--path={rel}")],
                &bytes,
            )
        })
    }

    /// The blob of `rel` at `rev` in the private copy, when it has one.
    pub fn in_copy(&self, rev: &str, rel: &str) -> Option<String> {
        self.lab
            .tree(&self.clone, rev)
            .get(rel)
            .map(|e| e.1.clone())
    }

    pub fn last(&self, kind: &str) -> Map<String, Value> {
        self.recs(kind).pop().unwrap_or_else(|| panic!("no {kind}"))
    }

    pub fn kinds(&self) -> Vec<String> {
        self.tasks()
            .iter()
            .filter_map(|r| r.get("type").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }

    pub fn own_index(&self) -> PathBuf {
        svapna_store::layout::workspace_index_path(&self.lab.home, &self.chat)
    }

    pub fn copy(&self) -> Copy {
        let own = self
            .lab
            .hg_cmd(&self.clone, &LIST_INDEX)
            .env("GIT_INDEX_FILE", self.own_index())
            .output()
            .expect("own index");
        let head = self
            .lab
            .hg_out(&self.clone, &["rev-parse", "-q", "--verify", "HEAD"]);
        Copy {
            head: String::from_utf8_lossy(&head.stdout).trim().to_owned(),
            refs: self.lab.hg(
                &self.clone,
                &["for-each-ref", "--format=%(refname) %(objectname)"],
            ),
            index: self.lab.hg(&self.clone, &LIST_INDEX),
            own: String::from_utf8_lossy(&own.stdout).trim().to_owned(),
            status: self
                .lab
                .hg(&self.clone, &["status", "--porcelain", "-uall"]),
            files: files_but_git(&self.clone),
        }
    }

    /// The private copy is at `commit` in full: branch and `HEAD`, both indexes, its files, and no ref but the branch.
    pub fn copy_at(&self, commit: &str, what: &str) {
        let c = self.copy();
        assert_eq!(c.head, commit, "{what}: HEAD");
        assert_eq!(c.refs.lines().count(), 1, "{what}: refs {}", c.refs);
        assert_eq!(c.status, "", "{what}: git status");
        let tree = self.lab.tree(&self.clone, commit);
        let paths: Vec<&String> = tree.keys().collect();
        for (index, name) in [(&c.index, "git's index"), (&c.own, "svapna's index")] {
            let got: BTreeMap<String, String> = index
                .lines()
                .filter_map(|l| {
                    let (meta, path) = l.split_once('\t')?;
                    Some((path.to_owned(), meta.split(' ').nth(1)?.to_owned()))
                })
                .collect();
            let want: BTreeMap<String, String> = tree
                .iter()
                .map(|(path, (_, blob))| (path.clone(), blob.clone()))
                .collect();
            assert_eq!(got, want, "{what}: {name}");
        }
        assert_eq!(
            c.files.keys().collect::<Vec<_>>(),
            paths,
            "{what}: the copy's files"
        );
    }

    pub fn backups(&self) -> BTreeMap<String, Vec<u8>> {
        files_but_git(&svapna_store::layout::backups_dir(&self.lab.home))
    }

    pub fn no_backup_folder(&self, what: &str) {
        let dir = svapna_store::layout::backups_dir(&self.lab.home);
        let left: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        assert!(left.is_empty(), "{what}: backup folders left: {left:?}");
    }

    /// The bytes backed up for `rel` in the last `broughtBack`'s folder.
    pub fn backed_up(&self, rel: &str) -> Option<Vec<u8>> {
        let started = self.last("bringBackStarted");
        let dir = PathBuf::from(started["backup"].as_str().expect("backup"));
        std::fs::read(dir.join("files").join(rel)).ok()
    }

    /// SAFE: `bytes` are in the checkout at `rel` or somewhere in the backups.
    pub fn safe(&self, rel: &str, bytes: &[u8], what: &str) {
        let here = std::fs::read(self.co(rel)).is_ok_and(|b| b == bytes);
        let kept = self
            .backups()
            .iter()
            .any(|(path, b)| path.ends_with(rel) && b == bytes);
        assert!(
            here || kept,
            "{what}: the user's bytes of {rel} are lost: {:?}; records {:?}",
            String::from_utf8_lossy(bytes),
            self.kinds()
        );
    }

    /// CLASH: the outcome, the record and the event name exactly these clashes with git's own hashes.
    pub fn is_clash(
        &self,
        o: &BringOutcome,
        ids: &[&str],
        list: &[(&str, K)],
        total: u32,
        others: u32,
    ) -> Held {
        let tip = self.newest(ids.last().expect("a task"));
        let want: Vec<BringBackClash> = list
            .iter()
            .map(|(path, kind)| BringBackClash {
                path: (*path).to_owned(),
                kind: *kind,
                mine: self.mine(path),
                theirs: self.in_copy(&tip, path),
            })
            .collect();
        let paths: Vec<String> = want.iter().map(|c| c.path.clone()).collect();
        let BringOutcome::Held(h) = o else {
            panic!("expected a clash, got {o:?}")
        };
        assert_eq!((h.reason, &h.task_ids), (R::Clash, &s(ids)));
        assert_eq!(h.clashes.as_ref(), Some(&want));
        assert_eq!((h.total, h.others), (Some(total), Some(others)));
        assert_eq!(h.paths, paths);
        let rec = self.last("bringBackHeld");
        assert_eq!(rec["reason"], json!("clash"));
        assert_eq!(rec["taskIds"], json!(ids));
        assert_eq!(rec["clashes"], json!(want));
        assert_eq!(rec["paths"], json!(paths));
        assert_eq!(
            (&rec["total"], &rec["others"]),
            (&json!(total), &json!(others))
        );
        h.clone()
    }

    /// The commit of task `id`.
    pub fn newest(&self, id: &str) -> String {
        self.recs("finished")
            .iter()
            .find(|r| r["taskId"] == json!(id))
            .and_then(|r| r["commit"].as_str().map(str::to_owned))
            .expect("a task commit")
    }

    /// The kept commit: the last `broughtBack` has a base on `on` whose tree differs from `on`'s only at `paths`, each the given blob or gone.
    pub fn kept_commit(&self, on: &str, paths: &[(&str, Option<String>)]) -> String {
        let rec = self.last("broughtBack");
        let base = rec["base"].as_str().expect("a base").to_owned();
        let text = self.lab.commit_text(&self.clone, &base);
        let parents: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .collect();
        assert_eq!(parents, [on], "{text}");
        let message = text.split_once("\n\n").expect("a message").1;
        assert_eq!(message.lines().next(), Some("svapna kept"));
        assert!(message.contains("svapna-kept: true"), "{message}");
        assert!(
            message.contains(&format!("svapna-chat: {}", self.chat.as_str())),
            "{message}"
        );
        assert!(!message.contains("svapna-task"), "{message}");
        let mut want = self.lab.tree(&self.clone, on);
        let got = self.lab.tree(&self.clone, &base);
        for (path, blob) in paths {
            match blob {
                Some(id) => {
                    let mode = want
                        .get(*path)
                        .map_or_else(|| "100644".to_owned(), |e| e.0.clone());
                    want.insert((*path).to_owned(), (mode, id.clone()));
                }
                None => {
                    want.remove(*path);
                }
            }
        }
        assert_eq!(got, want, "the kept commit's tree");
        base
    }

    /// KEPT with the whole private copy at the base.
    pub fn is_kept(&self, on: &str, paths: &[(&str, Option<String>)]) -> String {
        let base = self.kept_commit(on, paths);
        self.copy_at(&base, "KEPT");
        base
    }

    /// AGREE: each path has the same blob in the checkout and in the private copy's tree.
    pub fn agree(&self, paths: &[&str], what: &str) {
        let tree = self.lab.tree(&self.clone, "HEAD");
        for path in paths {
            assert_eq!(
                self.mine(path),
                tree.get(*path).map(|e| e.1.clone()),
                "{what}: {path} differs between the folder and the copy"
            );
        }
    }

    /// Where `mark` is: `objects` and `copy` for the private copy, else a part of svapna home.
    pub fn leaks(&self, mark: &str) -> Vec<String> {
        let mut found = Vec::new();
        let has = |b: &[u8]| b.windows(mark.len()).any(|x| x == mark.as_bytes());
        if self.clone.join(".git").is_dir() {
            let out = self
                .lab
                .hg_out(&self.clone, &["cat-file", "--batch-all-objects", "--batch"]);
            assert!(out.status.success(), "list every object");
            if has(&out.stdout) {
                found.push("objects".to_owned());
            }
        }
        for (path, bytes) in files_but_git(&self.clone) {
            if has(&bytes) {
                found.push(format!("copy/{path}"));
            }
        }
        for (path, bytes) in files_but_git(&self.lab.home) {
            if has(&bytes) {
                found.push(format!("home/{path}"));
            }
        }
        found
    }

    pub fn no_leak(&self, mark: &str, what: &str) {
        assert_eq!(self.leaks(mark), Vec::<String>::new(), "{what}: NOLEAK");
    }

    /// No conflict markers, reject files or temporary files in the checkout.
    pub fn tidy(&self, what: &str) {
        for (path, bytes) in self.work_snap() {
            for bad in [".rej", ".orig", ".tmp"] {
                assert!(!path.ends_with(bad), "{what}: {path}");
            }
            assert!(
                !bytes.windows(7).any(|x| x == b"<<<<<<<"),
                "{what}: {path} holds a conflict marker"
            );
        }
    }

    /// Cuts `tasks.jsonl` after its first `keep` records.
    pub fn cut(&self, keep: usize) {
        let path = svapna_store::layout::tasks_path(&self.lab.home, &self.chat);
        let text = std::fs::read_to_string(&path).expect("tasks");
        let kept: String = text.lines().take(keep).map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, kept).expect("cut");
    }
}

/// A line unique to the test, built at run time.
pub fn mark(label: &str) -> String {
    format!("{label}-{}", crate::fixture::unique())
}

/// Puts a checkout back to `pre`.
pub fn put_back(w: &W, pre: &BTreeMap<String, Vec<u8>>) {
    for path in w.work_snap().keys() {
        if !pre.contains_key(path) {
            rm(&w.co(path));
        }
    }
    for (path, bytes) in pre {
        put(&w.lab.repo, path, bytes);
    }
}

pub fn applies(spy: &Spy) -> usize {
    spy.calls().iter().filter(|c| c["sub"] == "apply").count()
}

/// Holds a file open so others can read it but not write, replace or delete it.
pub fn lock_writes(path: &Path) -> std::fs::File {
    lock(path, 1)
}

/// Holds a file open so no one else can open it.
pub fn lock_all(path: &Path) -> std::fs::File {
    lock(path, 0)
}

fn lock(path: &Path, share: u32) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(share)
        .open(path)
        .expect("lock")
}

/// Sets the attribute an online-only file has.
pub fn online_only(path: &Path) {
    let script = format!(
        "[System.IO.File]::SetAttributes('{}', [System.IO.FileAttributes]4096)",
        path.display()
    );
    assert!(crate::fixture::powershell(&script).status.success());
}

pub fn modified(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .expect("mtime")
}

pub fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// R-CRLF: `core.autocrlf=true` with `src/a.txt` and `src/crlf.txt` in CRLF.
pub fn crlf_world(label: &str) -> W {
    world_with(label, |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        lab.put("src/a.txt", crlf(&numbered("a", 10)));
        lab.put("src/crlf.txt", crlf(&numbered("x", 10)));
    })
}

/// A project folder that is a linked worktree of the repo at `main`, on branch `work`; answers that repo's `.git` too.
pub fn worktree_world(label: &str) -> (W, PathBuf) {
    let lab = crate::h::Lab::new(&format!("p28-{label}"));
    let main = lab.base().join("main");
    std::fs::create_dir(&main).expect("main");
    lab.hg(&main, &["init", "-q"]);
    put(&main, "src/a.txt", numbered("a", 10));
    put(&main, "src/b.txt", numbered("b", 10));
    lab.hg(&main, &["add", "-A"]);
    lab.hg(&main, &["commit", "-q", "-m", "c1"]);
    let folder = p(&lab.repo);
    lab.hg(&main, &["worktree", "add", "-q", "-b", "work", &folder]);
    let (chat, _, clone) = lab.ready();
    let out = lab.victim.clone();
    let git = main.join(".git");
    let w = W {
        lab,
        chat,
        clone,
        out,
    };
    (w, git)
}

/// Deletes a file or folder of the lab, git's read-only objects included.
pub fn remove_all(path: &Path) {
    if path.is_dir() {
        for e in std::fs::read_dir(path).expect("list").flatten() {
            remove_all(&e.path());
        }
        std::fs::remove_dir(path).expect("remove folder");
    } else {
        let mut perms = std::fs::metadata(path).expect("meta").permissions();
        #[expect(clippy::permissions_set_readonly_false, reason = "Windows only")]
        perms.set_readonly(false);
        std::fs::set_permissions(path, perms).expect("writable");
        std::fs::remove_file(path).expect("remove file");
    }
}
