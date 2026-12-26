//! What a project's checkout says about code refs: only git's own reads, with every name and answer checked, and never under memory's lock (M2 GR, ST).

mod git;
mod stale;
mod symbols;
mod turns;

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_store::ProjectId;
use svapna_store::git::run::Cancel;

use crate::check::{RefResult, RefResults, Unchecked, is_path, is_sound};
use crate::ids::CommitId;
use crate::node::{CodeRef, NodeFile};
use crate::resolve::git::{Look, Place};
use crate::resolve::stale::Ask;
use crate::resolve::symbols::Symbols;
use crate::resolve::turns::{Turns, on_a_thread};

pub use git::{CheckoutGit, CheckoutRead};
pub use stale::{AtCommit, AtTip, RefState, SymbolState, Tip};

const PROJECT_CHECK: Duration = Duration::from_secs(20);
const NODE_CHECK: Duration = Duration::from_secs(10);
const HEAD_READ: Duration = Duration::from_secs(10);

/// Where a project's code is (GR2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checkout {
    /// The repo's top folder.
    At(PathBuf),
    /// No folder, or a project without git.
    None,
    /// The folder now belongs to another project.
    Mismatched,
}

impl Checkout {
    fn folder(&self) -> Result<PathBuf, Unchecked> {
        match self {
            Self::At(folder) => Ok(folder.clone()),
            Self::None => Err(Unchecked::NoCheckout),
            Self::Mismatched => Err(Unchecked::Mismatched),
        }
    }
}

/// Where a checkout is now, for a new code ref (GR8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// Absent on a detached HEAD.
    pub branch: Option<String>,
    /// The commit's full id.
    pub commit: String,
}

/// Why there is no [`Head`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoHead {
    /// The repo has no commit yet.
    NoCommits,
    /// It couldn't be read.
    Unchecked(Unchecked),
}

impl From<Unchecked> for NoHead {
    fn from(cause: Unchecked) -> Self {
        Self::Unchecked(cause)
    }
}

/// Resolves code refs in users' checkouts. It has no way to memory's repo or its lock, and memory's own operations have no way to it.
pub struct Resolver {
    git: Arc<dyn CheckoutGit>,
    symbols: Arc<Symbols>,
    turns: Arc<Turns>,
}

impl Resolver {
    /// A resolver that knows nothing yet.
    #[must_use]
    pub fn new(git: Arc<dyn CheckoutGit>) -> Self {
        Self {
            git,
            symbols: Arc::default(),
            turns: Arc::default(),
        }
    }

    /// What the checkout holds at each ref's recorded commit, for a write (GR6). A write gives all its projects one deadline.
    #[must_use]
    pub fn check_at_commit(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        refs: &[CodeRef],
        deadline: Instant,
        cancel: &dyn Cancel,
    ) -> RefResults {
        let mut results = RefResults::default();
        let (sound, unsound): (Vec<_>, Vec<_>) = refs.iter().cloned().partition(is_sound);
        for code_ref in unsound {
            let invalid = RefResult::Unchecked(Unchecked::Invalid);
            results.insert(project.clone(), code_ref, invalid);
        }
        if sound.is_empty() {
            return results;
        }
        let checked = checkout.folder().and_then(|folder| {
            let (git, symbols) = (Arc::clone(&self.git), Arc::clone(&self.symbols));
            let (project, refs) = (project.clone(), sound.clone());
            on_a_thread(deadline, cancel, move |cancel| {
                let look = Look::new(&*git, &folder, deadline, cancel)?;
                look.at_commit(&project, &refs, &symbols)
            })?
        });
        let checked =
            checked.unwrap_or_else(|cause| vec![RefResult::Unchecked(cause); sound.len()]);
        for (code_ref, result) in sound.into_iter().zip(checked) {
            results.insert(project.clone(), code_ref, result);
        }
        results
    }

    /// This resolver for one request, whose own deadline and cancel bound every call.
    #[must_use]
    pub fn until<'a>(&'a self, deadline: Instant, cancel: &'a dyn Cancel) -> Until<'a> {
        Until {
            resolver: self,
            deadline,
            cancel,
        }
    }

    /// The checkout's branch and commit now (GR8).
    /// # Errors
    /// [`NoHead`].
    pub fn head(&self, checkout: &Checkout) -> Result<Head, NoHead> {
        self.until(Instant::now() + HEAD_READ, &Never)
            .head(checkout)
    }

    /// The file or folder at `path` on the default branch; none also when that can't be told (ST2, V2.5 D4 OUT6).
    #[must_use]
    pub fn on_default_branch(
        &self,
        checkout: &Checkout,
        path: &str,
        cancel: &dyn Cancel,
    ) -> Option<CodeRef> {
        let deadline = Instant::now() + HEAD_READ;
        let found = checkout.folder().and_then(|folder| {
            if !is_path(path) {
                return Err(Unchecked::Invalid);
            }
            let (git, path) = (Arc::clone(&self.git), path.to_owned());
            on_a_thread(deadline, cancel, move |cancel| {
                Look::new(&*git, &folder, deadline, cancel)?.on_default(&path)
            })?
        });
        found.unwrap_or_else(|cause| {
            tracing::info!(
                cause = cause.as_str(),
                "a path couldn't be looked up on the default branch"
            );
            None
        })
    }

