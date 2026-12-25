//! Whether a picked folder can get a clone, and what the clone needs from the checkout: read only, with the user's own config (P2.2 N1, G2, G8, Y6 to Y8, K3, W4, T3).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use regex::Regex;
use svapna_protocol::{BranchAt, ReadOnlyReason};
use svapna_store::GitIdentity;
use svapna_store::git::nested::check_nested;
use svapna_store::git::run::Cancel;
use svapna_winsys::fsinfo;

use super::WorkspaceEnv;
use super::fsops::{is_within, read_named, same_path};
use super::git::{At, Git, GitFail, beside, parse_version};
use crate::cancel::CancelToken;

pub use svapna_store::git::run::MIN_GIT_VERSION;

/// Every plain checkout key the checks and G1 read, as one `--get-regexp` (perf Z2.2).
const CHECKOUT_CONFIG: &str = r"^(extensions\.partialclone|remote\..*\.promisor|remote\..*\.partialclonefilter|(author|committer|user)\.(name|email)|core\.(autocrlf|eol))$|^(filter|diff)\.";
/// Y8's partial-clone keys.
const PARTIAL: &str =
    r"^(extensions\.partialclone|remote\..*\.promisor|remote\..*\.partialclonefilter)$";
const FILTERS: &str = r"^filter\.";
const IDENTITY: &str = r"^(author|committer|user)\.(name|email)$";
const LINE_ENDINGS: &str = r"^core\.(autocrlf|eol)$";
/// G1's filter and diff drivers (Q4).
pub(crate) const DRIVERS: &str = r"^(filter|diff)\.";
/// The path keys, read with `--path` and never with the plain keys, whose names and emails `--path` would expand (perf Z2.3).
const PATH_CONFIG: &str = r"^core\.(attributesfile|excludesfile|hookspath)$";

/// `git config -z --get-regexp` entries in git's order: the key as git prints it, and its value (`None` for a key with no `=`).
#[derive(Debug, Clone, Default)]
pub(crate) struct ConfigEntries(Vec<(String, Option<String>)>);

impl ConfigEntries {
    fn parse(stdout: &[u8]) -> Self {
        Self(
            stdout
                .split(|b| *b == 0)
                .filter(|e| !e.is_empty())
                .map(|e| {
                    let e = String::from_utf8_lossy(e);
                    match e.split_once('\n') {
                        Some((key, value)) => (key.to_owned(), Some(value.to_owned())),
                        None => (e.into_owned(), None),
                    }
                })
                .collect(),
        )
    }

    /// The entries whose key `pattern` matches, as the consumer's own `--get-regexp` would give them.
    pub(crate) fn matching(&self, pattern: &str) -> Vec<(&str, Option<&str>)> {
        let Ok(re) = Regex::new(pattern) else {
            return Vec::new();
        };
        self.0
            .iter()
            .filter(|(key, _)| re.is_match(key))
            .map(|(key, value)| (key.as_str(), value.as_deref()))
            .collect()
    }

    /// The last value of `key` (lower-case), as `--get` gives it, trimmed.
    fn last(&self, key: &str) -> Option<String> {
        self.0
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_deref().unwrap_or("").trim().to_owned())
    }
}

/// One `git config -z [--path] --get-regexp`; exit code 1 is no keys, any other failure `None`.
fn config_entries(
    git: &Git,
    top: &Path,
    path: bool,
    pattern: &str,
) -> Result<Option<ConfigEntries>, GitFail> {
    let mut args = vec!["config", "-z"];
    if path {
        args.push("--path");
    }
    args.extend(["--get-regexp", pattern]);
    let out = git.read(At::Checkout(top), &args)?;
    Ok(match (out.ok, out.code) {
        (true, _) => Some(ConfigEntries::parse(&out.stdout)),
        (false, Some(1)) => Some(ConfigEntries::default()),
        _ => None,
    })
}

