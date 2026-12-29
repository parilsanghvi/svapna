//! The catch-up harness: one catch-up as the daemon runs it, and the checks TAKEN, NOTHING, SKIP, ELSEWHERE and HELD-B of the cases file.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use serde_json::{Map, Value, json};
use svapna_agent::CancelToken;
use svapna_agent::records::record_body;
use svapna_agent::seams::{self, CatchUpStep};
use svapna_agent::workspace::{
    self, BringError, BringOutcome, BringTrigger, CatchUp, CatchUpLimits, CatchUpRequest, Held,
    MoveRefused, WorkspaceEnv,
};
pub use svapna_protocol::{BranchAt, ChatEvent};
use svapna_store::StoreError;

pub use crate::h::{Row, Spy};
pub use crate::m::*;

pub type Files = BTreeMap<String, Vec<u8>>;

const OWN_REF: &str = "refs/svapna/caught-up";
pub const NOTE: &str = "[svapna harness note, not from the user]";

/// git in one folder of a lab, for a hook that can't borrow the lab.
#[derive(Clone)]
pub struct Quick {
    pub base: PathBuf,
    pub dir: PathBuf,
}

impl Quick {
    pub fn git(&self, args: &[&str]) -> String {
        let mut cmd = Command::new(crate::h::git_exe());
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.base.join("fixture.gitconfig"))
            .env("HOME", self.base.join("fixture-home"))
            .env("LC_ALL", "C");
        let out = cmd.arg("-C").arg(&self.dir).args(args).output();
        let out = out.expect("run git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }
}

/// Removes this thread's catch-up hook when dropped.
pub struct Hooked;

impl Drop for Hooked {
    fn drop(&mut self) {
        seams::set_catch_up_hook(None);
    }
}

pub fn on_step(hook: impl FnMut(&CatchUpStep) + 'static) -> Hooked {
    seams::set_catch_up_hook(Some(Box::new(hook)));
    Hooked
}

/// The user's folder: its git data and its files.
#[derive(Debug, PartialEq)]
pub struct Folder {
    git: BTreeMap<String, Row>,
    files: Files,
}

/// All a catch-up could change but the exclude rules.
#[derive(Debug, PartialEq)]
pub struct State {
    folder: Folder,
    tasks: Vec<Map<String, Value>>,
    messages: Vec<Map<String, Value>>,
    copy: Copy,
}

/// What TAKEN expects.
#[derive(Default)]
pub struct Want<'a> {
    pub added: &'a [&'a str],
    pub changed: &'a [&'a str],
    pub deleted: &'a [&'a str],
    pub left: &'a [(&'a str, &'a str)],
    /// Files the copy holds beside its commit.
    pub beside: &'a [&'a str],
}

pub const USER_ADDED: [&str; 1] = ["src/new.txt"];
pub const USER_CHANGED: [&str; 3] = ["img/logo.png", "src/a.txt", "src/b.txt"];
pub const USER_DELETED: [&str; 1] = ["src/c.txt"];

pub fn user_want() -> Want<'static> {
    Want {
        added: &USER_ADDED,
        changed: &USER_CHANGED,
        deleted: &USER_DELETED,
        ..Want::default()
    }
}

pub fn at(branch: Option<&str>, commit: Option<&str>) -> BranchAt {
    BranchAt {
        branch: branch.map(str::to_owned),
        head_commit: commit.map(str::to_owned),
    }
}

pub fn set_mtime(path: &Path, to: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(to))
        .expect("mtime");
}

/// DONE1: T1 edited `sub/d.txt`, closed done and was brought back; answers its commit.
pub fn done1(label: &str) -> (W, String) {
    let w = world(label);
    let tip = first_task(&w);
    (w, tip)
}

pub fn first_task(w: &W) -> String {
    let tip = w.next(T1, "done", |c| {
        put(c, "sub/d.txt", "d by svapna\n");
    });
    is_brought(&w.bring(BringTrigger::Closed(T1)));
    w.store_missing();
    tip
}

impl W {
    pub fn quick(&self) -> Quick {
        Quick {
            base: self.lab.base().to_path_buf(),
            dir: self.lab.repo.clone(),
        }
    }

    /// git in the user's folder.
    pub fn user(&self, args: &[&str]) -> String {
        self.lab.hg(&self.lab.repo, args)
    }

    pub fn head(&self) -> String {
        self.user(&["rev-parse", "HEAD"])
    }

