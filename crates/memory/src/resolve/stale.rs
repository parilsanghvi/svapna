//! Whether what code refs point at is still there: at the recorded commit, and at the tip of their branch or of the default one (M2 ST).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use svapna_store::ProjectId;
use svapna_store::git::run::Cancel;

use crate::check::{Unchecked, is_sound};
use crate::ids::CommitId;
use crate::node::CodeRef;
use crate::resolve::git::{
    Answers, CheckoutGit, Look, Place, add_place, add_ref, branch_of, branch_ref, tip,
};
use crate::resolve::symbols::Symbols;

/// The default branches looked for after what the remote names (ST2).
const DEFAULT_BRANCHES: [&str; 2] = ["refs/heads/main", "refs/heads/master"];

/// How one code ref stands (ST6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefState {
    /// Its path at its recorded commit.
    pub at_commit: AtCommit,
    /// Its path at the tip.
    pub at_tip: AtTip,
    /// The tip it was checked at.
    pub tip: Option<Tip>,
    /// Its symbol, where the path was checked last.
    pub symbol: SymbolState,
}

/// A code ref's path at its recorded commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtCommit {
    /// There.
    Present,
    /// The commit isn't in this checkout.
    CommitMissing,
    /// The commit doesn't have the path.
    PathMissing,
    /// Not known.
    Unchecked(Unchecked),
}

/// A code ref's path at the tip of its branch, or of the default one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtTip {
    /// The ref has no branch, so there is no tip.
    None,
    /// There.
    Present,
    /// Gone.
    PathMissing,
    /// Not known.
    Unchecked(Unchecked),
}

/// A code ref's symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolState {
    /// The ref has none.
    None,
    /// There.
    Present,
    /// Gone.
    Missing,
    /// The file changed, and it wasn't searched yet.
    NotCheckedYet,
    /// Not known.
    Unchecked(Unchecked),
}

/// A branch's newest commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    /// The full ref name.
    pub name: String,
    /// The commit's id.
    pub commit: String,
}

impl RefState {
    /// Whether what it points at is gone.
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.at_tip == AtTip::PathMissing || self.symbol == SymbolState::Missing
    }

    /// The state of a ref nothing could be found out about.
    #[must_use]
    pub fn failed(code_ref: &CodeRef, cause: Unchecked) -> Self {
        let cause = if is_sound(code_ref) {
            cause
        } else {
            Unchecked::Invalid
        };
        let branch = code_ref.branch.as_ref();
        let symbol = code_ref.symbol.as_ref();
        Self {
            at_commit: AtCommit::Unchecked(cause),
            at_tip: branch.map_or(AtTip::None, |_| AtTip::Unchecked(cause)),
            tip: None,
            symbol: symbol.map_or(SymbolState::None, |_| SymbolState::Unchecked(cause)),
        }
    }

    /// Why a part of it isn't known, the first such part's reason.
    #[must_use]
    pub fn cause(&self) -> Option<Unchecked> {
        match (self.at_commit, self.at_tip, self.symbol) {
            (AtCommit::Unchecked(cause), _, _)
            | (_, AtTip::Unchecked(cause), _)
            | (_, _, SymbolState::Unchecked(cause)) => Some(cause),
            _ => None,
        }
    }
}

/// What one check is asked; equal ones share an answer (ST7).
#[derive(PartialEq, Eq)]
pub(super) struct Ask {
    pub(super) folder: PathBuf,
    pub(super) commit: CommitId,
    pub(super) refs: Vec<CodeRef>,
    /// Whether symbols are searched for, which only a node's own check does (ST5).
    pub(super) search: bool,
}

pub(super) fn check(
    git: &dyn CheckoutGit,
    project: &ProjectId,
    ask: &Ask,
    symbols: &Symbols,
    deadline: Instant,
    cancel: &dyn Cancel,
) -> Vec<RefState> {
    let start = Instant::now();
    let (states, processes) = match Look::new(git, &ask.folder, deadline, cancel) {
        Ok(look) => (look.states(project, ask, symbols), look.processes()),
        Err(cause) => (all_failed(&ask.refs, cause), 0),
    };
    if !ask.search {
        log(&states, processes, start.elapsed());
    }
    states
}