/// A read whose failure counts as no answer, except a stop, which ends the operation (G2).
pub(crate) fn unless_stopped<T>(read: Result<T, GitFail>) -> Result<Option<T>, GitFail> {
    match read {
        Ok(answer) => Ok(Some(answer)),
        Err(GitFail::NotLocal) => Err(GitFail::NotLocal),
        Err(_) => Ok(None),
    }
}

/// The checkout's path keys, or `None` when the one read failed and each consumer reads its own key as before (perf Z2.3).
fn path_config(git: &Git, top: &Path) -> Result<Option<ConfigEntries>, GitFail> {
    unless_stopped(config_entries(git, top, true, PATH_CONFIG)).map(Option::flatten)
}

/// A path key's value, from the shared read or, when that failed, its own `--path --get` (perf Z2.3).
pub(crate) fn path_value(
    git: &Git,
    top: &Path,
    paths: Option<&ConfigEntries>,
    key: &str,
) -> Result<Option<String>, GitFail> {
    let value = if let Some(paths) = paths {
        paths.last(&key.to_lowercase())
    } else {
        unless_stopped(git.read(At::Checkout(top), &["config", "--path", "--get", key]))?
            .filter(|o| o.ok)
            .map(|o| o.text())
    };
    Ok(value.filter(|v| !v.is_empty()))
}

/// Files in a checkout's git folder that mean an operation is in progress (N1).
const IN_PROGRESS: [&str; 6] = [
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
    "sequencer",
];

/// The plain copy a read-only chat shows for its reason (N1, Y6, Y7).
#[must_use]
pub fn read_only_message(reason: ReadOnlyReason) -> &'static str {
    match reason {
        ReadOnlyReason::NotGit => {
            "This folder isn't in a git repo, so svapna can read it but not change it."
        }
        ReadOnlyReason::GitMissing => {
            "git wasn't found, so svapna can read this folder but not change it."
        }
        ReadOnlyReason::GitRefused => {
            "git refused this repo, so svapna can read this folder but not change it."
        }
        ReadOnlyReason::NotLocal => {
            "This project's git data leads somewhere svapna doesn't follow, so this chat can only read."
        }
        ReadOnlyReason::GitTooOld => {
            "svapna needs git 2.45.2 or later to copy this repo; update git, then start a new chat."
        }
        ReadOnlyReason::MidOperation => {
            "Finish or abort the merge in your checkout, then start a new chat."
        }
        ReadOnlyReason::Submodules => {
            "svapna can't copy a repo with submodules yet, so it can read this folder but not change it."
        }
        ReadOnlyReason::Filters => {
            "svapna can't copy a repo that uses Git LFS or other filters, so it can read this folder but not change it."
        }
        ReadOnlyReason::ShallowOrPartial => {
            "svapna can't copy a shallow or partial clone, so it can read this folder but not change it."
        }
        ReadOnlyReason::InsideClones => {
            "This folder is inside a svapna chat's copy of a repo, so svapna can read it but not change it."
        }
        ReadOnlyReason::SafeDirectoryOnly => {
            "svapna can't copy a repo that git trusts only through your safe.directory setting"
        }
        ReadOnlyReason::UnsupportedRepo => {
            "svapna can't work in a bare repo or inside a .git folder, so it can read this folder but not change it."
        }
    }
}

/// A folder that gets no clone (N1).
#[derive(Debug, Clone)]
pub(crate) struct ReadOnly {
    pub(crate) reason: ReadOnlyReason,
    pub(crate) git_version: Option<String>,
}

/// What making the clone needs from the checkout.
#[derive(Debug, Clone)]
pub(crate) struct CheckoutInfo {
    /// git's top-level folder, as git spells it with backslashes (T1).
    pub(crate) top: String,
    pub(crate) top_path: PathBuf,
    pub(crate) common_dir: PathBuf,
    pub(crate) start_folder: String,
    pub(crate) source_branch: Option<String>,
    /// The full branch name's place, when one call gave it with the commit (catch-up B7).
    pub(crate) place: Option<BranchAt>,
    pub(crate) base: Option<String>,
    pub(crate) object_format: Option<String>,
    pub(crate) version: String,
    pub(crate) identity: GitIdentity,
    pub(crate) autocrlf: Option<String>,
    pub(crate) eol: Option<String>,
    /// The plain keys of [`CHECKOUT_CONFIG`] (perf Z2.2).
    pub(crate) config: ConfigEntries,
    /// The path keys, `None` when their shared read failed (perf Z2.3).
    pub(crate) paths: Option<ConfigEntries>,
    /// The files of the base commit, in git's order.
    pub(crate) files: Vec<TreeFile>,
    /// Whether two paths of the base commit differ only by case (perf Z7.7).
    pub(crate) case_twins: bool,
}