    /// Where the folder is, asked from the test's own git.
    pub fn place(&self) -> BranchAt {
        let name = self
            .lab
            .hg_out(&self.lab.repo, &["symbolic-ref", "-q", "HEAD"]);
        let name = String::from_utf8_lossy(&name.stdout).trim().to_owned();
        let head = self
            .lab
            .hg_out(&self.lab.repo, &["rev-parse", "--verify", "-q", "HEAD"]);
        let head = String::from_utf8_lossy(&head.stdout).trim().to_owned();
        at(
            name.strip_prefix("refs/heads/"),
            Some(head.as_str()).filter(|h| !h.is_empty()),
        )
    }

    /// The user makes `name` from where the folder is and goes there.
    pub fn goes_to_new(&self, name: &str) {
        self.user(&["switch", "-q", "-c", name]);
    }

    pub fn goes_to(&self, name: &str) {
        self.user(&["switch", "-q", name]);
    }

    /// USER of the cases file.
    pub fn user_edits(&self) {
        put(&self.lab.repo, "img/logo.png", b"\0another logo\r\r\n");
        self.user(&["commit", "-q", "-m", "logo", "--", "img/logo.png"]);
        put(
            &self.lab.repo,
            "src/a.txt",
            numbered("a", 10) + "a by the user\n",
        );
        put(&self.lab.repo, "src/b.txt", b_user());
        self.user(&["add", "src/b.txt"]);
        put(&self.lab.repo, "src/new.txt", "new by the user\n");
        rm(&self.co("src/c.txt"));
        put(&self.lab.repo, "README.md", "# readme\n");
    }

    pub fn folder(&self) -> Folder {
        Folder {
            git: self.git_snap(),
            files: self.work_snap(),
        }
    }

    /// NOWRITE.
    pub fn same_folder(&self, before: &Folder, what: &str) {
        same_snap(&before.git, &self.git_snap(), &format!("{what}: .git"));
        assert_eq!(before.files, self.work_snap(), "{what}: the folder's files");
    }

    pub fn messages(&self) -> Vec<Map<String, Value>> {
        let mut out = Vec::new();
        self.lab
            .store
            .scan_messages(&self.chat, |r| {
                out.push(r);
                std::ops::ControlFlow::Continue(())
            })
            .expect("messages");
        out
    }

    pub fn state(&self) -> State {
        State {
            folder: self.folder(),
            tasks: self.tasks(),
            messages: self.messages(),
            copy: self.copy(),
        }
    }

    pub fn stored(&self, kind: &str) -> Vec<Map<String, Value>> {
        self.messages()
            .into_iter()
            .filter(|r| r.get("type").and_then(Value::as_str) == Some(kind))
            .collect()
    }

    /// The texts of the stored notes of a kind.
    pub fn notes(&self, kind: &str) -> Vec<String> {
        self.stored("harnessNote")
            .iter()
            .filter(|r| r["kind"] == json!(kind))
            .map(|r| r["text"].as_str().expect("text").to_owned())
            .collect()
    }

    pub fn store_event(&self, event: &ChatEvent) {
        self.lab
            .store
            .append_message(&self.chat, &record_body(event, Map::new()))
            .expect("event");
    }

    fn store_note(&self, event: &ChatEvent, marks: Map<String, Value>) -> Result<(), StoreError> {
        self.lab
            .store
            .append_message(&self.chat, &record_body(event, marks))
            .map(|_| ())
    }

    /// One catch-up as the daemon runs it, with nothing checked.
    pub fn catch_raw(
        &self,
        env: &WorkspaceEnv,
        limits: CatchUpLimits,
        cancel: Option<&CancelToken>,
    ) -> Result<CatchUp, BringError> {
        let request = CatchUpRequest {
            env,
            store: &self.lab.store,
            chat: &self.chat,
            task_id: T2,
            cancel,
            limits,
        };
        let up = workspace::catch_up(&request, &mut |event, marks| self.store_note(&event, marks))?;
        for event in &up.events {
            self.store_event(event);
        }
        Ok(up)
    }

    /// OPEN, with NOWRITE checked.
    pub fn catch(&self) -> CatchUp {
        self.catch_with(&self.lab.env, CatchUpLimits::default())
    }

    pub fn catch_with(&self, env: &WorkspaceEnv, limits: CatchUpLimits) -> CatchUp {
        let before = self.folder();
        let up = self.catch_raw(env, limits, None).expect("a catch-up");
        self.same_folder(&before, "a catch-up");
        up
    }

    /// OPEN while something else changes the folder.
    pub fn catch_moving(&self) -> CatchUp {
        self.catch_raw(&self.lab.env, CatchUpLimits::default(), None)
            .expect("a catch-up")
    }

