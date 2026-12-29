//! What each file of a bring-back is in the user's folder now, and whose version of a clashing one goes on (#304 S, C, P).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use svapna_protocol::{
    BringBackChoice, BringBackClash, BringBackClashKind, BringBackHeldReason, BringBackKeep,
};
use svapna_winsys::fsinfo;

use super::WorkspaceError;
use super::apply::{
    Change, Checked, Clashes, Hold, Kind, Plan, added_exists, hash, hold, hold_not_local, is_below,
    patch_between,
};
use super::checks::unless_stopped;
use super::commit::InClone;
use super::fsops::{TempFile, is_link, under};
use super::git::{At, Call, GitFail, WRITE_TIMEOUT};

/// `pathConflict`'s details: why the user's file isn't an ordinary one (#304 C3).
const HARD_LINKED: &str = "it has more than one hard link";
const ONLINE_ONLY: &str = "it is online only";
const UNREADABLE: &str = "it can't be read";

/// The hold for files svapna can't open.
pub(super) fn hold_unreadable(paths: Vec<String>) -> Hold {
    Hold {
        detail: Some(format!(
            "svapna can't read {}, maybe because another program has it open",
            paths.join(", ")
        )),
        ..hold(BringBackHeldReason::CheckoutNotReady, paths)
    }
}

/// What a path of the change is in the user's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Now {
    /// What the change expects.
    Ready,
    /// The change's own result already (S1).
    Done,
    /// Something else, which a choice settles.
    Clash(BringBackClashKind),
    /// In the way whatever is chosen (C3), with why when it isn't an ordinary file.
    Blocked(Option<&'static str>),
}

/// One path of the change as it is in the folder.
#[derive(Debug, Clone)]
struct Seen {
    now: Now,
    /// The blob hash of the user's version.
    mine: Option<String>,
    /// Paths of this change that must be removed first, because a folder becomes a file or a file a folder.
    needs: Vec<String>,
}

/// What lies at a path, before any file is read.
enum Spot {
    Free {
        needs: Vec<String>,
    },
    File {
        odd: Option<&'static str>,
        online_only: bool,
        other_case: bool,
    },
    Blocked,
}

/// A path the user keeps their own version of (K).
#[derive(Debug, Clone)]
pub(super) struct Kept {
    pub(super) change: Change,
    /// The blob hash of the user's version; `None` when they deleted the file.
    pub(super) mine: Option<String>,
}

/// What goes where once every clash has its choice.
#[derive(Debug)]
pub(super) struct Decided {
    /// The paths to write, their `kind` and `before` those of the user's file.
    pub(super) write: Vec<Change>,
    /// The paths that already hold the change (S1).
    pub(super) done: Vec<Change>,
    /// The paths the user keeps.
    pub(super) kept: Vec<Kept>,
    /// The paths where svapna's version goes in place of the user's.
    pub(super) overruled: HashSet<String>,
    /// Those of them that had a version of the user's to replace (V5).
    pub(super) replaced: Vec<String>,
}

/// The folder as it is now for one checked change.
#[derive(Debug)]
pub(super) struct Look<'a> {
    checked: &'a Checked,
    seen: Vec<Seen>,
}

fn is_missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// The files under `folder`, as repo paths; `None` when anything but plain folders and files is in it.
fn files_under(top: &Path, folder: &str) -> Option<Vec<String>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(under(top, folder)).ok()? {
        let entry = entry.ok()?;
        let rel = format!("{folder}/{}", entry.file_name().to_str()?);
        let info = fsinfo::entry_info(&entry.path()).ok()?;
        if info.is_reparse_point() {
            return None;
        }
        if info.is_directory() {
            files.extend(files_under(top, &rel)?);
        } else {
            files.push(rel);
        }
    }
    Some(files)
}

/// Whether the entry's own name on disk is spelled as `rel`'s last part.
fn spelled_alike(path: &Path, rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    fsinfo::final_path(path)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy() == name))
        .unwrap_or(true)
}