/// A file of a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeFile {
    pub(crate) mode: String,
    pub(crate) id: String,
    pub(crate) path: String,
}

/// An `ls-tree -r -z` entry.
pub(crate) fn tree_file(entry: &str) -> Option<TreeFile> {
    let (meta, path) = entry.split_once('\t')?;
    let mut parts = meta.split(' ');
    let mode = parts.next()?;
    Some(TreeFile {
        mode: mode.to_owned(),
        id: parts.nth(1)?.to_owned(),
        path: path.to_owned(),
    })
}

/// A path as a case-insensitive volume compares it; upper case first, since some letters share only that.
pub(super) fn folded(path: &str) -> String {
    path.chars()
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether two of these files, or a file and a folder above another, are one path on a case-insensitive volume.
fn has_case_twins(files: &[TreeFile]) -> bool {
    let names: Vec<String> = files.iter().map(|file| folded(&file.path)).collect();
    let mut taken = HashSet::with_capacity(names.len());
    if !names.iter().all(|name| taken.insert(name.as_str())) {
        return true;
    }
    let mut folders = HashSet::new();
    for name in &names {
        let mut rest = name.as_str();
        while let Some((folder, _)) = rest.rsplit_once('/') {
            if !folders.insert(folder) {
                break;
            }
            if taken.contains(folder) {
                return true;
            }
            rest = folder;
        }
    }
    false
}

/// What `HEAD` names: the object format, the commit unless unborn, and the branch unless detached.
struct Head {
    format: String,
    commit: Option<String>,
    branch: Option<String>,
    place: Option<BranchAt>,
}

/// The joined answer, or `None` when it isn't exactly the shape Z7.2 trusts.
fn joined_head(text: &str) -> Option<Head> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let [format, commit, full, short] = lines[..] else {
        return None;
    };
    let digits = match format {
        "sha1" => 40,
        "sha256" => 64,
        _ => return None,
    };
    if commit.len() != digits || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let branch = match full.strip_prefix("refs/heads/") {
        None if full == "HEAD" && short == "HEAD" => None,
        Some(name) if !name.is_empty() && name != "HEAD" && !short.is_empty() => {
            Some(short.to_owned())
        }
        _ => return None,
    };
    Some(Head {
        format: format.to_owned(),
        commit: Some(commit.to_owned()),
        branch,
        place: Some(BranchAt {
            branch: full.strip_prefix("refs/heads/").map(str::to_owned),
            head_commit: Some(commit.to_owned()),
        }),
    })
}

fn backslashes(s: &str) -> String {
    s.trim().replace('/', "\\")
}

fn read_only(reason: ReadOnlyReason, version: Option<&str>) -> ReadOnly {
    ReadOnly {
        reason,
        git_version: version.map(str::to_owned),
    }
}

/// `git --version`'s text, if git runs.
pub(crate) fn git_version(git: &Git) -> Option<String> {
    git.read(At::Nowhere, &["--version"])
        .ok()
        .filter(|o| o.ok)
        .map(|o| o.text())
}

/// Whether the version text is at least [`MIN_GIT_VERSION`] (G8).
pub(crate) fn new_enough(version: &str) -> bool {
    parse_version(version).is_some_and(|v| v >= MIN_GIT_VERSION)
}

/// Every `filter=<name>` an attributes text names.
fn filters_named(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .flat_map(str::split_whitespace)
        .filter_map(|token| token.strip_prefix("filter="))
        .map(str::to_owned)
        .collect()
}