    /// Whether the default branch has a file or folder at `path`; not when that can't be told.
    #[must_use]
    pub fn is_on_default_branch(
        &self,
        checkout: &Checkout,
        path: &str,
        cancel: &dyn Cancel,
    ) -> bool {
        self.on_default_branch(checkout, path, cancel).is_some()
    }

    /// How a project's refs stand, one state for each in order, with no search for a symbol (ST4). `commit` is the memory commit they came from.
    #[must_use]
    pub fn check_project(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        commit: CommitId,
        refs: &[CodeRef],
        cancel: &dyn Cancel,
    ) -> Vec<RefState> {
        self.until(Instant::now() + PROJECT_CHECK, cancel)
            .check(project, checkout, commit, refs, false)
    }

    /// As [`Resolver::check_project`] for one node's refs, with their symbols searched for (ST5).
    #[must_use]
    pub fn check_node(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        commit: CommitId,
        node: &NodeFile,
        cancel: &dyn Cancel,
    ) -> Vec<RefState> {
        self.until(Instant::now() + NODE_CHECK, cancel).check(
            project,
            checkout,
            commit,
            &node.code_refs,
            true,
        )
    }
}

/// A [`Resolver`] with one request's deadline and cancel.
#[derive(Clone, Copy)]
pub struct Until<'a> {
    resolver: &'a Resolver,
    deadline: Instant,
    cancel: &'a dyn Cancel,
}

impl Until<'_> {
    /// As [`Resolver::head`].
    /// # Errors
    /// [`NoHead`].
    pub fn head(&self, checkout: &Checkout) -> Result<Head, NoHead> {
        let folder = checkout.folder()?;
        let git = Arc::clone(&self.resolver.git);
        let deadline = self.deadline;
        on_a_thread(deadline, self.cancel, move |cancel| {
            let look = Look::new(&*git, &folder, deadline, cancel)?;
            let branch = look.branch()?;
            let commit = look.head_commit()?.ok_or(NoHead::NoCommits)?;
            Ok(Head { branch, commit })
        })?
    }

    /// As [`Resolver::check_project`].
    #[must_use]
    pub fn check_project(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        commit: CommitId,
        refs: &[CodeRef],
    ) -> Vec<RefState> {
        self.check(project, checkout, commit, refs, false)
    }

    /// As [`Resolver::check_node`].
    #[must_use]
    pub fn check_node(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        commit: CommitId,
        refs: &[CodeRef],
    ) -> Vec<RefState> {
        self.check(project, checkout, commit, refs, true)
    }

    fn check(
        &self,
        project: &ProjectId,
        checkout: &Checkout,
        commit: CommitId,
        refs: &[CodeRef],
        search: bool,
    ) -> Vec<RefState> {
        if refs.is_empty() {
            return Vec::new();
        }
        let folder = match checkout.folder() {
            Ok(folder) => folder,
            Err(cause) => {
                let states = stale::all_failed(refs, cause);
                if !search {
                    stale::log(&states, 0, Duration::ZERO);
                }
                return states;
            }
        };
        let ask = Ask {
            folder,
            commit,
            refs: refs.to_vec(),
            search,
        };
        let Resolver {
            git,
            symbols,
            turns,
        } = self.resolver;
        let (git, symbols) = (Arc::clone(git), Arc::clone(symbols));
        let (of, deadline) = (project.clone(), self.deadline);
        let check = move |ask: &Ask, cancel: &dyn Cancel| {
            stale::check(&*git, &of, ask, &symbols, deadline, cancel)
        };
        let checked = turns.take(project, ask, deadline, self.cancel, check);
        checked.unwrap_or_else(|cause| stale::all_failed(refs, cause))
    }
}

/// For a call nobody can give up.
#[derive(Debug)]
struct Never;

impl Cancel for Never {
    fn is_cancelled(&self) -> bool {
        false
    }
}

impl Look<'_> {
    fn at_commit(
        &self,
        project: &ProjectId,
        refs: &[CodeRef],
        symbols: &Symbols,
    ) -> Result<Vec<RefResult>, Unchecked> {
        let distinct: HashSet<_> = refs.iter().map(|r| (&*r.commit, &*r.path)).collect();
        let mut names = BTreeSet::new();
        for (commit, path) in distinct {
            git::add_place(&mut names, commit, path);
        }
        let answers = self.look_up(names)?;
        let result = |code_ref: &CodeRef| {
            let CodeRef { path, commit, .. } = code_ref;
            match (self.place(&answers, commit, path), &code_ref.symbol) {
                (Place::File(_) | Place::Folder, None) => RefResult::Present,
                (Place::Folder, Some(_)) => RefResult::SymbolOnFolder,
                (Place::NoCommit, _) => RefResult::CommitMissing,
                (Place::Missing, _) => RefResult::PathMissing,
                (Place::Unchecked(cause), _) => RefResult::Unchecked(cause),
                (Place::File(blob), Some(symbol)) => {
                    match symbols.find(self, project, &blob, symbol, commit, path) {
                        Ok(true) => RefResult::Present,
                        Ok(false) => RefResult::SymbolMissing,
                        Err(cause) => RefResult::Unchecked(cause),
                    }
                }
            }
        };
        Ok(refs.iter().map(result).collect())
    }
}
