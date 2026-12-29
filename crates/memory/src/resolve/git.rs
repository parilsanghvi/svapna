//! The seven git calls the resolver makes, and what it takes from their answers (M2 GR3 to GR8).

use std::cell::{Cell, OnceCell};
use std::collections::{BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fmt, fs};

use svapna_store::git::GuardCheck;
use svapna_store::git::modes::{GitError, GlobalConfig, GuardedCall, GuardedGit};
use svapna_store::git::run::{Cancel, Out, READ_TIMEOUT};

use crate::check::{Unchecked, commit_ok, is_branch};

const HEADS: &str = "refs/heads/";
const ORIGIN: &str = "refs/remotes/origin/";
const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";

/// One read of a checkout.
#[derive(Clone, Copy)]
pub struct CheckoutRead<'a> {
    /// The checkout's `.git`.
    pub git_dir: &'a Path,
    /// The subcommand and what follows it.
    pub args: &'a [&'a str],
    /// All of stdin; closed when absent.
    pub stdin: Option<&'a [u8]>,
    /// Its time limit.
    pub limit: Duration,
    /// Gives it up.
    pub cancel: &'a dyn Cancel,
}

/// Runs the resolver's reads; [`GuardedGit`] is the real one (M2-A9).
pub trait CheckoutGit: Send + Sync {
    /// Runs one read in Checkout mode, with no config but the checkout's own (GR1).
    /// # Errors
    /// A [`GitError`]; a non-zero exit is one too.
    fn read(&self, read: CheckoutRead<'_>) -> Result<Out, GitError>;
}

impl CheckoutGit for GuardedGit {
    fn read(&self, read: CheckoutRead<'_>) -> Result<Out, GitError> {
        let cancel = GivenUp(read.cancel);
        let mut call = GuardedCall::new(read.args)
            .timeout(read.limit)
            .cancel(Some(&cancel));
        if let Some(stdin) = read.stdin {
            call = call.stdin(stdin);
        }
        self.checkout(read.git_dir, GlobalConfig::Off, call)
    }
}

#[derive(Debug)]
struct GivenUp<'a>(&'a dyn Cancel);

impl Cancel for GivenUp<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

/// What V1 printed for one name.
pub(super) enum Answer {
    Missing,
    Object {
        id: String,
        kind: String,
    },
    /// Nothing svapna takes for an answer (TQ21).
    Odd,
}

pub(super) type Answers = HashMap<String, Answer>;

/// What a commit has at a path.
pub(super) enum Place {
    /// A file, with its blob's id.
    File(String),
    Folder,
    NoCommit,
    Missing,
    Unchecked(Unchecked),
}

/// One request's reads of one checkout.
pub(super) struct Look<'a> {
    git: &'a dyn CheckoutGit,
    git_dir: PathBuf,
    deadline: Instant,
    cancel: &'a dyn Cancel,
    /// Why a path may be missing here although the commit has it (GR7).
    hides: OnceCell<Option<Unchecked>>,
    processes: Cell<usize>,
}

fn commit_name(name: &str) -> String {
    format!("{name}^{{commit}}")
}

fn path_name(commit: &str, path: &str) -> String {
    format!("{commit}:{path}")
}

/// Adds what V1 has to be asked for [`Look::place`].
pub(super) fn add_place(names: &mut BTreeSet<String>, commit: &str, path: &str) {
    names.insert(commit_name(commit));
    names.insert(path_name(commit, path));
}

pub(super) fn add_ref(names: &mut BTreeSet<String>, name: &str) {
    names.insert(commit_name(name));
}

pub(super) fn branch_ref(branch: &str) -> String {
    format!("{HEADS}{branch}")
}

/// The branch that a ref is, here or at the remote.
pub(super) fn branch_of(name: &str) -> Option<String> {
    let branch = name
        .strip_prefix(HEADS)
        .or_else(|| name.strip_prefix(ORIGIN));
    branch.map(ToOwned::to_owned)
}

/// The branch a one-line answer names under `folder`, when svapna may use that name.
fn named_under(folder: &str, out: &[u8]) -> Option<String> {
    let line = std::str::from_utf8(out).ok()?.strip_suffix('\n')?;
    let name = line.strip_prefix(folder)?;
    is_branch(name).then(|| name.to_owned())
}

/// Whether git may have read this name, of a missing ref, as `git describe`'s output, which ends in the commit's own id (ST3).
fn is_described(name: &str, id: &str) -> bool {
    let abbreviated = name.rsplit_once("-g").map(|(_, hex)| hex);
    abbreviated.is_some_and(|hex| hex.len() >= 4 && id.starts_with(&hex.to_ascii_lowercase()))
}

/// The commit a ref names; `None` when there is no such ref.
pub(super) fn tip(answers: &Answers, name: &str) -> Result<Option<String>, Unchecked> {
    match answers.get(&commit_name(name)) {
        Some(Answer::Object { id, kind }) if kind == "commit" => Ok(Some(id.clone())),
        Some(Answer::Odd) | None => Err(Unchecked::GitFailed),
        Some(_) => Ok(None),
    }
}