fn spot(checked: &Checked, change: &Change) -> Spot {
    let (top, rel) = (&checked.top, change.path.as_str());
    let removes = |path: &str| {
        checked
            .changes
            .iter()
            .find(|c| c.after.is_none() && c.path.to_lowercase() == path.to_lowercase())
            .map(|c| c.path.clone())
    };
    for (end, _) in rel.match_indices('/') {
        match fsinfo::entry_info(&under(top, &rel[..end])) {
            Ok(info) if is_link(info) => return Spot::Blocked,
            Ok(info) if info.is_directory() => {}
            Ok(_) => {
                return match removes(&rel[..end]) {
                    Some(file) => Spot::Free { needs: vec![file] },
                    None if change.after.is_none() => Spot::Free { needs: Vec::new() },
                    None => Spot::Blocked,
                };
            }
            Err(e) if is_missing(&e) => return Spot::Free { needs: Vec::new() },
            Err(_) => return Spot::Blocked,
        }
    }
    let path = under(top, rel);
    match fsinfo::entry_info(&path) {
        Ok(info) if is_link(info) => Spot::Blocked,
        Ok(info) if info.is_directory() => {
            if change.after.is_none() {
                return Spot::Free { needs: Vec::new() };
            }
            let needs = files_under(top, rel)
                .and_then(|files| files.iter().map(|f| removes(f)).collect::<Option<Vec<_>>>());
            needs
                .filter(|needs| !needs.is_empty())
                .map_or(Spot::Blocked, |needs| Spot::Free { needs })
        }
        Ok(info) => Spot::File {
            odd: if info.is_hard_linked() {
                Some(HARD_LINKED)
            } else {
                info.is_online_only().then_some(ONLINE_ONLY)
            },
            online_only: info.is_online_only(),
            other_case: !spelled_alike(&path, rel),
        },
        Err(e) if is_missing(&e) => {
            if change.after.is_some() && added_exists(top, rel) {
                Spot::Blocked
            } else {
                Spot::Free { needs: Vec::new() }
            }
        }
        Err(_) => Spot::File {
            odd: Some(UNREADABLE),
            online_only: false,
            other_case: false,
        },
    }
}

/// The blob ids the folder's files at `paths` have by the checkout's own rules, in one call; a path it can't take or read is asked alone, and left out when that fails too (G2, Q5).
fn hashes(
    op: &InClone<'_>,
    checked: &Checked,
    paths: &[&str],
) -> Result<HashMap<String, String>, GitFail> {
    let (plain, odd): (Vec<&str>, Vec<&str>) = paths
        .iter()
        .partition(|p| !p.contains('\n') && !p.starts_with('"'));
    let mut found = HashMap::new();
    let mut alone = odd;
    if !plain.is_empty() {
        let mut text = plain.join("\n");
        text.push('\n');
        let ids = match TempFile::new(&op.env.tmp(), text.as_bytes()) {
            Ok(list) => unless_stopped(
                op.git.run(
                    At::Checkout(&checked.top),
                    Call::new(["hash-object", "--stdin-paths"])
                        .filter_drivers(&checked.drivers)
                        .stdin(list.path())
                        .timeout(WRITE_TIMEOUT),
                ),
            )?
            .filter(|out| out.ok)
            .map(|out| {
                let ids: Vec<String> = out.text().lines().map(|l| l.trim().to_owned()).collect();
                ids
            })
            .filter(|ids| ids.len() == plain.len()),
            Err(_) => None,
        };
        match ids {
            Some(ids) => found.extend(plain.into_iter().map(str::to_owned).zip(ids)),
            None => alone.extend(plain),
        }
    }
    for path in alone {
        let file = under(&checked.top, path);
        if let Some(id) = hash(&op.git, &checked.top, &checked.drivers, path, &file)? {
            found.insert(path.to_owned(), id);
        }
    }
    Ok(found)
}

