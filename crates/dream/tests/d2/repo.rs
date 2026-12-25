//! CL and CO: a task's own commits and the user's, in real repos or in a model that answers as git does, and one look over all of them.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_dream::{
    CorrectedBy, Days, Facts, HistoryGit, Label, LedgerState, Looked, finalize, look,
};
use svapna_store::ChatId;
use svapna_store::git::history::{History, Oid};
use svapna_store::git::modes::{GitError, GuardedGit};
use svapna_store::git::run::Cancel;

use crate::h::{Files, files_below, fixture_env, put, real_inner, slash};
use crate::lab::time;
use crate::rec::*;

pub const NONE: Option<CorrectedBy> = None;
pub const UNDONE: Option<CorrectedBy> = Some(CorrectedBy::Undone);
pub const OLD_LINES: Option<CorrectedBy> = Some(CorrectedBy::OldLines);

/// TL's times for the user's commits: C0, U1, U2 and so on.
pub const C0: &str = "2026-12-13T10:00:00Z";
pub const U1: &str = "2026-12-14T10:00:00Z";
pub const BROUGHT: &str = "2026-12-14T09:00:05Z";

/// P0's line 4 and 6, and P1's.
pub const H4: [&str; 2] = [
    "    sum += item.price;",
    "    sum += item.price * item.quantity;",
];
pub const H6: [&str; 2] = ["  return sum;", "  return Math.round(sum * 100) / 100;"];

pub const PRICE: &str = "src/price.ts";
pub const ORDER: &str = "src/order.ts";
pub const DISCOUNT: &str = "src/discount.ts";

pub const INS: &str = "  if (order.items.length === 0) {\n    log.warn(\"empty order\", order.id);\n    return;\n  }\n";
pub const DISC: &str = "export function discount(total: number, code: string): number {\n  const rate = rates.get(code) ?? 0;\n  if (rate > 0.5) {\n    throw new RangeError(\"rate too high\");\n  }\n  return total * (1 - rate);\n}\n";

/// `src/price.ts` with these lines 4 and 6.
pub fn price(four: &str, six: &str) -> String {
    format!(
        "export function total(items: Item[]): number {{\n  let sum = 0;\n  for (const item of items) {{\n{four}\n  }}\n{six}\n}}\n\nexport const currency = \"EUR\";\n"
    )
}

/// `src/order.ts` with this in the middle of `save`.
pub fn order(middle: &str) -> String {
    format!(
        "export function save(order: Order) {{\n  validate(order);\n{middle}  db.insert(order);\n}}\n\nexport function load(id: string) {{\n  return db.find(id);\n}}\n"
    )
}

/// Every file of a commit.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Tree(pub BTreeMap<String, Vec<u8>>);

impl Tree {
    pub fn of(path: &str, text: impl AsRef<[u8]>) -> Self {
        Self::default().with(path, text)
    }

    pub fn with(&self, path: &str, text: impl AsRef<[u8]>) -> Self {
        let mut tree = self.clone();
        tree.0.insert(path.to_owned(), text.as_ref().to_vec());
        tree
    }

    pub fn without(&self, path: &str) -> Self {
        let mut tree = self.clone();
        tree.0.remove(path).expect("a file to remove");
        tree
    }

    /// The file's text with one piece changed.
    pub fn swap(&self, path: &str, from: &str, to: &str) -> Self {
        let text = std::str::from_utf8(&self.0[path]).expect("text");
        assert_eq!(text.matches(from).count(), 1, "{from:?} in {text}");
        self.with(path, text.replacen(from, to, 1))
    }

    fn changed(&self, to: &Self) -> Vec<String> {
        let all = self.0.keys().chain(to.0.keys());
        let mut all: Vec<String> = all
            .filter(|p| self.0.get(*p) != to.0.get(*p))
            .cloned()
            .collect();
        all.sort();
        all.dedup();
        all
    }
}

pub fn p0() -> Tree {
    Tree::of(PRICE, price(H4[0], H6[0]))
}

pub fn p1() -> Tree {
    Tree::of(PRICE, price(H4[1], H6[1]))
}

pub fn o0() -> Tree {
    Tree::of(ORDER, order(""))
}