    pub fn catch_spied(&self, extra: &Value) -> (CatchUp, Spy) {
        let spy = self.lab.spy(extra);
        let env = self.lab.env_with_git(Some(spy.exe.clone()));
        (self.catch_with(&env, CatchUpLimits::default()), spy)
    }

    /// A crash at the first step `stop` answers true for.
    pub fn crash_at(&self, stop: impl Fn(&CatchUpStep) -> bool + 'static) {
        let hook = on_step(move |step| {
            assert!(!stop(step), "the planned crash");
        });
        let ran = catch_unwind(AssertUnwindSafe(|| self.catch_moving()));
        drop(hook);
        assert!(ran.is_err(), "the step was never reached: {ran:?}");
    }

    pub fn repair_with(&self, env: &WorkspaceEnv) -> Result<Vec<ChatEvent>, BringError> {
        let events =
            workspace::repair_catch_up(env, &self.lab.store, &self.chat, &mut |event, marks| {
                self.store_note(&event, marks)
            })?;
        for event in &events {
            self.store_event(event);
        }
        Ok(events)
    }

    /// The events of stored records that no message holds yet, stored as the daemon's start does.
    pub fn store_missing(&self) -> Vec<ChatEvent> {
        let missing = workspace::missing_events(&self.lab.store, &self.chat);
        let missing = missing.expect("missing events");
        for event in &missing {
            self.store_event(event);
        }
        missing
    }

    /// The repair, with NOWRITE checked, and then the events a crash kept out.
    pub fn repair_take(&self) -> Vec<ChatEvent> {
        let before = self.folder();
        let mut events = self.repair_with(&self.lab.env).expect("a repair");
        events.extend(self.store_missing());
        self.same_folder(&before, "a repair");
        events
    }

    pub fn move_to(&self, to: &BranchAt) -> Result<Option<ChatEvent>, MoveRefused> {
        workspace::move_chat(&self.lab.env, &self.lab.store, &self.chat, to, false)
    }

    /// The press on "Move this chat", its event stored.
    pub fn moves_here(&self) {
        let before = self.folder();
        let event = self.move_to(&self.place()).expect("a move");
        self.store_event(&event.expect("a move's event"));
        self.same_folder(&before, "a move");
    }

    /// Whether svapna's own ref is in the copy.
    pub fn has_own_ref(&self) -> bool {
        self.lab
            .hg_out(&self.clone, &["rev-parse", "--verify", "-q", OWN_REF])
            .status
            .success()
    }

    /// The copy is at `commit` in full, with nothing beside it but `beside`.
    pub fn whole_copy(&self, commit: &str, beside: &[&str], what: &str) {
        let c = self.copy();
        assert_eq!(c.head, commit, "{what}: HEAD");
        assert_eq!(c.refs.lines().count(), 1, "{what}: refs {}", c.refs);
        let tree = self.lab.tree(&self.clone, commit);
        let listed: BTreeMap<String, String> = tree
            .iter()
            .map(|(path, (_, blob))| (path.clone(), blob.clone()))
            .collect();
        for (index, name) in [(&c.index, "git's index"), (&c.own, "svapna's index")] {
            let got: BTreeMap<String, String> = index
                .lines()
                .filter_map(|l| {
                    let (meta, path) = l.split_once('\t')?;
                    Some((path.to_owned(), meta.split(' ').nth(1)?.to_owned()))
                })
                .collect();
            assert_eq!(got, listed, "{what}: {name}");
        }
        for line in c.status.lines() {
            let known = beside.iter().any(|b| line == format!("?? {b}"));
            assert!(known, "{what}: git status says {line}");
        }
        let files: BTreeSet<&str> = c.files.keys().map(String::as_str).collect();
        let want: BTreeSet<&str> = tree
            .keys()
            .map(String::as_str)
            .chain(beside.iter().copied())
            .collect();
        assert_eq!(files, want, "{what}: the copy's files");
    }

    /// TAKEN on the commit `on`; answers the new commit.
    pub fn taken(&self, up: &CatchUp, on: Option<&str>, want: &Want<'_>) -> String {
        let [event] = &up.events[..] else {
            panic!("one event: {:?}; records {:?}", up.events, self.kinds())
        };
        assert!(!up.stopped);
        self.took(&json!(event), on, want)
    }