fn seen_file(
    change: &Change,
    odd: Option<&'static str>,
    other_case: bool,
    mine: Option<&String>,
) -> Seen {
    if other_case {
        return Seen {
            now: Now::Blocked(None),
            mine: None,
            needs: Vec::new(),
        };
    }
    let Some(mine) = mine else {
        return Seen {
            now: Now::Blocked(Some(odd.unwrap_or(UNREADABLE))),
            mine: None,
            needs: Vec::new(),
        };
    };
    let now = if change.after.as_ref() == Some(mine) {
        Now::Done
    } else if change.before.as_ref() == Some(mine) {
        Now::Ready
    } else if odd.is_some() {
        Now::Blocked(odd)
    } else if change.before.is_none() {
        Now::Clash(BringBackClashKind::Exists)
    } else {
        Now::Clash(BringBackClashKind::Changed)
    };
    Seen {
        now,
        mine: Some(mine.clone()),
        needs: Vec::new(),
    }
}

fn seen_free(change: &Change, needs: Vec<String>) -> Seen {
    let now = match (&change.before, &change.after) {
        (_, None) => Now::Done,
        (None, Some(_)) => Now::Ready,
        (Some(_), Some(_)) => Now::Clash(BringBackClashKind::Deleted),
    };
    Seen {
        now,
        mine: None,
        needs,
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl<'a> Look<'a> {
    /// Looks at every path of the change in the folder.
    pub(super) fn take(op: &InClone<'_>, checked: &'a Checked) -> Result<Self, Hold> {
        let spots: Vec<Spot> = checked.changes.iter().map(|c| spot(checked, c)).collect();
        let to_hash: Vec<&str> = checked
            .changes
            .iter()
            .zip(&spots)
            .filter(|(c, spot)| {
                matches!(spot, Spot::File { online_only, .. } if !online_only || c.before.is_some())
            })
            .map(|(c, _)| c.path.as_str())
            .collect();
        let Ok(ids) = hashes(op, checked, &to_hash) else {
            return Err(hold_not_local());
        };
        let mut seen: Vec<Seen> = checked
            .changes
            .iter()
            .zip(spots)
            .map(|(c, spot)| match spot {
                Spot::Free { needs } => seen_free(c, needs),
                Spot::File {
                    odd, other_case, ..
                } => seen_file(c, odd, other_case, ids.get(&c.path)),
                Spot::Blocked => Seen {
                    now: Now::Blocked(None),
                    mine: None,
                    needs: Vec::new(),
                },
            })
            .collect();
        let needed: HashSet<String> = seen.iter().flat_map(|s| s.needs.iter().cloned()).collect();
        for (c, s) in checked.changes.iter().zip(&mut seen) {
            if matches!(s.now, Now::Clash(_)) && needed.contains(&c.path) {
                s.now = Now::Blocked(None);
            }
        }
        Ok(Self { checked, seen })
    }

    fn each(&self) -> impl Iterator<Item = (&'a Change, &Seen)> {
        self.checked.changes.iter().zip(&self.seen)
    }

    /// The hold for what no choice settles, if anything is in the way (C3).
    fn blocked(&self) -> Option<Hold> {
        let with = |wanted: Option<&'static str>| -> Vec<String> {
            self.each()
                .filter(|(_, s)| s.now == Now::Blocked(wanted))
                .map(|(c, _)| c.path.clone())
                .collect()
        };
        [None, Some(HARD_LINKED), Some(ONLINE_ONLY), Some(UNREADABLE)]
            .into_iter()
            .map(|why| (why, with(why)))
            .find(|(_, paths)| !paths.is_empty())
            .map(|(why, paths)| {
                if why == Some(UNREADABLE) {
                    return hold_unreadable(paths);
                }
                Hold {
                    detail: why.map(str::to_owned),
                    ..hold(BringBackHeldReason::PathConflict, paths)
                }
            })
    }

    /// The hold after `moved` changed under the bring-back: what is in the way, else every file to choose a version of (P2), else to try again.
    pub(super) fn again(&self, moved: Vec<String>) -> Hold {
        if let Some(blocked) = self.blocked() {
            return blocked;
        }
        let asks = self.clash(&moved.iter().cloned().collect());
        if asks.paths.is_empty() {
            return hold(BringBackHeldReason::ApplyFailed, moved);
        }
        asks
    }

    /// The hold that asks for a version of each clash, and of each path in `also` that still has something to choose.
    fn clash(&self, also: &HashSet<String>) -> Hold {
        let mut list = Vec::new();
        let mut others = 0;
        for (c, s) in self.each() {
            let kind = match s.now {
                Now::Clash(kind) => kind,
                Now::Ready if also.contains(&c.path) => {
                    if s.mine.is_some() {
                        BringBackClashKind::Changed
                    } else {
                        BringBackClashKind::Deleted
                    }
                }
                Now::Ready => {
                    others += 1;
                    continue;
                }
                Now::Done | Now::Blocked(_) => continue,
            };
            list.push(BringBackClash {
                path: c.path.clone(),
                kind,
                mine: s.mine.clone(),
                theirs: c.after.clone(),
            });
        }
        Hold {
            clash: Some(Clashes {
                total: count(self.checked.changes.len()),
                others: count(others),
                list: list.clone(),
            }),
            ..hold(
                BringBackHeldReason::Clash,
                list.into_iter().map(|c| c.path).collect(),
            )
        }
    }

    /// Whose version of each path goes on (P1, P2), or the hold when a clash has no choice or a chosen file isn't what the user was shown.
    pub(super) fn decide(&self, choices: &[BringBackChoice]) -> Result<Decided, Hold> {
        if let Some(blocked) = self.blocked() {
            return Err(blocked);
        }
        let chosen: HashMap<&str, &BringBackChoice> =
            choices.iter().map(|c| (c.path.as_str(), c)).collect();
        let mut stale = HashSet::new();
        let mut asks = false;
        let mut out = Decided {
            write: Vec::new(),
            done: Vec::new(),
            kept: Vec::new(),
            overruled: HashSet::new(),
            replaced: Vec::new(),
        };
        for (c, s) in self.each() {
            let choice = chosen.get(c.path.as_str());
            if matches!(s.now, Now::Done | Now::Blocked(_)) {
                out.done.push(c.clone());
                continue;
            }
            let keep = match choice {
                Some(choice) if choice.mine == s.mine && choice.theirs == c.after => {
                    Some(choice.keep)
                }
                Some(_) => {
                    stale.insert(c.path.clone());
                    continue;
                }
                None => None,
            };
            match (&s.now, keep) {
                (_, Some(BringBackKeep::Mine)) => out.kept.push(Kept {
                    change: c.clone(),
                    mine: s.mine.clone(),
                }),
                (Now::Clash(_), Some(BringBackKeep::Svapna)) => {
                    out.overruled.insert(c.path.clone());
                    if s.mine.is_some() {
                        out.replaced.push(c.path.clone());
                    }
                    out.write.push(Change {
                        kind: match (&s.mine, &c.after) {
                            (None, _) => Kind::Added,
                            (Some(_), None) => Kind::Deleted,
                            (Some(_), Some(_)) => Kind::Modified,
                        },
                        before: s.mine.clone(),
                        ..c.clone()
                    });
                }
                (Now::Clash(_), None) => asks = true,
                _ => out.write.push(c.clone()),
            }
        }
        if asks || !stale.is_empty() {
            return Err(self.clash(&stale));
        }
        Ok(out)
    }
}

/// Whether every choice names a path of the change, once (P3).
pub(super) fn all_named(choices: &[BringBackChoice], paths: &HashSet<String>) -> bool {
    let mut named = HashSet::new();
    choices
        .iter()
        .all(|c| paths.contains(&c.path) && named.insert(&c.path))
}

/// The plan for the paths to write: the patch of only them (V2), and the folders to make.
pub(super) fn plan(
    op: &InClone<'_>,
    checked: &Checked,
    write: Vec<Change>,
    overruled: HashSet<String>,
) -> Result<Plan, WorkspaceError> {
    let mut created: Vec<String> = Vec::new();
    for c in write.iter().filter(|c| c.kind == Kind::Added) {
        for (end, _) in c.path.match_indices('/') {
            let folder = c.path[..end].to_owned();
            let there =
                fs::symlink_metadata(under(&checked.top, &folder)).is_ok_and(|m| m.is_dir());
            if !there && !created.contains(&folder) {
                created.push(folder);
            }
        }
    }
    let written: HashSet<&str> = write.iter().map(|c| c.path.as_str()).collect();
    let patch = if write.is_empty() {
        None
    } else if write.len() == checked.changes.len() {
        Some(patch_between(op, &checked.from, &checked.to)?)
    } else {
        let entries: Vec<TreeEntry<'_>> = write
            .iter()
            .map(|c| {
                (
                    c.path.as_str(),
                    c.after.as_deref().map(|id| (c.mode.as_str(), id)),
                )
            })
            .collect();
        let to = tree_with(op, Some(&checked.from), &entries)?;
        Some(patch_between(op, &checked.from, &to)?)
    };
    let bases: Vec<TreeEntry<'_>> = checked
        .changes
        .iter()
        .filter(|c| written.contains(c.path.as_str()) && overruled.contains(&c.path))
        .filter_map(|c| {
            Some((
                c.path.as_str(),
                Some((c.mode.as_str(), c.before.as_deref()?)),
            ))
        })
        .collect();
    let bases = if bases.is_empty() {
        None
    } else {
        let to = tree_with(op, None, &bases)?;
        Some(patch_between(op, &op.tree_of(None)?, &to)?)
    };
    Ok(Plan {
        top: checked.top.clone(),
        changes: write,
        created,
        patch,
        bases,
        overruled,
        drivers: checked.drivers.clone(),
    })
}

/// A path and its mode and blob in a tree; `None` for a path the tree doesn't have.
pub(super) type TreeEntry<'a> = (&'a str, Option<(&'a str, &'a str)>);