pub fn o1() -> Tree {
    Tree::of(ORDER, order(INS))
}

/// One of the user's commits.
#[derive(Clone)]
pub struct Commit {
    pub tree: Tree,
    /// The commit date, and the author date.
    pub at: [String; 2],
    /// Its first parent, by its place in the row; `None` for a root.
    pub from: Option<usize>,
    pub merged: Option<usize>,
    pub message: String,
}

/// A task of svapna's.
#[derive(Clone)]
pub struct Job {
    pub before: Option<Tree>,
    pub after: Tree,
    pub ended: String,
    pub how: &'static str,
    pub runs: &'static str,
    /// When, and the user's commit that was `HEAD` then.
    pub brought: Option<(String, usize)>,
    /// Which chat and which project of the row.
    pub chat: usize,
    pub project: usize,
    /// Changes the bring-back record.
    pub edit: Option<Rc<dyn Fn(&mut Value)>>,
    pub want: Option<CorrectedBy>,
}

/// One row of a table, in a project and on a branch of its own.
#[derive(Clone)]
pub struct Row {
    pub name: String,
    pub jobs: Vec<Job>,
    pub commits: Vec<Commit>,
    /// The commit the branch ends at; the last when `None`.
    pub tip: Option<usize>,
    /// The user's repo it is in.
    pub repo: usize,
    /// Whether its projects were worked on after the 14th, so that the windows close on the 17th.
    pub busy: bool,
}

/// The time of the user's `n`th commit, C0 being 0.
pub fn at_commit(n: usize) -> String {
    match n {
        0 => C0.to_owned(),
        1 => U1.to_owned(),
        n => format!(
            "2026-12-15T{:02}:{:02}:00Z",
            10 + (n - 2) / 60,
            (n - 2) % 60
        ),
    }
}

impl Row {
    /// TK1 from one tree to another, brought back on C0 and committed by the user as U1.
    pub fn new(name: impl Into<String>, before: &Tree, after: &Tree) -> Self {
        let row = Self {
            name: name.into(),
            jobs: vec![Job {
                before: Some(before.clone()),
                after: after.clone(),
                ended: ENDED.to_owned(),
                how: "agent",
                runs: "P",
                brought: Some((BROUGHT.to_owned(), 0)),
                chat: 0,
                project: 0,
                edit: None,
                want: NONE,
            }],
            commits: Vec::new(),
            tip: None,
            repo: 0,
            busy: true,
        };
        row.user(before).user(after)
    }

    /// The user's next commit.
    pub fn user(self, tree: &Tree) -> Self {
        let at = at_commit(self.commits.len());
        self.user_at(&at, tree)
    }

    pub fn user_at(mut self, at: &str, tree: &Tree) -> Self {
        self.commits.push(Commit {
            tree: tree.clone(),
            at: [at, at].map(str::to_owned),
            from: self.commits.len().checked_sub(1),
            merged: None,
            message: "a commit".to_owned(),
        });
        self
    }

    /// The commit made last.
    pub fn last(&mut self) -> &mut Commit {
        self.commits.last_mut().expect("a commit")
    }

    /// What git should show of TK1.
    pub fn want(mut self, by: Option<CorrectedBy>) -> Self {
        self.jobs[0].want = by;
        self
    }

    /// One more task of svapna's, brought back 5 seconds after its end on the newest commit of the user.
    pub fn then(mut self, before: &Tree, after: &Tree, ended: &str) -> Self {
        let brought = format!("{}05Z", &ended[..ended.len() - 3]);
        self.jobs.push(Job {
            before: Some(before.clone()),
            after: after.clone(),
            ended: ended.to_owned(),
            brought: Some((brought, self.commits.len() - 1)),
            ..self.jobs[0].clone()
        });
        self.job().want = NONE;
        self
    }

    /// The task added last.
    pub fn job(&mut self) -> &mut Job {
        self.jobs.last_mut().expect("a task")
    }

    /// Changes the record of the last task's bring-back.
    pub fn record(mut self, change: impl Fn(&mut Value) + 'static) -> Self {
        self.job().edit = Some(Rc::new(change));
        self
    }

    pub fn edit(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }
}