/// The user's global attributes file, as git finds it.
fn global_attributes(
    git: &Git,
    top: &Path,
    paths: Option<&ConfigEntries>,
) -> Result<Option<PathBuf>, GitFail> {
    if let Some(file) = path_value(git, top, paths, "core.attributesFile")? {
        return Ok(Some(PathBuf::from(file)));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(".config"))
        });
    Ok(base.map(|b| b.join("git").join("attributes")))
}

/// The checkout's configured filter drivers, lower-cased.
fn filter_drivers(config: &ConfigEntries) -> HashSet<String> {
    config
        .matching(FILTERS)
        .into_iter()
        .filter_map(|(key, _)| {
            let key = key.strip_prefix("filter.")?;
            let (name, field) = key.rsplit_once('.')?;
            matches!(field, "clean" | "smudge" | "process").then(|| name.to_lowercase())
        })
        .collect()
}

/// The checkout's configured filter drivers exactly as git prints them, for the guard's blanks (I187 H6).
pub(crate) fn driver_names(info: &CheckoutInfo) -> Vec<String> {
    names_of_drivers(&info.config)
}

/// The driver names from a fresh W4 read, for an operation that runs no `check_folder`; `None` when the read fails (I187 H6).
pub(crate) fn read_driver_names(git: &Git, top: &Path) -> Option<Vec<String>> {
    config_entries(git, top, false, CHECKOUT_CONFIG)
        .ok()
        .flatten()
        .map(|config| names_of_drivers(&config))
}