impl<'a> Look<'a> {
    /// Ready to read the repo in `folder`; no process has started yet (GR3).
    pub(super) fn new(
        git: &'a dyn CheckoutGit,
        folder: &Path,
        deadline: Instant,
        cancel: &'a dyn Cancel,
    ) -> Result<Self, Unchecked> {
        let git_dir = folder.join(".git");
        match fs::symlink_metadata(&git_dir) {
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Err(Unchecked::NotGit)
            }
            _ => Ok(Self {
                git,
                git_dir,
                deadline,
                cancel,
                hides: OnceCell::new(),
                processes: Cell::new(0),
            }),
        }
    }

    pub(super) fn processes(&self) -> usize {
        self.processes.get()
    }

    /// Runs one call and gives its stdout; `None` when it exits with 1 and says nothing.
    fn run(&self, args: &[&str], stdin: Option<&[u8]>) -> Result<Option<Vec<u8>>, Unchecked> {
        if self.cancel.is_cancelled() {
            return Err(Unchecked::Cancelled);
        }
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Unchecked::TimedOut);
        }
        let ran = self.git.read(CheckoutRead {
            git_dir: &self.git_dir,
            args,
            stdin,
            limit: left.min(READ_TIMEOUT),
            cancel: self.cancel,
        });
        let started = !matches!(
            ran,
            Err(GitError::NotFound
                | GitError::TooOld
                | GitError::NotAllowed
                | GitError::Guard { .. })
        );
        self.processes
            .set(self.processes.get() + usize::from(started));
        match ran {
            Ok(out) => Ok(Some(out.stdout)),
            Err(GitError::Exit {
                code: Some(1),
                stderr_head,
            }) if stderr_head.is_empty() => Ok(None),
            Err(GitError::NotFound) => Err(Unchecked::GitMissing),
            Err(GitError::TooOld) => Err(Unchecked::GitTooOld),
            Err(GitError::TimedOut) => Err(Unchecked::TimedOut),
            Err(GitError::Cancelled) => Err(Unchecked::Cancelled),
            Err(GitError::Guard {
                check: GuardCheck::Local,
                ..
            }) => Err(Unchecked::NotLocal),
            Err(_) => Err(Unchecked::GitFailed),
        }
    }

    /// V1: what each name is, all in one process.
    pub(super) fn look_up(&self, names: BTreeSet<String>) -> Result<Answers, Unchecked> {
        if names.is_empty() {
            return Ok(Answers::new());
        }
        let mut stdin = Vec::new();
        for name in &names {
            stdin.extend_from_slice(name.as_bytes());
            stdin.push(0);
        }
        let args = [
            "cat-file",
            "-Z",
            "--batch-check=%(objectname) %(objecttype)",
        ];
        let out = self.run(&args, Some(&stdin))?;
        out.and_then(|out| read_answers(names, &out))
            .ok_or(Unchecked::GitFailed)
    }

    /// What `commit` has at `path`; both were asked for with [`add_place`] (GR5).
    pub(super) fn place(&self, answers: &Answers, commit: &str, path: &str) -> Place {
        match answers.get(&commit_name(commit)) {
            Some(Answer::Object { id, kind }) if kind == "commit" && id == commit => {}
            Some(Answer::Odd) | None => return Place::Unchecked(Unchecked::GitFailed),
            Some(_) => return Place::NoCommit,
        }
        match answers.get(&path_name(commit, path)) {
            Some(Answer::Object { id, kind }) if kind == "blob" => Place::File(id.clone()),
            Some(Answer::Object { kind, .. }) if kind == "tree" => Place::Folder,
            Some(Answer::Odd) | None => Place::Unchecked(Unchecked::GitFailed),
            Some(_) => match self.hides.get_or_init(|| self.partial()) {
                Some(cause) => Place::Unchecked(*cause),
                None => Place::Missing,
            },
        }
    }

    /// Looks for a pack that came without some of its objects, by name alone (GR7).
    fn partial(&self) -> Option<Unchecked> {
        if !fs::metadata(&self.git_dir).is_ok_and(|m| m.is_dir()) {
            return None;
        }
        let packs = match fs::read_dir(self.git_dir.join("objects").join("pack")) {
            Ok(packs) => packs,
            Err(e) if e.kind() == ErrorKind::NotFound => return None,
            Err(_) => return Some(Unchecked::GitFailed),
        };
        for pack in packs {
            let Ok(pack) = pack else {
                return Some(Unchecked::GitFailed);
            };
            let name = pack.file_name();
            let kind = Path::new(&name).extension();
            if kind.is_some_and(|kind| kind.eq_ignore_ascii_case("promisor")) {
                return Some(Unchecked::PartialClone);
            }
        }
        None
    }

    /// V2: whether `commit`'s file at `path` holds the symbol as a whole word (GR9). The mode adds grep's own two guards.
    pub(super) fn has_symbol(
        &self,
        commit: &str,
        path: &str,
        symbol: &str,
    ) -> Result<bool, Unchecked> {
        let args = ["grep", "-F", "-w", "-q", "-e", symbol, commit, "--", path];
        Ok(self.run(&args, None)?.is_some())
    }

    /// V3: the ref the remote's default branch is, when it has a name svapna may use.
    pub(super) fn origin_head(&self) -> Result<Option<String>, Unchecked> {
        let out = match self.run(&["symbolic-ref", "-q", ORIGIN_HEAD], None) {
            // git also fails when the ref holds a name it doesn't accept.
            Err(Unchecked::GitFailed) => None,
            out => out?,
        };
        let name = out.and_then(|out| named_under(ORIGIN, &out));
        Ok(name.map(|name| format!("{ORIGIN}{name}")))
    }

    /// Corrects V1's answers for refs that may not exist, whose names git can read as `git describe`'s output (ST3).
    pub(super) fn confirm(&self, answers: &mut Answers, names: &BTreeSet<&str>) {
        let unsure = |name: &&str| {
            let answer = answers.get(&commit_name(name));
            matches!(answer, Some(Answer::Object { id, .. }) if is_described(name, id))
        };
        let unsure: BTreeSet<&str> = names.iter().copied().filter(unsure).collect();
        let there = self.list(None, &unsure);
        for name in unsure {
            let answer = match &there {
                Ok(there) if there.contains(name) => continue,
                Err(_) if name.starts_with(HEADS) => Answer::Odd,
                _ => Answer::Missing,
            };
            answers.insert(commit_name(name), answer);
        }
    }

    /// V4: which of these branch refs are merged into `commit`.
    pub(super) fn merged<'n>(
        &self,
        commit: &str,
        names: &BTreeSet<&'n str>,
    ) -> Result<BTreeSet<&'n str>, Unchecked> {
        self.list(Some(&format!("--merged={commit}")), names)
    }

    /// V4 with `only`, V7 without: which of these refs git lists.
    fn list<'n>(
        &self,
        only: Option<&str>,
        names: &BTreeSet<&'n str>,
    ) -> Result<BTreeSet<&'n str>, Unchecked> {
        // With nothing on stdin git would list every ref.
        if names.is_empty() {
            return Ok(BTreeSet::new());
        }
        let stdin: String = names.iter().flat_map(|name| [name, "\n"]).collect();
        let mut args = vec!["for-each-ref"];
        args.extend(only);
        args.extend(["--format=%(refname)", "--stdin"]);
        let out = self.run(&args, Some(stdin.as_bytes()))?;
        let out = out.ok_or(Unchecked::GitFailed)?;
        let lines: BTreeSet<&[u8]> = out.split(|b| *b == b'\n').collect();
        let listed = |name: &&str| lines.contains(name.as_bytes());
        Ok(names.iter().copied().filter(listed).collect())
    }

    /// V5: the branch HEAD is on.
    pub(super) fn branch(&self) -> Result<Option<String>, Unchecked> {
        let out = self.run(&["symbolic-ref", "-q", "HEAD"], None)?;
        Ok(out.and_then(|out| named_under(HEADS, &out)))
    }

    /// V6: the commit HEAD is at; `None` before the first one.
    pub(super) fn head_commit(&self) -> Result<Option<String>, Unchecked> {
        let args = [
            "rev-parse",
            "--verify",
            "-q",
            "--end-of-options",
            "HEAD^{commit}",
        ];
        let Some(out) = self.run(&args, None)? else {
            return Ok(None);
        };
        let line = std::str::from_utf8(&out).ok();
        let id = line.and_then(|line| line.strip_suffix('\n'));
        let id = id.filter(|id| commit_ok(id)).ok_or(Unchecked::GitFailed)?;
        Ok(Some(id.to_owned()))
    }
}

/// V1's answers, one for each name in the order asked; `None` when there are more or fewer (GR5).
fn read_answers(names: BTreeSet<String>, out: &[u8]) -> Option<Answers> {
    let lines: Vec<_> = out.strip_suffix(b"\0")?.split(|b| *b == 0).collect();
    if lines.len() != names.len() {
        return None;
    }
    let read = |(name, line): (String, &[u8])| {
        let answer = Answer::of(&name, line);
        (name, answer)
    };
    Some(names.into_iter().zip(lines).map(read).collect())
}

impl Answer {
    fn of(name: &str, line: &[u8]) -> Self {
        let Ok(line) = std::str::from_utf8(line) else {
            return Self::Odd;
        };
        if line.strip_prefix(name) == Some(" missing") {
            return Self::Missing;
        }
        match line.split_once(' ') {
            Some((id, kind)) if commit_ok(id) => Self::Object {
                id: id.to_owned(),
                kind: kind.to_owned(),
            },
            _ => Self::Odd,
        }
    }
}

impl fmt::Debug for CheckoutRead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let subcommand = self.args.first().copied().unwrap_or_default();
        write!(f, "CheckoutRead({subcommand})")
    }
}