/// The rows of a table with one task and one commit of the user's under test each.
pub fn rows<const N: usize>(all: [(&str, &Tree, &Tree, Tree, Option<CorrectedBy>); N]) -> Vec<Row> {
    let row = |(name, before, after, u2, want): (&str, &Tree, &Tree, Tree, _)| {
        Row::new(name, before, after).user(&u2).want(want)
    };
    all.into_iter().map(row).collect()
}

// Repos

/// Commits for one `git fast-import`.
#[derive(Default)]
pub struct Stream {
    text: Vec<u8>,
    marks: usize,
}

impl Stream {
    fn commit(&mut self, branch: &str, commit: &Commit, parents: &[usize]) -> usize {
        self.begin(branch, commit, parents);
        for (path, bytes) in &commit.tree.0 {
            let line = format!("M 100644 inline {path}\ndata {}\n", bytes.len());
            self.text.extend(line.bytes());
            self.text.extend(bytes);
            self.text.push(b'\n');
        }
        self.marks
    }

    /// The same with folders that the repo has already, as `M` lines.
    pub fn commit_of(
        &mut self,
        branch: &str,
        commit: &Commit,
        parents: &[usize],
        tree: &str,
    ) -> usize {
        self.begin(branch, commit, parents);
        self.text.extend(tree.bytes());
        self.marks
    }

    fn begin(&mut self, branch: &str, commit: &Commit, parents: &[usize]) {
        self.marks += 1;
        let who = "Fixture <fixture@example.test>";
        let [at, written] = [0, 1].map(|n| seconds(&commit.at[n]));
        let message = &commit.message;
        let mut head = format!(
            "commit refs/heads/{branch}\nmark :{}\nauthor {who} {written} +0000\ncommitter {who} {at} +0000\ndata {}\n{message}\n",
            self.marks,
            message.len()
        );
        for (mark, word) in parents.iter().zip(["from", "merge"]) {
            head.push_str(&format!("{word} :{mark}\n"));
        }
        head.push_str("deleteall\n");
        if parents.is_empty() {
            head.insert_str(0, &format!("reset refs/heads/{branch}\n"));
        }
        self.text.extend(head.bytes());
    }

    /// The commits' ids by their marks, from 1.
    pub fn import(&self, repo: &Path) -> Vec<String> {
        bones(repo);
        let input = repo.with_file_name("stream");
        put(&input, &self.text);
        let marks = repo.with_file_name("marks");
        let mut cmd = Command::new(real_inner());
        fixture_env(&mut cmd);
        cmd.arg(format!("--git-dir={}", repo.display()))
            .args(["fast-import", "--quiet", "--force"])
            .arg(format!("--export-marks={}", marks.display()))
            .stdin(std::fs::File::open(&input).expect("the stream"));
        let out = cmd.output().expect("fast-import");
        assert!(out.status.success(), "{out:?}");
        let text = std::fs::read_to_string(&marks).expect("marks");
        let mut ids: Vec<(usize, String)> = text.lines().map(mark).collect();
        ids.sort();
        ids.into_iter().map(|(_, id)| id).collect()
    }
}

fn mark(line: &str) -> (usize, String) {
    let (mark, id) = line.split_once(' ').expect("a mark");
    (mark[1..].parse().expect("a number"), id.to_owned())
}

/// An empty repo's git folder.
pub fn bones(repo: &Path) {
    put(&repo.join("HEAD"), "ref: refs/heads/none\n");
    put(
        &repo.join("config"),
        "[core]\n\trepositoryformatversion = 0\n\tfilemode = false\n\tbare = false\n\tautocrlf = false\n",
    );
    for folder in ["objects/info", "refs/heads"] {
        std::fs::create_dir_all(repo.join(folder)).expect("mkdir");
    }
}

/// The fixture's own git on a folder, by hand.
pub fn hg(dir: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new(real_inner());
    fixture_env(&mut cmd);
    cmd.env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
        .stdin(Stdio::null())
        .arg("-C")
        .arg(dir);
    let out = cmd.args(args).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim_end().to_owned()
}

