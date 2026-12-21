//! A taken tree's changed files as text, for the completion judge (O5 I8, I9).

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};

use svapna_judge::FileContent;
use svapna_store::{ChatId, Store};

use super::commit::{InClone, RawLine, TakenTree, io_error};
use super::fsops::TempFile;
use super::git::{At, Call};
use super::{WorkspaceEnv, WorkspaceError};
use crate::auto::scripts::{MAX_TEXT, is_binary};
use crate::cancel::CancelToken;

/// The most blob bytes one read holds in memory, a single larger blob aside.
const READ_GROUP: usize = 64 * 1024 * 1024;

/// One side of a changed file.
struct Side {
    mode: String,
    blob: String,
}

/// A changed file with the sides it has.
struct Changed {
    path: String,
    old: Option<Side>,
    new: Option<Side>,
}

impl Changed {
    fn of((meta, path): RawLine) -> Option<Self> {
        let mut fields = meta.trim_start_matches(':').split(' ').map(str::to_owned);
        let (old_mode, new_mode) = (fields.next()?, fields.next()?);
        let (old_blob, new_blob) = (fields.next()?, fields.next()?);
        let side = |mode: String, blob| (mode != "000000").then_some(Side { mode, blob });
        Some(Self {
            path,
            old: side(old_mode, old_blob),
            new: side(new_mode, new_blob),
        })
    }

    fn sides(&self) -> impl Iterator<Item = &Side> {
        self.old.iter().chain(&self.new)
    }

    fn is_file(&self) -> bool {
        self.sides()
            .all(|s| matches!(s.mode.as_str(), "100644" | "100755"))
    }
}

fn unreadable(what: &str) -> WorkspaceError {
    WorkspaceError::Git(format!("{what} could not be read"))
}

/// `<id> blob <size>` as `cat-file` answers it.
fn blob_size(line: &str) -> Option<usize> {
    let mut fields = line.split(' ').skip(1);
    (fields.next() == Some("blob"))
        .then(|| fields.next()?.parse().ok())
        .flatten()
}

impl InClone<'_> {
    fn ids(&self, blobs: &[&str]) -> Result<TempFile, WorkspaceError> {
        TempFile::new(&self.env.tmp(), (blobs.join("\n") + "\n").as_bytes())
            .map_err(|e| io_error(&e))
    }

    /// Each blob's size, from its metadata alone.
    fn sizes(&self, blobs: &[&str]) -> Result<Vec<usize>, WorkspaceError> {
        #[cfg(feature = "test-support")]
        crate::seams::object_read(&self.root, |o| {
            o.sized.extend(blobs.iter().map(|b| (*b).to_owned()));
        });
        let list = self.ids(blobs)?;
        let out = self.must(
            self.at(),
            Call::new(["cat-file", "--batch-check"]).stdin(list.path()),
            "the changed files could not be sized",
        )?;
        let sizes: Option<Vec<usize>> = out.text().lines().map(blob_size).collect();
        sizes
            .filter(|s| s.len() == blobs.len())
            .ok_or_else(|| unreadable("a changed file"))
    }

    /// The blobs of `group` that fail the text test.
    fn binaries<'b>(&self, group: &[&'b str]) -> Result<Vec<&'b str>, WorkspaceError> {
        #[cfg(feature = "test-support")]
        crate::seams::object_read(&self.root, |o| {
            o.read.extend(group.iter().map(|b| (*b).to_owned()));
        });
        let list = self.ids(group)?;
        let out = self.must(
            self.at(),
            Call::new(["cat-file", "--batch"]).stdin(list.path()),
            "the changed files could not be read",
        )?;
        let mut left = out.stdout.as_slice();
        let mut found = Vec::new();
        for blob in group {
            let bytes = left
                .iter()
                .position(|b| *b == b'\n')
                .and_then(|end| {
                    let size = blob_size(std::str::from_utf8(&left[..end]).ok()?)?;
                    let rest = &left[end + 1..];
                    left = rest.get(size + 1..)?;
                    Some(&rest[..size])
                })
                .ok_or_else(|| unreadable("a changed file"))?;
            if is_binary(bytes) {
                found.push(*blob);
            }
        }
        Ok(found)
    }

    /// Every blob of `files` that is not text; one over the size limit is never read (I9).
    fn not_text(&self, files: &[&Changed]) -> Result<HashSet<String>, WorkspaceError> {
        let mut blobs: Vec<&str> = files
            .iter()
            .flat_map(|f| f.sides())
            .map(|s| s.blob.as_str())
            .collect();
        blobs.sort_unstable();
        blobs.dedup();
        if blobs.is_empty() {
            return Ok(HashSet::new());
        }
        let sizes = self.sizes(&blobs)?;
        let mut found = HashSet::new();
        let mut group = Vec::new();
        let mut bytes = 0;
        for (blob, size) in blobs.into_iter().zip(sizes) {
            if size > MAX_TEXT {
                found.insert(blob.to_owned());
                continue;
            }
            if bytes + size > READ_GROUP && !group.is_empty() {
                found.extend(self.binaries(&group)?.into_iter().map(str::to_owned));
                group.clear();
                bytes = 0;
            }
            group.push(blob);
            bytes += size;
        }
        if !group.is_empty() {
            found.extend(self.binaries(&group)?.into_iter().map(str::to_owned));
        }
        Ok(found)
    }

    /// A tree of exactly these entries, made in a throwaway index.
    fn tree_with<'s>(
        &self,
        entries: impl Iterator<Item = (&'s str, &'s Side)>,
    ) -> Result<String, WorkspaceError> {
        let lines: Vec<String> = entries
            .map(|(path, side)| format!("{} {}\t{path}", side.mode, side.blob))
            .collect();
        let list = TempFile::nul_list(&self.env.tmp(), &lines).map_err(|e| io_error(&e))?;
        let index = TempFile::new(&self.env.tmp(), b"").map_err(|e| io_error(&e))?;
        // git reads a missing index as empty and refuses an empty file.
        std::fs::remove_file(index.path()).map_err(|e| io_error(&e))?;
        let at = At::Clone {
            root: &self.root,
            index: Some(index.path()),
        };
        self.must(
            at,
            Call::new(["update-index", "-z", "--index-info"]).stdin(list.path()),
            "the changed files could not be listed",
        )?;
        let tree = self.must(
            at,
            Call::new(["write-tree"]),
            "the changed files could not be listed",
        )?;
        Ok(tree.text())
    }

    /// The hunks and line counts of `files`, by path; trees of only these files are compared, so no path is ever a pathspec (I8).
    fn patches(&self, files: &[&Changed]) -> Result<HashMap<String, FileContent>, WorkspaceError> {
        if files.is_empty() {
            return Ok(HashMap::new());
        }
        let side = |pick: fn(&Changed) -> Option<&Side>| {
            self.tree_with(
                files
                    .iter()
                    .filter_map(move |f| Some((f.path.as_str(), pick(f)?))),
            )
        };
        let (from, to) = (side(|f| f.old.as_ref())?, side(|f| f.new.as_ref())?);
        #[cfg(feature = "test-support")]
        crate::seams::object_read(&self.root, |o| o.diffs += 1);
        let diff = TempFile::new(&self.env.tmp(), b"").map_err(|e| io_error(&e))?;
        self.must(
            self.at(),
            Call::new([
                "diff-tree",
                "-r",
                "-z",
                "--raw",
                "-p",
                "--text",
                "-U3",
                "--no-color",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                &from,
                &to,
            ])
            .stdout(diff.path()),
            "the diff could not be made",
        )?;
        let file = File::open(diff.path()).map_err(|e| io_error(&e))?;
        let found = read_patches(&mut BufReader::new(file)).map_err(|e| io_error(&e))?;
        found
            .filter(|f| f.len() == files.len())
            .ok_or_else(|| unreadable("the diff"))
    }
}

