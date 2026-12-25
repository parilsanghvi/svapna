//! What the nightly look into git may ask, one form each, so that no caller can ask anything else (V2.5 D2 GE3, MB2).

use std::path::Path;
use std::time::Duration;

use svapna_winsys::command::{JobCommand, Stdio};

use super::local_data::CHECKOUT_KEYS;
use super::modes::{GitError, GlobalConfig, GuardedGit};
use super::run::{Cancel, READ_TIMEOUT};

/// The most paths one question may name (GE4).
pub const MAX_PATHS: usize = 100;
/// The most bytes their names may hold together, in UTF-8 (GE4).
pub const MAX_PATH_BYTES: usize = 8 * 1024;
/// The most commits a look goes through (GE4); git is asked for one more.
pub const MAX_COMMITS: usize = 500;

/// The path settings these reads use beyond Checkout mode's: `log` in git 2.45.2 reads the mailmap whatever its format.
const HISTORY_KEYS: [&str; 4] = [
    CHECKOUT_KEYS[0],
    CHECKOUT_KEYS[1],
    CHECKOUT_KEYS[2],
    "mailmap.file",
];

/// The tree with nothing in it, by the length of the repo's ids.
const EMPTY_TREE_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const EMPTY_TREE_SHA256: &str = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";

/// GE3's PATCH.
const PATCH: [&str; 15] = [
    "-p",
    "-U0",
    "--inter-hunk-context=0",
    "--full-index",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--diff-algorithm=myers",
    "--no-indent-heuristic",
    "--ignore-submodules=all",
    "--text",
    "-ONUL",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// A full commit id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Oid(String);

impl Oid {
    /// `None` unless `text` is 40 or 64 lowercase hex digits.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        (matches!(text.len(), 40 | 64) && text.bytes().all(hex)).then(|| Self(text.to_owned()))
    }

    /// Its digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name of a branch, without `refs/heads/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchName(String);

impl BranchName {
    /// `None` when git takes no such name after `refs/heads/` (`git check-ref-format`).
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let refused =
            |c: char| c.is_control() || matches!(c, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\');
        let part_ok = |part: &str| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.to_ascii_lowercase().ends_with(".lock")
        };
        let ok = !name.contains(refused)
            && !name.contains("..")
            && !name.contains("@{")
            && !name.ends_with('.')
            && name != "@"
            && name.split('/').all(part_ok);
        ok.then(|| Self(name.to_owned()))
    }
}

/// The path of a file in a repo, with `/`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoPath(String);

impl RepoPath {
    /// `None` for anything but a relative path that a file on this computer can have.
    #[must_use]
    pub fn parse(path: &str) -> Option<Self> {
        let part_ok = |part: &str| !matches!(part, "" | "." | "..");
        let ok = !path.contains(['\0', '\\', ':']) && path.split('/').all(part_ok);
        ok.then(|| Self(path.to_owned()))
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Some paths, within GE4's limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPaths(Vec<RepoPath>);

impl RepoPaths {
    /// `None` for no path at all, which git would read as every path, and for too many.
    #[must_use]
    pub fn new(paths: Vec<RepoPath>) -> Option<Self> {
        let bytes: usize = paths.iter().map(|path| path.0.len()).sum();
        let fits = !paths.is_empty() && paths.len() <= MAX_PATHS && bytes <= MAX_PATH_BYTES;
        fits.then_some(Self(paths))
    }
}

/// One question about a repo's history (GE3).
#[derive(Debug, Clone, Copy)]
pub enum History<'a> {
    /// G1: what changed between two commits; from nothing without `from`.
    Change {
        /// The commit before.
        from: Option<&'a Oid>,
        /// The commit after.
        to: &'a Oid,
    },
    /// G2: the commit a branch points to.
    Tip(&'a BranchName),
    /// G3: whether `commit` is behind `tip`.
    IsBehind {
        /// The older commit.
        commit: &'a Oid,
        /// The newer one.
        tip: &'a Oid,
    },
    /// G4: the commits on the branch's own line since `head` that touch `paths`, newest first.
    Since {
        /// Where the look starts, left out itself.
        head: &'a Oid,
        /// Where it ends.
        tip: &'a Oid,
        /// The only paths looked at.
        paths: &'a RepoPaths,
    },
    /// G5: one commit with everything it changed.
    One(&'a Oid),
}

impl History<'_> {
    /// Whether exit code 1 is an answer.
    fn may_say_no(&self) -> bool {
        matches!(self, Self::Tip(_) | Self::IsBehind { .. })
    }

    fn add_to(&self, cmd: &mut JobCommand) {
        match self {
            Self::Change { from, to } => {
                let empty = if to.0.len() == 40 {
                    EMPTY_TREE_SHA1
                } else {
                    EMPTY_TREE_SHA256
                };
                cmd.args(["diff-tree", "-r"])
                    .args(PATCH)
                    .arg(from.map_or(empty, Oid::as_str))
                    .arg(&to.0);
            }
            Self::Tip(branch) => {
                cmd.args(["rev-parse", "--verify", "-q", "--end-of-options"])
                    .arg(format!("refs/heads/{}^{{commit}}", branch.0));
            }
            Self::IsBehind { commit, tip } => {
                cmd.args(["merge-base", "--is-ancestor", &commit.0, &tip.0]);
            }
            Self::Since { head, tip, paths } => {
                log(cmd, MAX_COMMITS + 1);
                cmd.arg(format!("{}..{}", head.0, tip.0))
                    .arg("--")
                    .args(paths.0.iter().map(RepoPath::as_str));
            }
            Self::One(commit) => {
                log(cmd, 1);
                cmd.arg(&commit.0);
            }
        }
    }
}

fn log(cmd: &mut JobCommand, most: usize) {
    cmd.args([
        "log",
        "--first-parent",
        "--diff-merges=first-parent",
        "--no-show-signature",
    ])
    .arg(format!("--max-count={most}"))
    .arg("--format=%x00%H%x20%ct")
    .args(PATCH)
    .args(["--no-follow", "--encoding=UTF-8"]);
}

impl GuardedGit {
    /// Asks the repo at `git_dir` one question, in Checkout mode and with no config but the repo's own; `None` when git says there is no such branch, or no.
    /// # Errors
    /// A [`GitError`]; a non-zero exit is one too.
    pub fn history(
        &self,
        git_dir: &Path,
        ask: &History<'_>,
        limit: Duration,
        cancel: Option<&dyn Cancel>,
    ) -> Result<Option<Vec<u8>>, GitError> {
        let mut cmd = self.checkout_command(git_dir, GlobalConfig::Off, &HISTORY_KEYS)?;
        cmd.env("GIT_GRAFT_FILE", "NUL");
        cmd.args(["-c", "advice.graftFileDeprecated=false"]);
        ask.add_to(&mut cmd);
        let limit = limit.min(READ_TIMEOUT);
        match super::modes::run_guarded(&mut cmd, None, Stdio::Piped, limit, cancel) {
            Ok(out) => Ok(Some(out.stdout)),
            Err(GitError::Exit {
                code: Some(1),
                stderr_head,
            }) if ask.may_say_no() && stderr_head.is_empty() => Ok(None),
            Err(error) => Err(error),
        }
    }
}