    /// TAKEN by its event, or a repair's.
    pub fn took(&self, event: &Value, on: Option<&str>, want: &Want<'_>) -> String {
        assert_eq!(event["type"], json!("caughtUp"), "{event}");
        assert_eq!(event.get("base"), None, "an event never names the base");
        let kinds = self.kinds();
        assert_eq!(
            kinds[kinds.len().saturating_sub(2)..],
            ["catchUpStarted", "caughtUp"]
        );
        let record = self.last("caughtUp");
        let base = record["base"].as_str().expect("a base").to_owned();
        for field in [
            "branch",
            "headCommit",
            "at",
            "added",
            "changed",
            "deleted",
            "totals",
            "leftOut",
            "moved",
        ] {
            assert_eq!(event.get(field), record.get(field), "{field}");
        }
        assert_eq!(event["added"], json!(want.added));
        assert_eq!(event["changed"], json!(want.changed));
        assert_eq!(event["deleted"], json!(want.deleted));
        let left: Vec<Value> = want
            .left
            .iter()
            .map(|(path, reason)| json!({ "path": path, "reason": reason }))
            .collect();
        assert_eq!(event["leftOut"], json!(left));
        assert_eq!(
            event["totals"],
            json!({
                "added": want.added.len(), "changed": want.changed.len(),
                "deleted": want.deleted.len(), "leftOut": left.len(),
            })
        );
        let started = self.last("catchUpStarted");
        assert_eq!(started["commit"], json!(base));
        self.is_caught_up_commit(&base, on);
        let from = on.map_or_else(BTreeMap::new, |on| self.lab.tree(&self.clone, on));
        let mut tree = from;
        for path in want.added.iter().chain(want.changed) {
            let blob = self.mine(path).unwrap_or_else(|| panic!("no {path}"));
            tree.insert((*path).to_owned(), (self.mode(path), blob));
        }
        for path in want.deleted {
            assert!(tree.remove(*path).is_some(), "{path} was not there");
        }
        assert_eq!(self.lab.tree(&self.clone, &base), tree, "the new tree");
        self.whole_copy(&base, want.beside, "TAKEN");
        base
    }

    /// The commit's parent, title and trailers.
    pub fn is_caught_up_commit(&self, commit: &str, on: Option<&str>) {
        let text = self.lab.commit_text(&self.clone, commit);
        let (head, message) = text.split_once("\n\n").expect("a message");
        let parents: Vec<&str> = head
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .collect();
        assert_eq!(parents, on.into_iter().collect::<Vec<_>>(), "{text}");
        assert!(!head.contains("gpgsig"), "{text}");
        let want = format!(
            "svapna caught up\n\nsvapna-caught-up: true\nsvapna-chat: {}",
            self.chat.as_str()
        );
        assert_eq!(message.trim_end(), want);
    }

    /// The mode a file must get: the one in the folder's HEAD when it is a file there.
    fn mode(&self, path: &str) -> String {
        let head = self
            .lab
            .hg_out(&self.lab.repo, &["ls-tree", "HEAD", "--", path]);
        let text = String::from_utf8_lossy(&head.stdout).into_owned();
        let mode = text.split(' ').next().unwrap_or_default();
        let known = matches!(mode, "100644" | "100755");
        if known { mode } else { "100644" }.to_owned()
    }

    /// NOTHING since `before`.
    pub fn nothing(&self, up: &CatchUp, before: &State, what: &str) {
        assert_eq!(up.events, Vec::new(), "{what}: events");
        assert!(!up.stopped, "{what}");
        let after = self.state();
        same_snap(
            &before.folder.git,
            &after.folder.git,
            &format!("{what}: .git"),
        );
        assert_eq!(&after, before, "{what}: NOTHING");
    }

    /// OPEN that must end in NOTHING.
    pub fn catches_nothing(&self, what: &str) {
        let before = self.state();
        self.nothing(&self.catch(), &before, what);
    }

    /// SKIP by its one event, its record stored last.
    pub fn is_skip(&self, up: &CatchUp, reason: &str, detail: Option<&str>, paths: &[&str]) {
        let [event] = &up.events[..] else {
            panic!("one event: {:?}; records {:?}", up.events, self.kinds())
        };
        assert!(!up.stopped);
        let event = json!(event);
        assert_eq!(event["type"], json!("catchUpSkipped"), "{event}");
        assert_eq!(event["reason"], json!(reason), "{event}");
        assert_eq!(event.get("detail"), detail.map(|d| json!(d)).as_ref());
        let paths = (!paths.is_empty()).then(|| json!(paths));
        assert_eq!(event.get("paths"), paths.as_ref(), "{event}");
        assert_eq!(event["since"], json!(self.since()), "since");
        assert_eq!(
            self.kinds().last().map(String::as_str),
            Some("catchUpSkipped")
        );
        let record = self.last("catchUpSkipped");
        for field in ["reason", "detail", "paths", "since", "at"] {
            assert_eq!(record.get(field), event.get(field), "{field}");
        }
        assert!(!self.has_own_ref(), "a stray ref");
    }