fn seconds(at: &str) -> u64 {
    let since = time(at).duration_since(SystemTime::UNIX_EPOCH);
    since.expect("after 1970").as_secs()
}

// A model of git

/// A commit the model knows: when, what it holds, and its first parent.
struct Known {
    at: u64,
    tree: Tree,
    from: Option<String>,
}

/// Answers as git does, for text files on a line of commits.
#[derive(Default)]
pub struct Model {
    known: BTreeMap<String, Known>,
    branches: BTreeMap<String, String>,
}

impl Model {
    fn add(&mut self, branch: &str, commit: &Commit, from: Option<String>) -> String {
        let id = format!("{:040x}", self.known.len() + 1);
        self.branches.insert(branch.to_owned(), id.clone());
        let known = Known {
            at: seconds(&commit.at[0]),
            tree: commit.tree.clone(),
            from,
        };
        self.known.insert(id.clone(), known);
        id
    }

    fn patch(&self, id: &str, only: Option<&[String]>) -> Vec<u8> {
        let known = &self.known[id];
        let nothing = Tree::default();
        let before = known.from.as_ref().map(|from| &self.known[from].tree);
        patch(before.unwrap_or(&nothing), &known.tree, only)
    }

    fn entry(&self, id: &str, only: Option<&[String]>) -> Vec<u8> {
        let mut out = format!("\0{id} {}\n", self.known[id].at).into_bytes();
        let patch = self.patch(id, only);
        if !patch.is_empty() {
            out.push(b'\n');
            out.extend(patch);
        }
        out
    }

    /// The commits after `head` up to `tip`, newest first; `None` when `head` isn't behind it.
    fn line(&self, head: &str, tip: &str) -> Option<Vec<&str>> {
        let mut all = Vec::new();
        let mut at = Some(tip);
        while let Some(id) = at {
            let (id, known) = self.known.get_key_value(id)?;
            if id == head {
                return Some(all);
            }
            all.push(id.as_str());
            at = known.from.as_deref();
        }
        None
    }

    fn answer(&self, ask: &History<'_>) -> Option<Vec<u8>> {
        match ask {
            History::Change { from, to } => {
                let nothing = Tree::default();
                let from = from.map(|from| &self.known[from.as_str()].tree);
                let to = &self.known[to.as_str()].tree;
                Some(patch(from.unwrap_or(&nothing), to, None))
            }
            History::Tip(branch) => {
                let id = self.branches.get(&branch_text(branch))?;
                Some(format!("{id}\n").into_bytes())
            }
            History::IsBehind { commit, tip } => {
                self.line(commit.as_str(), tip.as_str()).map(|_| Vec::new())
            }
            History::Since { head, tip, paths } => {
                let paths = path_texts(paths);
                let all = self.line(head.as_str(), tip.as_str())?;
                let touches = |id: &&str| !self.patch(id, Some(&paths)).is_empty();
                let all = all.into_iter().filter(touches).take(501);
                Some(all.flat_map(|id| self.entry(id, Some(&paths))).collect())
            }
            History::One(id) => Some(self.entry(id.as_str(), None)),
        }
    }
}

/// A branch's name, as its debug form gives it.
pub fn branch_text(branch: &svapna_store::git::history::BranchName) -> String {
    let text = format!("{branch:?}");
    let (_, rest) = text.split_once('"').expect("a quoted name");
    rest.rsplit_once('"').expect("a quoted name").0.to_owned()
}

/// The paths of a question, as their debug form gives them.
pub fn path_texts(paths: &svapna_store::git::history::RepoPaths) -> Vec<String> {
    let text = format!("{paths:?}");
    let parts = text.split('"').skip(1).step_by(2);
    parts.map(str::to_owned).collect()
}