/// `diff-tree -z --raw -p`'s output: the raw list, an empty field, then one patch per listed path in the same order; `None` when the two disagree.
fn read_patches(out: &mut impl BufRead) -> std::io::Result<Option<HashMap<String, FileContent>>> {
    let mut paths = Vec::new();
    loop {
        let mut field = Vec::new();
        out.read_until(0, &mut field)?;
        if field.pop().is_none() || field.is_empty() {
            break;
        }
        let mut path = Vec::new();
        out.read_until(0, &mut path)?;
        path.pop();
        paths.push(String::from_utf8_lossy(&path).into_owned());
    }
    let mut patches: Vec<(Vec<u8>, u64, u64)> = Vec::new();
    let mut in_hunks = false;
    let mut line = Vec::new();
    while out.read_until(b'\n', &mut line)? > 0 {
        if line.starts_with(b"diff --git ") {
            patches.push((Vec::new(), 0, 0));
            in_hunks = false;
        } else if let Some((patch, added, removed)) = patches.last_mut() {
            let hunk = line.starts_with(b"@@ ");
            in_hunks |= hunk;
            if in_hunks {
                match line[0] {
                    b'+' => *added += 1,
                    b'-' => *removed += 1,
                    _ => {}
                }
                patch.extend_from_slice(&line);
            }
        }
        line.clear();
    }
    if paths.len() != patches.len() {
        return Ok(None);
    }
    Ok(Some(
        paths
            .into_iter()
            .zip(patches)
            .map(|(path, (patch, added, removed))| {
                let content = FileContent::Patch {
                    patch: String::from_utf8_lossy(&patch).into_owned(),
                    added,
                    removed,
                };
                (path, content)
            })
            .collect(),
    ))
}

/// What `paths` hold between the task's start tree and `taken`, by path; no other path's blob is read. Blocking.
pub(crate) fn changed_text(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    taken: &TakenTree,
    paths: &HashSet<&str>,
    cancel: Option<&CancelToken>,
) -> Result<HashMap<String, FileContent>, WorkspaceError> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let mut op = InClone::open(env, store, chat)?;
    op.cancel = cancel;
    let changed: Vec<Changed> = op
        .raw_diff(
            taken.start_tree(),
            taken.tree(),
            "the changes could not be listed",
        )?
        .into_iter()
        .filter(|(_, path)| paths.contains(path.as_str()))
        .filter_map(Changed::of)
        .collect();
    let (files, others): (Vec<&Changed>, Vec<&Changed>) = changed.iter().partition(|c| c.is_file());
    let not_text = op.not_text(&files)?;
    let (binary, text): (Vec<&Changed>, Vec<&Changed>) = files
        .into_iter()
        .partition(|f| f.sides().any(|s| not_text.contains(&s.blob)));
    let mut out = op.patches(&text)?;
    out.extend(
        others
            .iter()
            .map(|c| (c.path.clone(), FileContent::NotAFile)),
    );
    out.extend(binary.iter().map(|c| (c.path.clone(), FileContent::Binary)));
    Ok(out)
}