    /// The time of the record that stored the latest base, else the copy's own.
    pub fn since(&self) -> String {
        let last = self
            .tasks()
            .into_iter()
            .rfind(|r| matches!(r["type"].as_str(), Some("broughtBack" | "caughtUp")));
        last.map_or_else(
            || self.lab.record(&self.chat).created_at,
            |r| r["at"].as_str().expect("at").to_owned(),
        )
    }

    /// OPEN that must end in SKIP with the copy as it was.
    pub fn skips(&self, reason: &str, detail: Option<&str>, paths: &[&str]) {
        let before = self.copy();
        let up = self.catch();
        self.is_skip(&up, reason, detail, paths);
        assert_eq!(self.copy(), before, "{reason}: the copy");
    }

    /// OPEN that must end in ELSEWHERE.
    pub fn elsewhere(&self, what: &str) {
        let before = self.copy();
        let up = self.catch();
        self.is_elsewhere(&up, what);
        assert_eq!(self.copy(), before, "{what}: the copy");
    }

    pub fn is_elsewhere(&self, up: &CatchUp, what: &str) {
        let [event] = &up.events[..] else {
            panic!("{what}: one event: {:?}", up.events)
        };
        let event = json!(event);
        assert_eq!(event["type"], json!("folderBranch"), "{what}: {event}");
        let here = self.place();
        assert_eq!(event["branch"], json!(here.branch), "{what}");
        assert_eq!(event["headCommit"], json!(here.head_commit), "{what}");
        let record = self.last("folderBranch");
        assert_eq!(record["branch"], json!(here.branch), "{what}");
        assert_eq!(record["headCommit"], json!(here.head_commit), "{what}");
        assert!(!self.has_own_ref(), "{what}: a stray ref");
    }

    /// HELD-B for a chat of `chat`'s branch.
    pub fn is_held_b(&self, o: &BringOutcome, ids: &[&str], chat: &BranchAt) -> Held {
        let BringOutcome::Held(h) = o else {
            panic!("expected held, got {o:?}")
        };
        assert_eq!(h.reason, R::OtherBranch, "{h:?}");
        assert_eq!(h.task_ids, s(ids));
        assert!(h.clashes.is_none() && h.total.is_none());
        let here = self.place();
        assert_eq!(h.branches, Some((here.clone(), chat.clone())));
        let record = self.last("bringBackHeld");
        assert_eq!(record["reason"], json!("otherBranch"));
        assert_eq!(record["folderBranch"], json!(here));
        assert_eq!(record["chatBranch"], json!(chat));
        assert_eq!(record["chatBranchGone"], json!(h.branch_gone));
        assert_eq!(o.event().is_none(), h.repeat, "an event only when stored");
        if let Some(event) = o.event() {
            let event = json!(event);
            assert_eq!(event["folderBranch"], json!(here));
            assert_eq!(event["chatBranch"], json!(chat));
            let gone = event["chatBranchGone"].as_bool();
            assert_eq!(gone.unwrap_or(false), h.branch_gone);
        }
        self.no_backup_folder("HELD-B");
        h.clone()
    }

    /// The copy's commit has every file of the folder but `except`, and nothing else but `extra`.
    pub fn mirrors(&self, except: &[&str], extra: &[&str], what: &str) {
        let listed = self.lab.hg_raw(
            &self.lab.repo,
            &["ls-files", "-z", "-co", "--exclude-standard"],
        );
        let here: BTreeMap<String, String> = listed
            .split('\0')
            .filter(|p| !p.is_empty() && !except.contains(p))
            .filter_map(|p| Some((p.to_owned(), self.mine(p)?)))
            .collect();
        let copy: BTreeMap<String, String> = self
            .lab
            .tree(&self.clone, "HEAD")
            .into_iter()
            .filter(|(p, _)| !except.contains(&p.as_str()) && !extra.contains(&p.as_str()))
            .map(|(p, (_, blob))| (p, blob))
            .collect();
        assert_eq!(copy, here, "{what}: the copy against the folder");
    }

    /// The commit the next task starts at.
    pub fn next_start(&self) -> Option<String> {
        let record = self.lab.record(&self.chat);
        svapna_agent::task::next_start_commit(&self.tasks(), record.start_base())
    }

    /// Discards the open task `id`.
    pub fn discard(&self, id: &str, start: &str) {
        workspace::discard_task(
            &self.lab.env,
            &self.lab.store,
            &self.chat,
            Some(start),
            None,
        )
        .expect("discard");
        self.append(
            &json!({ "type": "discarded", "taskId": id, "startCommit": start, "by": "user" }),
        );
    }
}