pub(super) fn all_failed(refs: &[CodeRef], cause: Unchecked) -> Vec<RefState> {
    let failed = |code_ref| RefState::failed(code_ref, cause);
    refs.iter().map(failed).collect()
}

/// The one line of a project's check, with nothing a ref holds (D).
pub(super) fn log(states: &[RefState], processes: usize, took: Duration) {
    let mut unchecked = BTreeMap::new();
    for cause in states.iter().filter_map(RefState::cause) {
        *unchecked.entry(cause.as_str()).or_insert(0) += 1;
    }
    tracing::info!(
        refs = states.len(),
        processes,
        ms = took.as_millis(),
        ?unchecked,
        "a project's code refs were checked"
    );
}

impl Look<'_> {
    fn states(&self, project: &ProjectId, ask: &Ask, symbols: &Symbols) -> Vec<RefState> {
        let sound = || ask.refs.iter().filter(|r| is_sound(r));
        let tips = self.tips(sound().filter_map(|r| r.branch.as_deref()).collect());
        let mut names = BTreeSet::new();
        for code_ref in sound() {
            add_place(&mut names, &code_ref.commit, &code_ref.path);
            let tip = code_ref.branch.as_deref().and_then(|b| tips.get(b));
            if let Some(Ok(tip)) = tip {
                add_place(&mut names, &tip.commit, &code_ref.path);
            }
        }
        let answers = self.look_up(names);
        let state = |code_ref: &CodeRef| match &answers {
            Ok(answers) if is_sound(code_ref) => {
                self.state(project, code_ref, answers, &tips, symbols, ask.search)
            }
            Ok(_) => RefState::failed(code_ref, Unchecked::Invalid),
            Err(cause) => RefState::failed(code_ref, *cause),
        };
        ask.refs.iter().map(state).collect()
    }

    /// The tip each branch's refs are checked at (ST2, ST3).
    fn tips<'b>(&self, branches: BTreeSet<&'b str>) -> HashMap<&'b str, Result<Tip, Unchecked>> {
        if branches.is_empty() {
            return HashMap::new();
        }
        let origin = self.origin_head();
        let remote = origin.as_ref().ok().and_then(Option::as_deref);
        let defaults: Vec<&str> = remote.into_iter().chain(DEFAULT_BRANCHES).collect();
        let own: BTreeMap<&str, String> = branches.iter().map(|b| (*b, branch_ref(b))).collect();
        let refs: BTreeSet<&str> = defaults
            .iter()
            .copied()
            .chain(own.values().map(|n| &**n))
            .collect();
        let mut names = BTreeSet::new();
        for name in &refs {
            add_ref(&mut names, name);
        }
        let mut answers = match self.look_up(names) {
            Ok(answers) => answers,
            Err(cause) => return branches.into_iter().map(|b| (b, Err(cause))).collect(),
        };
        self.confirm(&mut answers, &refs);
        let default = origin.as_ref().map_err(|cause| *cause);
        let default = default.and_then(|_| first_tip(&answers, &defaults));
        let found: BTreeMap<&str, _> = own
            .iter()
            .map(|(branch, name)| (*branch, first_tip(&answers, &[name])))
            .collect();
        let merged = match &default {
            Ok(Some(default)) => {
                let there = found.values().filter_map(|t| t.as_ref().ok()?.as_ref());
                self.merged(&default.commit, &there.map(|t| &*t.name).collect())
            }
            Ok(None) => Ok(BTreeSet::new()),
            Err(cause) => Err(*cause),
        };
        let checked_at = |own: &Result<Option<Tip>, Unchecked>| {
            if let Some(own) = own.clone()?
                && !merged
                    .as_ref()
                    .map_err(|cause| *cause)?
                    .contains(&*own.name)
            {
                return Ok(own);
            }
            default.clone()?.ok_or(Unchecked::NoDefaultBranch)
        };
        found.iter().map(|(b, own)| (*b, checked_at(own))).collect()
    }

    /// The file or folder at `path` on the default branch, as a reference to it; none when nothing is there (ST2, V2.5 D4 OUT6).
    pub(super) fn on_default(&self, path: &str) -> Result<Option<CodeRef>, Unchecked> {
        let origin = self.origin_head()?;
        let defaults = origin.as_deref().into_iter().chain(DEFAULT_BRANCHES);
        let defaults: Vec<&str> = defaults.collect();
        let mut names = BTreeSet::new();
        for name in &defaults {
            add_ref(&mut names, name);
        }
        let mut answers = self.look_up(names)?;
        self.confirm(&mut answers, &defaults.iter().copied().collect());
        let tip = first_tip(&answers, &defaults)?.ok_or(Unchecked::NoDefaultBranch)?;
        let mut names = BTreeSet::new();
        add_place(&mut names, &tip.commit, path);
        match self.place(&self.look_up(names)?, &tip.commit, path) {
            Place::File(_) | Place::Folder => Ok(Some(CodeRef {
                path: path.to_owned(),
                symbol: None,
                branch: branch_of(&tip.name),
                commit: tip.commit,
            })),
            Place::Missing | Place::NoCommit => Ok(None),
            Place::Unchecked(cause) => Err(cause),
        }
    }

    fn state(
        &self,
        project: &ProjectId,
        code_ref: &CodeRef,
        answers: &Answers,
        tips: &HashMap<&str, Result<Tip, Unchecked>>,
        symbols: &Symbols,
        search: bool,
    ) -> RefState {
        let CodeRef { path, commit, .. } = code_ref;
        let before = self.place(answers, commit, path);
        let tip = code_ref.branch.as_deref().and_then(|b| tips.get(b));
        let now = tip.map(|tip| match tip {
            Ok(tip) => self.place(answers, &tip.commit, path),
            Err(cause) => Place::Unchecked(*cause),
        });
        let tip = tip.and_then(|tip| tip.as_ref().ok());
        let symbol = code_ref
            .symbol
            .as_ref()
            .map_or(SymbolState::None, |symbol| {
                let last = now.as_ref().unwrap_or(&before);
                let blob = match last {
                    Place::File(blob) => blob,
                    Place::Folder | Place::Missing => return SymbolState::Missing,
                    Place::NoCommit => return SymbolState::Unchecked(Unchecked::CommitMissing),
                    Place::Unchecked(cause) => return SymbolState::Unchecked(*cause),
                };
                // A stored ref was checked once at its commit, and this is the same file (ST5).
                let same = now.is_some() && matches!(&before, Place::File(old) if old == blob);
                let known = symbols.known(project, blob, symbol);
                let found = match known.or(same.then_some(true)) {
                    Some(found) => Ok(found),
                    None if search => {
                        let at = tip.map_or(commit, |tip| &tip.commit);
                        symbols.find(self, project, blob, symbol, at, path)
                    }
                    None => return SymbolState::NotCheckedYet,
                };
                match found {
                    Ok(true) => SymbolState::Present,
                    Ok(false) => SymbolState::Missing,
                    Err(cause) => SymbolState::Unchecked(cause),
                }
            });
        RefState {
            at_commit: match before {
                Place::File(_) | Place::Folder => AtCommit::Present,
                Place::NoCommit => AtCommit::CommitMissing,
                Place::Missing => AtCommit::PathMissing,
                Place::Unchecked(cause) => AtCommit::Unchecked(cause),
            },
            at_tip: match now {
                None => AtTip::None,
                Some(Place::File(_) | Place::Folder) => AtTip::Present,
                Some(Place::Missing) => AtTip::PathMissing,
                Some(Place::NoCommit) => AtTip::Unchecked(Unchecked::CommitMissing),
                Some(Place::Unchecked(cause)) => AtTip::Unchecked(cause),
            },
            tip: tip.cloned(),
            symbol,
        }
    }
}

/// The first of these refs that is a commit.
fn first_tip(answers: &Answers, names: &[&str]) -> Result<Option<Tip>, Unchecked> {
    for name in names {
        if let Some(commit) = tip(answers, name)? {
            return Ok(Some(Tip {
                name: (*name).to_owned(),
                commit,
            }));
        }
    }
    Ok(None)
}