/// The tree `base` with `entries` put in or taken out, made in an index of its own.
pub(super) fn tree_with(
    op: &InClone<'_>,
    base: Option<&str>,
    entries: &[TreeEntry<'_>],
) -> Result<String, WorkspaceError> {
    let io = |e: io::Error| WorkspaceError::Io(e.to_string());
    let index = TempFile::new(&op.env.tmp(), b"").map_err(io)?;
    fs::remove_file(index.path()).map_err(io)?;
    let at = At::Clone {
        root: &op.root,
        index: Some(index.path()),
    };
    op.must(
        at,
        Call::new(["read-tree", base.unwrap_or("--empty")]),
        "a tree could not be read",
    )?;
    let none = "0".repeat(op.tree_of(None)?.len());
    let (gone, put): (Vec<&TreeEntry<'_>>, Vec<&TreeEntry<'_>>) =
        entries.iter().partition(|(_, entry)| entry.is_none());
    let lines: Vec<String> = gone
        .into_iter()
        .chain(put)
        .map(|(path, entry)| {
            let (mode, id) = entry.unwrap_or(("0", &none));
            format!("{mode} {id}\t{path}")
        })
        .collect();
    let list = TempFile::nul_list(&op.env.tmp(), &lines).map_err(io)?;
    op.must(
        at,
        Call::new(["update-index", "--replace", "-z", "--index-info"]).stdin(list.path()),
        "a tree could not be changed",
    )?;
    Ok(op
        .must(at, Call::new(["write-tree"]), "a tree could not be written")?
        .text())
}

/// The paths of `write` in the order they are placed: what is removed first, so a folder can become a file and a file a folder.
pub(super) fn in_order(write: &[Change]) -> impl Iterator<Item = &Change> {
    let removes = |c: &&Change| c.kind == Kind::Deleted;
    write
        .iter()
        .filter(removes)
        .chain(write.iter().filter(move |c| !removes(c)))
}

/// Whether the added `path` takes the place of a folder whose files `changes` removes.
pub(super) fn replaces_folder(changes: &[Change], path: &str) -> bool {
    changes
        .iter()
        .any(|c| c.kind == Kind::Deleted && is_below(&c.path, path))
}