/// `git diff -U0` from one tree to another, for text files.
pub fn patch(before: &Tree, after: &Tree, only: Option<&[String]>) -> Vec<u8> {
    let mut out = Vec::new();
    for path in before.changed(after) {
        if only.is_some_and(|only| !only.contains(&path)) {
            continue;
        }
        let (old, new) = (before.0.get(&path), after.0.get(&path));
        let mark = match (old, new) {
            (None, _) => "new file mode 100644\n",
            (_, None) => "deleted file mode 100644\n",
            _ => "",
        };
        let name = |side: &str, there: bool| {
            if there {
                format!("{side}/{path}")
            } else {
                "/dev/null".to_owned()
            }
        };
        let hunks = hunks(
            old.map_or(&[][..], Vec::as_slice),
            new.map_or(&[][..], Vec::as_slice),
        );
        out.extend(format!("diff --git a/{path} b/{path}\n{mark}index 1..2\n").bytes());
        if !hunks.is_empty() {
            let names = (name("a", old.is_some()), name("b", new.is_some()));
            out.extend(format!("--- {}\n+++ {}\n", names.0, names.1).bytes());
            out.extend(hunks);
        }
    }
    out
}

fn lines(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|b| *b == b'\n').collect()
}

/// The hunks between two texts, over their longest common lines.
fn hunks(old: &[u8], new: &[u8]) -> Vec<u8> {
    let (old, new) = (lines(old), lines(new));
    let mut best = vec![vec![0_u32; new.len() + 1]; old.len() + 1];
    for a in (0..old.len()).rev() {
        for b in (0..new.len()).rev() {
            best[a][b] = if old[a] == new[b] {
                best[a + 1][b + 1] + 1
            } else {
                best[a + 1][b].max(best[a][b + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < old.len() || b < new.len() {
        if a < old.len() && b < new.len() && old[a] == new[b] {
            (a, b) = (a + 1, b + 1);
            continue;
        }
        let (from_a, from_b) = (a, b);
        while (a < old.len() || b < new.len())
            && !(a < old.len() && b < new.len() && old[a] == new[b])
        {
            if b == new.len() || (a < old.len() && best[a + 1][b] >= best[a][b + 1]) {
                a += 1;
            } else {
                b += 1;
            }
        }
        let range = |from: usize, to: usize| match to - from {
            0 => format!("{from},0"),
            1 => format!("{}", from + 1),
            n => format!("{},{n}", from + 1),
        };
        out.extend(format!("@@ -{} +{} @@\n", range(from_a, a), range(from_b, b)).bytes());
        for (mark, side) in [(b'-', &old[from_a..a]), (b'+', &new[from_b..b])] {
            for line in side {
                out.push(mark);
                out.extend(*line);
                if !line.ends_with(b"\n") {
                    out.extend(b"\n\\ No newline at end of file\n");
                }
            }
        }
    }
    out
}

// One look over every row

/// A question as it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// G1 to G5.
    pub form: &'static str,
    /// The folder whose repo was asked.
    pub of: PathBuf,
    /// The ids and names in it, in order.
    pub with: Vec<String>,
    pub limit: Duration,
}

pub type Answer = Result<Option<Vec<u8>>, GitError>;
pub type Failing<'a> = Box<dyn Fn(usize, &Asked) -> Option<Answer> + 'a>;

/// The git a look asks: real or the model, with a note of each question, answers that fail, and a clock that moves.
pub struct Asking<'a> {
    pub git: &'a dyn HistoryGit,
    pub asked: RefCell<Vec<Asked>>,
    /// What to answer instead, by the count of questions so far and the question.
    pub fails: Failing<'a>,
    pub after: Box<dyn Fn(&Asked) + 'a>,
}

impl HistoryGit for Model {
    fn history(
        &self,
        _: &Path,
        ask: &History<'_>,
        _: Duration,
        _: &dyn Cancel,
    ) -> Result<Option<Vec<u8>>, GitError> {
        Ok(self.answer(ask))
    }
}

impl<'a> Asking<'a> {
    pub fn new(git: &'a dyn HistoryGit) -> Self {
        Self {
            git,
            asked: RefCell::default(),
            fails: Box::new(|_, _| None),
            after: Box::new(|_| ()),
        }
    }

    pub fn failing(mut self, fails: impl Fn(usize, &Asked) -> Option<Answer> + 'a) -> Self {
        self.fails = Box::new(fails);
        self
    }

    pub fn after(mut self, act: impl Fn(&Asked) + 'a) -> Self {
        self.after = Box::new(act);
        self
    }

    pub fn forms(&self) -> Vec<&'static str> {
        self.asked.borrow().iter().map(|asked| asked.form).collect()
    }
}

impl HistoryGit for Asking<'_> {
    fn history(
        &self,
        git_dir: &Path,
        ask: &History<'_>,
        limit: Duration,
        cancel: &dyn Cancel,
    ) -> Result<Option<Vec<u8>>, GitError> {
        let id = |id: &Oid| id.as_str().to_owned();
        let (form, with) = match ask {
            History::Change { from, to } => (
                "G1",
                from.iter().map(|from| id(from)).chain([id(to)]).collect(),
            ),
            History::Tip(branch) => ("G2", vec![branch_text(branch)]),
            History::IsBehind { commit, tip } => ("G3", vec![id(commit), id(tip)]),
            History::Since { head, tip, paths } => {
                let ids = [id(head), id(tip)].into_iter();
                ("G4", ids.chain(path_texts(paths)).collect())
            }
            History::One(commit) => ("G5", vec![id(commit)]),
        };
        assert!(git_dir.ends_with(".git"), "{}", git_dir.display());
        let asked = Asked {
            form,
            of: git_dir.parent().expect("a folder").to_owned(),
            with,
            limit,
        };
        let count = self.asked.borrow().len();
        self.asked.borrow_mut().push(asked.clone());
        let instead = (self.fails)(count, &asked);
        let answer = instead.unwrap_or_else(|| self.git.history(git_dir, ask, limit, cancel));
        (self.after)(&asked);
        answer
    }
}

/// A cancel that never comes.
#[derive(Debug)]
pub struct Never;

impl Cancel for Never {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// The tasks and commits of every row on one PC, ready for a look.
pub struct Bench {
    pub pc: Pc,
    pub rows: Vec<Row>,
    pub state: LedgerState,
    /// The user's commits by row, and svapna's by row and task: its start and its commit.
    pub ids: Vec<Vec<String>>,
    pub own: Vec<Vec<[Option<String>; 2]>>,
    pub chats: Vec<Vec<ChatId>>,
    pub model: Option<Model>,
    dir: PathBuf,
}

/// What a look gave for one task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub by: Option<CorrectedBy>,
    pub looked: bool,
    pub label: Option<Label>,
}

impl Bench {
    /// In real repos.
    pub fn real(label: &str, rows: Vec<Row>) -> Self {
        Self::on(Pc::new(label), rows, false)
    }

    /// Without git.
    pub fn model(label: &str, rows: Vec<Row>) -> Self {
        Self::on(Pc::new(label), rows, true)
    }

    pub fn on(pc: Pc, rows: Vec<Row>, model: bool) -> Self {
        let dir = pc.nights.home.lab.dir.join("repos");
        let mut bench = Self {
            pc,
            rows,
            state: LedgerState::default(),
            ids: Vec::new(),
            own: Vec::new(),
            chats: Vec::new(),
            model: model.then(Model::default),
            dir,
        };
        bench.commit();
        for n in 0..bench.rows.len() {
            bench.write(n);
        }
        bench
    }

    /// The user's checkout of a row, and svapna's clone.
    pub fn checkout(&self, row: usize) -> PathBuf {
        self.dir.join(format!("co{}", self.rows[row].repo))
    }

    pub fn clone(&self) -> PathBuf {
        self.dir.join("cl")
    }

    pub fn branch(row: usize) -> String {
        format!("row/{row}")
    }

    pub fn task(row: usize, job: usize) -> String {
        tk(100_000 + row * 100 + job)
    }

    pub fn project(row: usize, project: usize) -> String {
        row_project(row * 10 + project + 1)
    }

    fn commit(&mut self) {
        let start = |tree: &Tree| Commit {
            tree: tree.clone(),
            at: [C0, C0].map(str::to_owned),
            from: None,
            merged: None,
            message: "svapna".to_owned(),
        };
        let mut lines = Vec::new();
        for (n, row) in self.rows.iter().enumerate() {
            for (m, job) in row.jobs.iter().enumerate() {
                let mut line: Vec<Commit> = job.before.iter().map(start).collect();
                let from = line.len().checked_sub(1);
                line.push(Commit {
                    from,
                    ..start(&job.after)
                });
                lines.push((usize::MAX, format!("job/{n}/{m}"), line));
            }
            lines.push((row.repo, Self::branch(n), row.commits.clone()));
        }
        let mut found: Vec<Vec<String>> = vec![Vec::new(); lines.len()];
        if let Some(model) = &mut self.model {
            for ((_, branch, line), ids) in lines.iter().zip(&mut found) {
                for commit in line {
                    let from = commit.from.map(|from| ids[from].clone());
                    ids.push(model.add(branch, commit, from));
                }
            }
            let mut repos: Vec<PathBuf> = (0..self.rows.len()).map(|n| self.checkout(n)).collect();
            repos.push(self.clone());
            for repo in repos {
                std::fs::create_dir_all(repo.join(".git")).expect("mkdir");
            }
        } else {
            let mut repos: BTreeMap<usize, Stream> = BTreeMap::new();
            let mut marks = Vec::new();
            for (repo, branch, line) in &lines {
                let stream = repos.entry(*repo).or_default();
                let mut own: Vec<usize> = Vec::new();
                for commit in line {
                    let parents = commit.from.iter().chain(&commit.merged);
                    let parents: Vec<usize> = parents.map(|n| own[*n]).collect();
                    own.push(stream.commit(branch, commit, &parents));
                }
                marks.push((*repo, own));
            }
            let name = |repo: usize| match repo {
                usize::MAX => "cl".to_owned(),
                n => format!("co{n}"),
            };
            let ids: BTreeMap<usize, Vec<String>> = repos
                .iter()
                .map(|(repo, stream)| {
                    (
                        *repo,
                        stream.import(&self.dir.join(name(*repo)).join(".git")),
                    )
                })
                .collect();
            for ((repo, own), found) in marks.iter().zip(&mut found) {
                *found = own.iter().map(|mark| ids[repo][mark - 1].clone()).collect();
            }
        }
        let mut found = found.into_iter();
        for row in &self.rows {
            let mut own = Vec::new();
            for _ in &row.jobs {
                let mut line = found.next().expect("a line");
                let commit = line.pop();
                own.push([line.pop(), commit]);
            }
            self.own.push(own);
            self.ids.push(found.next().expect("a line"));
        }
        for n in 0..self.rows.len() {
            let row = &self.rows[n];
            let tip = row.tip.unwrap_or(row.commits.len() - 1);
            let (branch, id) = (Self::branch(n), self.ids[n][tip].clone());
            self.point(n, &branch, &id);
        }
    }

    /// Makes the branch end at this commit.
    pub fn point(&mut self, row: usize, branch: &str, id: &str) {
        if let Some(model) = &mut self.model {
            model.branches.insert(branch.to_owned(), id.to_owned());
        } else {
            let file = self.checkout(row).join(".git/refs/heads").join(branch);
            put(&file, format!("{id}\n"));
        }
    }

    /// The model, to change it.
    pub fn git(&self) -> &Model {
        self.model.as_ref().expect("a model")
    }

    fn write(&mut self, n: usize) {
        let row = self.rows[n].clone();
        let mut chats: Vec<ChatId> = Vec::new();
        for (m, job) in row.jobs.iter().enumerate() {
            let project = Self::project(n, job.project);
            let worked = days(&["2026-12-15", "2026-12-16", "2026-12-17"]);
            if row.busy {
                self.state.days.insert(prj(&project), Days(worked));
            }
            if chats.len() <= job.chat {
                let chat = self.pc.chat(&project);
                self.place(&chat, &self.clone(), &self.checkout(n));
                chats.push(chat);
            }
            let chat = &chats[job.chat];
            let id = Self::task(n, m);
            let [start, commit] = &self.own[n][m];
            let started = format!("{}T00:30:00Z", &job.ended[..10]);
            let times = [started.as_str(), job.ended.as_str()];
            self.pc
                .task_with(chat, &id, times, job.how, job.runs, |record| {
                    if record["commit"].is_string() {
                        record["startCommit"] = json!(start);
                        record["commit"] = json!(commit);
                    }
                });
            if let Some((at, head)) = &job.brought {
                let mut record = json!({
                    "type": "broughtBack", "taskIds": [id], "branch": Self::branch(n),
                    "headCommit": self.ids[n].get(*head), "hashes": {}, "at": at,
                    "paths": job.before.clone().unwrap_or_default().changed(&job.after),
                });
                if let Some(edit) = &job.edit {
                    edit(&mut record);
                }
                self.pc.record(chat, record);
            }
        }
        self.chats.push(chats);
    }

    /// Where a chat's clone and the user's checkout are.
    pub fn place(&self, chat: &ChatId, clone: &Path, checkout: &Path) {
        let record = json!({
            "kind": "clone", "state": "ready", "createdAt": STARTED,
            "path": clone.display().to_string(), "checkout": checkout.display().to_string(),
        });
        let record = serde_json::from_value(record).expect("a workspace record");
        self.pc
            .store
            .write_workspace(chat, &record)
            .expect("workspace");
    }

    pub fn facts(&self, now: &str) -> Facts {
        self.pc.clock.set(now);
        Facts::read(&self.pc.reopened(), &self.state, &*self.pc.clock).expect("the facts")
    }

    pub fn guarded(&self) -> GuardedGit {
        let home = self.pc.root().to_path_buf();
        GuardedGit::new(Some(real_inner()), home, self.pc.clock.clone())
    }

    pub fn look_with(&self, facts: &Facts, git: &dyn HistoryGit, cancel: &dyn Cancel) -> Looked {
        let store = self.pc.reopened();
        look(&store, &self.state, facts, git, &*self.pc.clock, cancel)
    }

    /// One look at `now` with the bench's own git; both repos stay as they are.
    pub fn look(&self, now: &str) -> Looked {
        let facts = self.facts(now);
        if let Some(model) = &self.model {
            return self.look_with(&facts, model, &Never);
        }
        let before = self.repos();
        let looked = self.look_with(&facts, &self.guarded(), &Never);
        assert!(before == self.repos(), "a repo changed");
        looked
    }

    pub fn repos(&self) -> Files {
        let mut all = files_below(&self.dir);
        all.sort();
        all
    }

    /// What the look and the label at `now` say of every task.
    pub fn found(&self, now: &str, looked: &Looked) -> Vec<Vec<Found>> {
        let facts = self.facts(now);
        let evidence = &looked.evidence;
        let night = finalize(
            &self.state,
            &facts,
            evidence,
            &all_read(&facts),
            &*self.pc.clock,
        );
        let of = |id: String| {
            let mut all = evidence.undone.iter().filter(|(task, _)| *task == id);
            let by = all.next().map(|(_, by)| *by);
            assert_eq!(all.next(), None, "{id} twice");
            Found {
                by,
                looked: evidence.looked.contains_key(&id),
                label: label_of(&night, &id),
            }
        };
        let rows = self.rows.iter().enumerate();
        rows.map(|(n, row)| (0..row.jobs.len()).map(|m| of(Self::task(n, m))).collect())
            .collect()
    }

    /// Checks every task's evidence, that it was looked at, and its label; only the windows of tasks of the 14th are over.
    pub fn check(&self, looked: &Looked) {
        let found = self.found(NOW, looked);
        let mut wrong = Vec::new();
        for (row, found) in self.rows.iter().zip(found) {
            for (n, (job, found)) in row.jobs.iter().zip(found).enumerate() {
                let label = match (job.how, job.want) {
                    ("abandoned", _) => Label::Abandoned,
                    ("discarded", _) => Label::Discarded,
                    (_, Some(_)) => Label::Corrected,
                    _ => Label::PassedFirst,
                };
                let want = Found {
                    by: job.want,
                    looked: job.brought.is_some(),
                    label: job.ended.starts_with("2026-12-14").then_some(label),
                };
                if found != want {
                    wrong.push(format!("{} TK{}: {found:?}, not {want:?}", row.name, n + 1));
                }
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }
}

/// One night's look over the rows in real repos, each checked.
pub fn judge(label: &str, rows: Vec<Row>) {
    let bench = Bench::real(label, rows);
    bench.check(&bench.look(NOW));
}

/// A `file:` address of a folder.
pub fn address(folder: &Path) -> String {
    format!("file:///{}", slash(folder))
}