fn names_of_drivers(config: &ConfigEntries) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (key, _) in config.matching(FILTERS) {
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

/// Whether an attributes text names `lfs` or a configured driver (N1 `filters`).
fn names_filter(text: &str, drivers: &HashSet<String>) -> bool {
    filters_named(text).iter().any(|name| {
        let lower = name.to_lowercase();
        lower == "lfs" || drivers.contains(&lower)
    })
}

/// The working tree's untracked files, the nested repos checked before this first call that lists it.
fn untracked_files(
    git: &Git,
    top: &Path,
    cancel: Option<&CancelToken>,
    deadline: Instant,
) -> Result<Vec<String>, GitFail> {
    check_nested(top, cancel.map(|c| c as &(dyn Cancel + Sync)), deadline)?;
    let args = ["ls-files", "-z", "--others", "--exclude-standard"];
    Ok(git.read(At::Checkout(top), &args)?.nul_list())
}

/// The `filters` check over the base commit's and the working tree's attributes files (N1), the nested repos checked before the first call that lists the working tree.
fn uses_filters(
    git: &Git,
    info: &CheckoutInfo,
    attribute_paths: &[String],
    untracked: impl FnOnce() -> Result<Vec<String>, GitFail>,
) -> Result<bool, GitFail> {
    let top = &info.top_path;
    let drivers = filter_drivers(&info.config);
    if let Some(base) = &info.base {
        for path in attribute_paths {
            let out = git.read(
                At::Checkout(top),
                &["cat-file", "-p", &format!("{base}:{path}")],
            )?;
            if out.ok && names_filter(&String::from_utf8_lossy(&out.stdout), &drivers) {
                return Ok(true);
            }
        }
    }
    let untracked = untracked()?;
    let global = global_attributes(git, top, info.paths.as_ref())?;
    let texts = attribute_paths
        .iter()
        .chain(untracked.iter().filter(|p| is_attributes_file(p)))
        .filter_map(|p| read_named(top, p))
        .chain(
            [info.common_dir.join("info").join("attributes")]
                .into_iter()
                .chain(global)
                .filter_map(|file| fs::read(file).ok()),
        );
    for text in texts {
        if names_filter(&String::from_utf8_lossy(&text), &drivers) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn is_attributes_file(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|n| n.eq_ignore_ascii_case(".gitattributes"))
}

/// The identity in the checkout's config (K3); `None` when git can't read it.
pub(crate) fn read_identity(git: &Git, top: &Path) -> Option<GitIdentity> {
    config_entries(git, top, false, IDENTITY)
        .ok()
        .flatten()
        .map(|config| identity(&config))
}

/// The identity among the checkout's keys, user.* standing in for a missing author or committer field (K3).
fn identity(config: &ConfigEntries) -> GitIdentity {
    let mut values = std::collections::HashMap::new();
    for (key, value) in config.matching(IDENTITY) {
        values.insert(key.to_lowercase(), value.unwrap_or("").to_owned());
    }
    let get = |a: &str, b: &str| values.get(a).or_else(|| values.get(b)).cloned();
    GitIdentity {
        author_name: get("author.name", "user.name"),
        author_email: get("author.email", "user.email"),
        committer_name: get("committer.name", "user.name"),
        committer_email: get("committer.email", "user.email"),
    }
}

/// `core.autocrlf` and `core.eol` as the checkout sees them, checked against git's values (W4).
fn line_endings(config: &ConfigEntries) -> (Option<String>, Option<String>) {
    let mut autocrlf = None;
    let mut eol = None;
    for (key, value) in config.matching(LINE_ENDINGS) {
        let value = value.unwrap_or("").trim().to_lowercase();
        match key.to_lowercase().as_str() {
            "core.autocrlf" => {
                autocrlf = Some(
                    match value.as_str() {
                        "true" | "yes" | "on" | "1" => "true",
                        "input" => "input",
                        _ => "false",
                    }
                    .to_owned(),
                );
            }
            "core.eol" => {
                eol = Some(
                    match value.as_str() {
                        "lf" => "lf",
                        "crlf" => "crlf",
                        _ => "native",
                    }
                    .to_owned(),
                );
            }
            _ => {}
        }
    }
    (autocrlf, eol)
}

/// The picked folder relative to the top-level folder, `/`-separated in its on-disk spelling; empty for the top (T3, Y14 on Q24).
fn start_folder(picked: &Path, top: &Path) -> String {
    let (Ok(picked), Ok(top)) = (fsinfo::final_path(picked), fsinfo::final_path(top)) else {
        return String::new();
    };
    if same_path(&picked, top.as_path()) || !is_within(&picked, &top) {
        return String::new();
    }
    let depth = top.components().count();
    picked
        .components()
        .skip(depth)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn refused(e: &GitFail, version: &str) -> ReadOnly {
    match e {
        GitFail::Missing => read_only(ReadOnlyReason::GitMissing, Some(version)),
        GitFail::NotLocal => read_only(ReadOnlyReason::NotLocal, Some(version)),
        _ => read_only(ReadOnlyReason::GitRefused, Some(version)),
    }
}

/// The object format, base commit and branch in one call, else in Z2.4's two (perf Z7.2).
fn read_head(git: &Git, top: &Path) -> Result<Head, GitFail> {
    let joined = git.read(
        At::Checkout(top),
        &[
            "rev-parse",
            "--show-object-format",
            "HEAD^{commit}",
            "--symbolic-full-name",
            "HEAD",
            "--abbrev-ref=loose",
            "HEAD",
        ],
    )?;
    if joined.ok
        && let Some(head) = joined_head(&joined.text())
    {
        return Ok(head);
    }
    // perf Z2.4: line 1 is the object format, also on an unborn HEAD's exit 1; line 2 the base commit.
    let head = git.read(
        At::Checkout(top),
        &[
            "rev-parse",
            "--show-object-format",
            "-q",
            "--verify",
            "HEAD^{commit}",
        ],
    )?;
    let text = head.text();
    let mut lines = text.lines().map(str::trim);
    let format = lines.next().unwrap_or("").to_owned();
    let commit = lines
        .next()
        .filter(|c| head.ok && !c.is_empty())
        .map(str::to_owned);
    let branch = git.read(
        At::Checkout(top),
        &["symbolic-ref", "-q", "--short", "HEAD"],
    )?;
    Ok(Head {
        format,
        commit,
        branch: (branch.ok && !branch.text().is_empty()).then(|| branch.text()),
        place: None,
    })
}

/// Checks a picked folder in N1's order; every check only reads the checkout. `version` is the operation's own `git --version` text when it already read one (perf Z2.1); `cancel` and `deadline` end its walk; `together` runs reads that don't need each other's answer side by side.
#[expect(
    clippy::too_many_lines,
    reason = "N1's checks in their order, each one short"
)]
pub(crate) fn check_folder(
    env: &WorkspaceEnv,
    git: Option<&Git>,
    folder: &Path,
    version: Option<&str>,
    cancel: Option<&CancelToken>,
    deadline: Instant,
    together: bool,
) -> Result<CheckoutInfo, ReadOnly> {
    if let (Ok(picked), Ok(root)) = (
        fsinfo::final_path(folder),
        fsinfo::final_path(&env.clones_root),
    ) && is_within(&picked, &root)
    {
        return Err(read_only(ReadOnlyReason::InsideClones, None));
    }
    let Some(git) = git else {
        return Err(read_only(ReadOnlyReason::GitMissing, None));
    };
    let Some(version) = version.map(str::to_owned).or_else(|| git_version(git)) else {
        return Err(read_only(ReadOnlyReason::GitMissing, None));
    };
    let v = version.as_str();
    if !new_enough(v) {
        return Err(read_only(ReadOnlyReason::GitTooOld, Some(v)));
    }
    let probe = git
        .read(
            At::Checkout(folder),
            &[
                "rev-parse",
                "--is-bare-repository",
                "--is-inside-git-dir",
                "--is-inside-work-tree",
                "--path-format=absolute",
                "--git-dir",
                "--git-common-dir",
                "--show-toplevel",
            ],
        )
        .map_err(|e| refused(&e, v))?;
    let lines: Vec<String> = probe.text().lines().map(|l| l.trim().to_owned()).collect();
    // perf Z7.1: git prints these three before it fails for want of a top folder.
    if let [bare, in_git_dir, in_work_tree, ..] = &lines[..]
        && (bare == "true" || in_git_dir == "true" || in_work_tree != "true")
    {
        return Err(read_only(ReadOnlyReason::UnsupportedRepo, Some(v)));
    }
    if !probe.ok {
        return Err(if probe.stderr.contains("not a git repository") {
            read_only(ReadOnlyReason::NotGit, Some(v))
        } else {
            read_only(ReadOnlyReason::GitRefused, Some(v))
        });
    }
    let [_, _, _, git_dir, common_dir, top] = &lines[..] else {
        return Err(read_only(ReadOnlyReason::GitRefused, Some(v)));
    };
    let git_dir = PathBuf::from(backslashes(git_dir));
    let common_dir = PathBuf::from(backslashes(common_dir));
    let top = backslashes(top);
    let top_path = PathBuf::from(&top);
    let trusted = git
        .read(At::CheckoutNeutral(&top_path), &["rev-parse", "--git-dir"])
        .map_err(|e| refused(&e, v))?;
    if !trusted.ok {
        return Err(if trusted.stderr.contains("dubious ownership") {
            read_only(ReadOnlyReason::SafeDirectoryOnly, Some(v))
        } else {
            read_only(ReadOnlyReason::GitRefused, Some(v))
        });
    }
    // Y8: shallow or partial, from files and config, before any object is read; the one config read serves every later plain key and the guard's driver names, so a failed read stops the operation (perf Z2.2, I187 H6).
    let config = config_entries(git, &top_path, false, CHECKOUT_CONFIG)
        .map_err(|e| refused(&e, v))?
        .ok_or_else(|| read_only(ReadOnlyReason::GitRefused, Some(v)))?;
    let partial = config.matching(PARTIAL).into_iter().any(|(_, value)| {
        let value = value.unwrap_or("").trim();
        !value.is_empty() && !value.eq_ignore_ascii_case("false")
    });
    if partial || fs::symlink_metadata(common_dir.join("shallow")).is_ok() {
        return Err(read_only(ReadOnlyReason::ShallowOrPartial, Some(v)));
    }
    if IN_PROGRESS
        .iter()
        .any(|name| fs::symlink_metadata(git_dir.join(name)).is_ok())
    {
        return Err(read_only(ReadOnlyReason::MidOperation, Some(v)));
    }
    let list_unmerged = || git.read(At::Checkout(&top_path), &["ls-files", "-u", "-z"]);
    let (unmerged, ahead) = if together {
        let head_and_paths =
            || beside(|| read_head(git, &top_path), || path_config(git, &top_path));
        let (unmerged, ahead) = beside(list_unmerged, head_and_paths);
        (unmerged, Some(ahead))
    } else {
        (list_unmerged(), None)
    };
    let unmerged = unmerged.map_err(|e| refused(&e, v))?;
    if !unmerged.ok {
        return Err(read_only(ReadOnlyReason::GitRefused, Some(v)));
    }
    if !unmerged.stdout.is_empty() {
        return Err(read_only(ReadOnlyReason::MidOperation, Some(v)));
    }
    let (head, paths) = match ahead {
        Some((head, paths)) => (head, Some(paths)),
        None => (read_head(git, &top_path), None),
    };
    let head = head.map_err(|e| refused(&e, v))?;
    let list_untracked = || untracked_files(git, &top_path, cancel, deadline);
    let mut untracked = None;
    let mut attribute_paths = Vec::new();
    let mut files = Vec::new();
    if let Some(base) = &head.commit {
        let args = ["ls-tree", "-r", "-z", "--full-tree", base];
        let list_tree = || git.read(At::Checkout(&top_path), &args);
        let tree = if together {
            let (tree, listed) = beside(list_tree, list_untracked);
            untracked = Some(listed);
            tree
        } else {
            list_tree()
        };
        let tree = tree.map_err(|e| refused(&e, v))?;
        if !tree.ok {
            return Err(read_only(ReadOnlyReason::GitRefused, Some(v)));
        }
        for entry in tree.nul_list() {
            let Some(file) = tree_file(&entry) else {
                continue;
            };
            if file.mode == "160000" || file.path == ".gitmodules" {
                return Err(read_only(ReadOnlyReason::Submodules, Some(v)));
            }
            if is_attributes_file(&file.path) {
                attribute_paths.push(file.path.clone());
            }
            files.push(file);
        }
    }
    let identity = identity(&config);
    let (autocrlf, eol) = line_endings(&config);
    let paths = paths
        .unwrap_or_else(|| path_config(git, &top_path))
        .map_err(|e| refused(&e, v))?;
    let info = CheckoutInfo {
        start_folder: start_folder(folder, &top_path),
        top,
        top_path,
        common_dir,
        source_branch: head.branch,
        place: head.place,
        base: head.commit,
        object_format: (head.format == "sha256").then_some(head.format),
        version: version.clone(),
        identity,
        autocrlf,
        eol,
        config,
        paths,
        case_twins: has_case_twins(&files),
        files,
    };
    let listed =
        || untracked.unwrap_or_else(|| untracked_files(git, &info.top_path, cancel, deadline));
    match uses_filters(git, &info, &attribute_paths, listed) {
        Ok(false) => Ok(info),
        Ok(true) => Err(read_only(ReadOnlyReason::Filters, Some(&version))),
        Err(e) => Err(refused(&e, &version)),
    }
}

/// The checkout's global excludes then its `info/exclude`, so the checkout's own file wins (W4, Y1).
pub(crate) fn exclude_text(
    env: &WorkspaceEnv,
    git: &Git,
    info: &CheckoutInfo,
) -> Result<String, GitFail> {
    let global = match &env.global_excludes {
        Some(file) => Some(file.clone()),
        None => path_value(
            git,
            &info.top_path,
            info.paths.as_ref(),
            "core.excludesFile",
        )?
        .map(PathBuf::from),
    };
    let mut text = String::new();
    for file in global
        .into_iter()
        .chain([info.common_dir.join("info").join("exclude")])
    {
        if let Ok(bytes) = fs::read(&file) {
            text.push_str(&String::from_utf8_lossy(&bytes));
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
        }
    }
    Ok(text)
}
